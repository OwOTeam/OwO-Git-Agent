//! Gets pictures from the internet and keeps them in memory, never on disk.

use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use owo_git_domain::picture::{is_local_name, is_public, kind_of};
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::header::{ACCEPT, LOCATION};
use reqwest::redirect::Policy;
use reqwest::{Client, Proxy, Url};
use tokio::net::lookup_host;
use tokio::sync::Semaphore;

use crate::error::{EngineError, Result};

const TIMEOUT: Duration = Duration::from_secs(20);
const MOST_BYTES: usize = 10_000_000;
/// All pictures together. The oldest make room for new ones.
const MOST_KEPT: usize = 64_000_000;
/// A page can mention hundreds.
const AT_ONCE: usize = 6;
const MOST_REDIRECTS: usize = 5;

pub struct Picture {
    pub media_type: &'static str,
    pub bytes: Vec<u8>,
}

pub struct OnlinePictures {
    client: OnceLock<Client>,
    /// Only for tests. Otherwise, the one of the system is used.
    proxy: Option<String>,
    names: Names,
    kept: Mutex<Kept>,
    places: Semaphore,
}

impl OnlinePictures {
    pub fn new(proxy: Option<String>) -> Self {
        OnlinePictures {
            client: OnceLock::new(),
            proxy,
            names: Names::default(),
            kept: Mutex::default(),
            places: Semaphore::new(AT_ONCE),
        }
    }

    pub fn forget(&self) {
        *lock(&self.kept) = Kept::default();
        lock(&self.names.0).clear();
    }

    pub async fn get(&self, address: &str) -> Result<Arc<Picture>> {
        if let Some(picture) = lock(&self.kept).pictures.get(address) {
            return Ok(Arc::clone(picture));
        }
        let _place = self.places.acquire().await;
        // Somebody may have asked for the same one while this one waited.
        if let Some(picture) = lock(&self.kept).pictures.get(address) {
            return Ok(Arc::clone(picture));
        }
        let loading = tokio::time::timeout(TIMEOUT, self.load(address));
        let late = |_| EngineError::new("picture_unreachable", address);
        let picture = Arc::new(loading.await.map_err(late)??);
        lock(&self.kept).add(address, &picture);
        Ok(picture)
    }

    async fn load(&self, address: &str) -> Result<Picture> {
        let refused = |_| EngineError::new("picture_refused", address);
        let missing = || EngineError::new("picture_unreachable", address);
        let unusable = || EngineError::new("picture_unusable", address);
        let mut url = Url::parse(address).map_err(refused)?;
        for _ in 0..=MOST_REDIRECTS {
            self.check(&url).await?;
            let request = self.client()?.get(url.clone()).header(ACCEPT, "image/*");
            let mut response = request.send().await.map_err(|_| missing())?;
            if response.status().is_redirection() {
                let next = response.headers().get(LOCATION);
                let next = next.and_then(|value| value.to_str().ok());
                url = next
                    .and_then(|next| url.join(next).ok())
                    .ok_or_else(missing)?;
                continue;
            }
            if !response.status().is_success() {
                return Err(missing());
            }
            let mut bytes = Vec::new();
            while let Some(piece) = response.chunk().await.map_err(|_| missing())? {
                bytes.extend_from_slice(&piece);
                if bytes.len() > MOST_BYTES {
                    return Err(unusable());
                }
            }
            let media_type = kind_of(&bytes).ok_or_else(unusable)?;
            return Ok(Picture { media_type, bytes });
        }
        Err(missing())
    }

    /// Refuses what is on this computer or in the network around it: opening a
    /// document must not press a button on somebody's router.
    async fn check(&self, url: &Url) -> Result<()> {
        let refused = || EngineError::new("picture_refused", url.as_str());
        let host = match url.scheme() {
            "http" | "https" => url.host_str().ok_or_else(refused)?,
            _ => return Err(refused()),
        };
        if let Ok(address) = host.trim_matches(['[', ']']).parse::<IpAddr>() {
            return is_public(address).then_some(()).ok_or_else(refused);
        }
        if is_local_name(host) {
            return Err(refused());
        }
        let public = match lookup_host((host, 0)).await {
            Ok(found) => {
                let public: Vec<SocketAddr> = found.filter(|one| is_public(one.ip())).collect();
                if public.is_empty() {
                    return Err(refused());
                }
                public
            }
            // Behind a proxy, only the proxy may know the name.
            Err(_) => Vec::new(),
        };
        lock(&self.names.0).insert(host.to_owned(), public);
        Ok(())
    }

    fn client(&self) -> Result<Client> {
        if let Some(client) = self.client.get() {
            return Ok(client.clone());
        }
        let failed = |error: reqwest::Error| EngineError::new("io_failed", error.to_string());
        let mut builder = Client::builder()
            .user_agent("owo-git-agent")
            .referer(false)
            // Every step is checked, see `load`.
            .redirect(Policy::none())
            .dns_resolver(self.names.clone());
        if let Some(proxy) = &self.proxy {
            builder = builder.proxy(Proxy::http(proxy).map_err(failed)?);
        }
        let client = builder.build().map_err(failed)?;
        Ok(self.client.get_or_init(|| client).clone())
    }
}

/// Names that were checked and where they may lead. So a name cannot change
/// its address between the check and the connection.
#[derive(Clone, Default)]
struct Names(Arc<Mutex<HashMap<String, Vec<SocketAddr>>>>);

impl Resolve for Names {
    fn resolve(&self, name: Name) -> Resolving {
        let name = name.as_str().to_owned();
        let known = lock(&self.0).get(&name).cloned();
        Box::pin(async move {
            let addresses = match known {
                Some(addresses) if addresses.is_empty() => return Err("unknown name".into()),
                Some(addresses) => addresses,
                // Never checked, so this is not from a document: it is the
                // proxy of the user, which may well be on this computer.
                None => lookup_host((name, 0)).await?.collect(),
            };
            Ok(Box::new(addresses.into_iter()) as Addrs)
        })
    }
}

#[derive(Default)]
struct Kept {
    pictures: HashMap<String, Arc<Picture>>,
    /// The oldest first.
    order: VecDeque<String>,
    bytes: usize,
}

impl Kept {
    fn add(&mut self, address: &str, picture: &Arc<Picture>) {
        let new = Arc::clone(picture);
        if self.pictures.insert(address.to_owned(), new).is_some() {
            return;
        }
        self.bytes += picture.bytes.len();
        self.order.push_back(address.to_owned());
        while self.bytes > MOST_KEPT
            && let Some(oldest) = self.order.pop_front()
        {
            if let Some(gone) = self.pictures.remove(&oldest) {
                self.bytes -= gone.bytes.len();
            }
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_picture_makes_room() {
        let mut kept = Kept::default();
        let picture = Arc::new(Picture {
            media_type: "image/png",
            bytes: vec![0; MOST_KEPT / 2],
        });
        for name in ["a", "b", "b", "c"] {
            kept.add(name, &picture);
        }
        let mut names: Vec<&str> = kept.pictures.keys().map(String::as_str).collect();
        names.sort();
        assert_eq!((names, kept.bytes), (vec!["b", "c"], MOST_KEPT));
    }
}
