//! What a push has to send, as far as that can be told without packing it.

use std::collections::HashSet;
use std::time::Duration;

use owo_git_domain::address::github_repository;

use super::Git;
use crate::error::Result;
use crate::transfer::{Large, Load, Peer};

/// Then the push may take a while anyway, and the numbers of Git have to do.
const PATIENCE: Duration = Duration::from_secs(3);

impl Git {
    /// Looks at what there is to send while `work` sends it, so nobody waits.
    pub(super) async fn measuring<T>(
        &self,
        remote: Option<&str>,
        work: impl Future<Output = T>,
    ) -> T {
        let measure = async {
            if let (Some(transfer), Some(remote)) = (&self.transfer, remote)
                && let Ok(Ok(load)) = tokio::time::timeout(PATIENCE, self.load(remote)).await
            {
                transfer.carries(load);
            }
            std::future::pending::<T>().await
        };
        tokio::select! {
            result = work => result,
            result = measure => result,
        }
    }

    /// Everything in the branch in use that is not known to be on the remote.
    async fn load(&self, remote: &str) -> Result<Load> {
        let known = format!("--remotes={remote}");
        let args = ["rev-list", "--objects", "HEAD", "--not", &known];
        let objects = self.run(&args).await?;
        let format = "--batch-check=%(objecttype) %(objectsize:disk) %(rest)";
        let sizes = ["cat-file", "--buffer", format];
        let sizes = self.run_with_input(&sizes, &objects).await?;
        Ok(add_up(&String::from_utf8_lossy(&sizes)))
    }

    pub(super) async fn peer(&self, name: &str) -> Peer {
        let remotes = self.remotes().await.unwrap_or_default();
        let remote = remotes.iter().find(|remote| remote.name == name);
        let url = remote.map(|remote| remote.push_url.as_ref().unwrap_or(&remote.url));
        // It can also be an address by itself.
        let url = url.map_or(name, String::as_str);
        Peer {
            name: name.to_owned(),
            github: github_repository(url).is_some(),
            number: 1,
            count: 1,
        }
    }
}

/// Lines such as `blob 1234 docs/a file.md`.
fn add_up(sizes: &str) -> Load {
    let mut load = Load::default();
    let mut files = HashSet::new();
    for line in sizes.lines() {
        let mut fields = line.splitn(3, ' ');
        let (Some(kind), Some(size)) = (fields.next(), fields.next()) else {
            continue;
        };
        let Ok(size) = size.parse::<u64>() else {
            continue;
        };
        load.bytes += size;
        match (kind, fields.next()) {
            ("commit", _) => load.commits += 1,
            ("blob", Some(path)) => {
                files.insert(path);
                if load.largest.as_ref().is_none_or(|large| large.bytes < size) {
                    load.largest = Some(Large {
                        path: path.to_owned(),
                        bytes: size,
                    });
                }
            }
            _ => {}
        }
    }
    load.files = files.len() as u64;
    load
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_counts_once_and_the_largest_is_named() {
        let sizes = "commit 200 \ncommit 210 \ntree 40 \ntree 30 docs\nblob 900 docs/a file.md\n\
                     blob 1000 docs/a file.md\nblob 5 b\n1234 missing\n";
        let load = add_up(sizes);
        assert_eq!((load.bytes, load.commits, load.files), (2385, 2, 2));
        let largest = load.largest.unwrap();
        assert_eq!(
            (largest.path.as_str(), largest.bytes),
            ("docs/a file.md", 1000)
        );
    }
}
