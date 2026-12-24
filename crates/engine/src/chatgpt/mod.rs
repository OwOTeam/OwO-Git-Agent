//! Signs in with ChatGPT, so that questions can use the plan of the user
//! (ADR-0026). This is the way OpenAI describes for open-source programs: the
//! browser asks the user, and the answer comes to a small server that only
//! listens on this computer.

mod callback;
mod token;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use reqwest::{Client, Url};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

pub use callback::{Callback, Listener};
pub use token::Identity;

use crate::error::{EngineError, Result};
use crate::ledger::now;

pub const ISSUER: &str = "https://auth.openai.com";
pub const API: &str = "https://api.openai.com/v1";
/// Only for the first time. The answer brings a name of its own.
const FIRST_TIME: &str = "dynamic_agent_client";
const APP: &str = "OwO! Git Agent";
const SCOPES: &str =
    "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";
const PLAN: &str = "chatgpt.tokens.use.direct";
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// Where the sign-in is. Read from the provider, so it can move.
#[derive(Debug, Clone, Deserialize)]
struct Places {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    revocation_endpoint: Option<String>,
    jwks_uri: String,
}

/// What is needed for requests. Kept like a key, and never shown or logged.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Session {
    pub client: String,
    pub access: String,
    pub refresh: String,
    /// Helps to find the same account when signing in again.
    pub id_token: String,
    /// Seconds since 1970.
    pub ends_at: i64,
    /// The user agreed that the plan is used.
    pub plan: bool,
}

/// Who was signed in here before, so that OpenAI does not count this program
/// as a new one each time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Known {
    pub client: String,
    pub subject: String,
    pub email: String,
}

/// A sign-in that waits for the browser.
pub struct Attempt {
    places: Places,
    http: Client,
    /// `None` for the first time.
    known: Option<Known>,
    callback: String,
    state: String,
    nonce: String,
    verifier: String,
    /// What to open in the browser.
    pub url: String,
}

pub async fn begin(
    issuer: &str,
    host: &str,
    port: u16,
    known: Option<Known>,
    id_token: Option<&str>,
) -> Result<Attempt> {
    let http = client()?;
    let places = places(&http, issuer).await?;
    let (state, nonce, verifier) = (random()?, random()?, random()?);
    let callback = format!("http://127.0.0.1:{port}{}", callback::PATH);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(&verifier));
    let mut url = Url::parse(&places.authorization_endpoint).map_err(broken)?;
    {
        let mut query = url.query_pairs_mut();
        match &known {
            Some(known) => {
                query.append_pair("client_id", &known.client);
                query.append_pair("login_hint", &known.email);
                if let Some(token) = id_token {
                    query.append_pair("id_token_hint", token);
                }
            }
            None => {
                query.append_pair("client_id", FIRST_TIME);
                query.append_pair("agent_name_hint", APP);
            }
        }
        for (name, value) in [
            ("ext_agent_host_id", host),
            ("response_type", "code"),
            ("redirect_uri", &callback),
            ("scope", SCOPES),
            ("resource", API),
            ("state", &state),
            ("nonce", &nonce),
            ("code_challenge_method", "S256"),
            ("code_challenge", &challenge),
        ] {
            query.append_pair(name, value);
        }
    }
    Ok(Attempt {
        places,
        http,
        known,
        callback,
        state,
        nonce,
        verifier,
        url: url.into(),
    })
}

impl Attempt {
    pub fn is_answer(&self, callback: &Callback) -> bool {
        callback.get("state") == Some(self.state.as_str())
    }

    /// Exchanges the answer of the browser for tokens and checks whose they are.
    pub async fn finish(self, callback: Callback) -> Result<(Session, Known)> {
        if callback
            .get("iss")
            .is_some_and(|from| from != self.places.issuer)
        {
            return Err(failed("another issuer"));
        }
        if let Some(error) = callback.get("error") {
            return Err(match error {
                "access_denied" => EngineError::code("chatgpt_declined"),
                _ => failed(error),
            });
        }
        let named = callback.get("client_id");
        let client = match (&self.known, named) {
            (Some(known), None) => known.client.clone(),
            (Some(known), Some(named)) if known.client == named => known.client.clone(),
            (None, Some(named)) if named != FIRST_TIME => named.to_owned(),
            _ => return Err(failed("the registration is incomplete")),
        };
        let code = callback.get("code").ok_or_else(|| failed("no code"))?;
        let answer = post(
            &self.http,
            &self.places.token_endpoint,
            &[
                ("grant_type", "authorization_code"),
                ("client_id", &client),
                ("code", code),
                ("code_verifier", &self.verifier),
                ("redirect_uri", &self.callback),
                ("resource", API),
            ],
        )
        .await?;
        let id_token = answer["id_token"].as_str().unwrap_or_default().to_owned();
        let keys = read(&self.http, &self.places.jwks_uri).await?;
        let expected = token::Expected {
            issuer: &self.places.issuer,
            client: &client,
            nonce: &self.nonce,
            now: now(),
        };
        let Identity { subject, email } = token::check(&id_token, &keys, &expected)?;
        if self.known.is_some_and(|known| known.subject != subject) {
            return Err(failed("another account"));
        }
        let session = session(&answer, &client, id_token)?;
        let known = Known {
            client,
            subject,
            email,
        };
        Ok((session, known))
    }
}

/// Access ends after an hour. The token for the next one is used up by this.
pub async fn renew(issuer: &str, old: &Session) -> Result<Session> {
    let http = client()?;
    let places = places(&http, issuer).await?;
    let fields = [
        ("grant_type", "refresh_token"),
        ("client_id", old.client.as_str()),
        ("refresh_token", old.refresh.as_str()),
        ("resource", API),
    ];
    let answer = post(&http, &places.token_endpoint, &fields).await?;
    let id_token = answer["id_token"].as_str().unwrap_or(&old.id_token);
    let mut next = session(&answer, &old.client, id_token.to_owned())?;
    if answer["scope"].is_null() {
        next.plan = old.plan;
    }
    Ok(next)
}

/// Tells OpenAI that the tokens are no longer used.
pub async fn end(issuer: &str, session: &Session) -> Result<()> {
    let http = client()?;
    let places = places(&http, issuer).await?;
    let missing = || failed("no way to end the session");
    let url = places.revocation_endpoint.ok_or_else(missing)?;
    let fields = [
        ("token", session.refresh.as_str()),
        ("token_type_hint", "refresh_token"),
        ("client_id", session.client.as_str()),
    ];
    let response = send(&http, &url, &fields).await?;
    if response.status().is_success() {
        return Ok(());
    }
    Err(failed(&response.status().to_string()))
}

/// `urn:uuid:` and a random number. It names this computer to OpenAI and says
/// nothing about it.
pub fn new_host() -> Result<String> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| EngineError::code("no_random"))?;
    // Version 4, as the standard wants it.
    bytes[6] = bytes[6] & 0x0f | 0x40;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    let part = |from: usize, to: usize| &hex[from..to];
    let (a, b, c, d, e) = (
        part(0, 8),
        part(8, 12),
        part(12, 16),
        part(16, 20),
        part(20, 32),
    );
    Ok(format!("urn:uuid:{a}-{b}-{c}-{d}-{e}"))
}

fn session(answer: &Value, client: &str, id_token: String) -> Result<Session> {
    let text = |name: &str| {
        let value = answer[name].as_str().filter(|text| !text.is_empty());
        value.map(str::to_owned).ok_or_else(|| failed(name))
    };
    let scopes = answer["scope"].as_str().unwrap_or_default();
    Ok(Session {
        client: client.to_owned(),
        access: text("access_token")?,
        refresh: text("refresh_token")?,
        id_token,
        ends_at: now() + answer["expires_in"].as_i64().unwrap_or(3600),
        plan: scopes.split(' ').any(|scope| scope == PLAN),
    })
}

fn client() -> Result<Client> {
    let client = Client::builder().timeout(TIMEOUT);
    // A redirect could carry a token to another host.
    let client = client.redirect(reqwest::redirect::Policy::none());
    client.build().map_err(unreachable)
}

async fn places(http: &Client, issuer: &str) -> Result<Places> {
    let url = format!("{issuer}/.well-known/openid-configuration");
    let places: Places = serde_json::from_value(read(http, &url).await?).map_err(broken)?;
    if places.issuer != issuer {
        return Err(failed("another issuer"));
    }
    for url in [
        &places.authorization_endpoint,
        &places.token_endpoint,
        &places.jwks_uri,
    ] {
        crate::ai::check_url(url).map_err(|_| failed("an unsafe address"))?;
    }
    Ok(places)
}

async fn read(http: &Client, url: &str) -> Result<Value> {
    let response = http.get(url).send().await.map_err(unreachable)?;
    if !response.status().is_success() {
        return Err(failed(&response.status().to_string()));
    }
    response.json().await.map_err(unreachable)
}

async fn send(http: &Client, url: &str, fields: &[(&str, &str)]) -> Result<reqwest::Response> {
    // Only to write the fields in the form of a web page.
    let mut form = Url::parse("form:/").map_err(broken)?;
    form.query_pairs_mut().extend_pairs(fields);
    let request = http
        .post(url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(form.query().unwrap_or_default().to_owned());
    request.send().await.map_err(unreachable)
}

async fn post(http: &Client, url: &str, fields: &[(&str, &str)]) -> Result<Value> {
    let response = send(http, url, fields).await?;
    let status = response.status();
    let answer: Value = response.json().await.unwrap_or_default();
    if status.is_success() {
        return Ok(answer);
    }
    if status.is_server_error() {
        return Err(EngineError::new("ai_unavailable", status.to_string()));
    }
    // Two shapes are in use.
    let code = answer["error"]
        .as_str()
        .or(answer["error"]["code"].as_str());
    let code = code.unwrap_or_default();
    let is_over = matches!(
        code,
        "invalid_grant"
            | "invalid_refresh_token"
            | "token_expired"
            | "refresh_token_expired"
            | "refresh_token_invalidated"
            | "refresh_token_reused"
    );
    Err(if is_over {
        EngineError::code("chatgpt_signed_out")
    } else {
        failed(&format!("{status} {code}"))
    })
}

fn random() -> Result<String> {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| EngineError::code("no_random"))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn failed(why: &str) -> EngineError {
    EngineError::new("chatgpt_sign_in_failed", why)
}

fn broken(error: impl std::fmt::Display) -> EngineError {
    failed(&error.to_string())
}

/// Without the address, which can contain a token.
fn unreachable(error: reqwest::Error) -> EngineError {
    EngineError::new("ai_unreachable", error.without_url().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_computer_the_way_the_standard_wants() {
        let host = new_host().unwrap();
        let parts: Vec<&str> = host.strip_prefix("urn:uuid:").unwrap().split('-').collect();
        let lengths: Vec<usize> = parts.iter().map(|part| part.len()).collect();
        assert_eq!(lengths, [8, 4, 4, 4, 12]);
        assert!(parts[2].starts_with('4') && "89ab".contains(&parts[3][..1]));
        assert_ne!(host, new_host().unwrap());
    }
}
