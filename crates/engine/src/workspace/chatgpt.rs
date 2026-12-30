//! The ChatGPT account of the user, whose plan pays for questions (ADR-0027).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::task::AbortHandle;

use super::{Workspace, lock};
use crate::chatgpt::{self, API, Callback, ISSUER, Known, Listener, Session};
use crate::error::{EngineError, Result};
use crate::ledger::now;
use crate::store::{Home, read_json, write_json};

pub(super) const ID: &str = "chatgpt";
const FILE: &str = "chatgpt.json";
/// As long as somebody may look for a password.
const PATIENCE: Duration = Duration::from_secs(600);
/// A long answer must not outlive its access. OpenAI only renews it in the last
/// minutes, so not any earlier.
const EARLY: i64 = 300;

pub(super) struct Access {
    issuer: String,
    pub api: String,
    attempt: Mutex<Attempt>,
    /// The token for new access works only once, so one asks for it at a time.
    renewing: tokio::sync::Mutex<()>,
    /// Renewed, but the keyring did not take it. What is in there has been used
    /// up, so without this one the user would have to sign in again.
    unsaved: Mutex<Option<Session>>,
}

#[derive(Default)]
struct Attempt {
    url: Option<String>,
    task: Option<AbortHandle>,
    error: Option<&'static str>,
}

/// Stays after signing out: this program then remains the same one for OpenAI.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Remembered {
    host: String,
    known: Option<Known>,
    /// What OpenAI called this program in a first sign-in that it then refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    refused: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChatGptView {
    pub signed_in: bool,
    /// Also of the account that was signed in last.
    pub email: Option<String>,
    /// The user agreed that the plan is used.
    pub plan: bool,
    pub model: String,
    /// Waits for the user on this page.
    pub url: Option<String>,
    /// Why the last attempt failed.
    pub error: Option<&'static str>,
}

impl Access {
    pub fn new(home: &Home) -> Self {
        // Tests name a replacement. Everybody else gets the real service.
        let variable = |name| home.isolated.then(|| std::env::var(name).ok()).flatten();
        let other = variable("OWO_GIT_AGENT_CHATGPT");
        Access {
            issuer: other.clone().unwrap_or_else(|| ISSUER.to_owned()),
            api: other.map_or_else(|| API.to_owned(), |url| format!("{url}/v1")),
            attempt: Mutex::default(),
            renewing: tokio::sync::Mutex::default(),
            unsaved: Mutex::default(),
        }
    }
}

impl Workspace {
    /// For tests: another place to sign in and to ask.
    pub fn with_chatgpt(mut self, url: &str) -> Self {
        self.chatgpt.issuer = url.to_owned();
        self.chatgpt.api = format!("{url}/v1");
        self
    }

    pub async fn chatgpt(&self) -> Result<ChatGptView> {
        let session = self.chatgpt_session().await?;
        let known = self.remembered()?.known;
        let model = self.chosen_model(ID);
        let attempt = lock(&self.chatgpt.attempt);
        Ok(ChatGptView {
            signed_in: session.is_some(),
            plan: session.is_some_and(|session| session.plan),
            email: known
                .map(|known| known.email)
                .filter(|email| !email.is_empty()),
            model,
            url: attempt.url.clone(),
            error: attempt.error,
        })
    }

    /// Returns the page to open in the browser. The rest happens by itself.
    /// `other` lets the user choose another account.
    pub async fn chatgpt_sign_in(self: &Arc<Self>, other: bool) -> Result<String> {
        self.chatgpt_cancel();
        let before = self.kept_session().await?;
        let mut remembered = self.remembered()?;
        if remembered.host.is_empty() {
            remembered.host = chatgpt::new_host()?;
        }
        // After a refusal OpenAI wants the same name again, and then its page says
        // what is wrong. Only once, so that nobody is stuck with it.
        let refused = remembered.refused.take();
        write_json(&self.home.config.join(FILE), &remembered)?;
        let known = remembered.known.filter(|_| !other);
        let known = known.or(refused.map(Known::unfinished));
        let is_same = |session: &&Session| {
            known
                .as_ref()
                .is_some_and(|known| known.client == session.client)
        };
        let hint = before.as_ref().filter(is_same);
        let hint = hint.map(|session| session.id_token.as_str());
        let (listener, port) = Listener::open().await?;
        let issuer = &self.chatgpt.issuer;
        let begun = chatgpt::begin(issuer, &remembered.host, port, known, hint).await?;
        let url = begun.url.clone();
        let workspace = Arc::clone(self);
        let mut attempt = lock(&self.chatgpt.attempt);
        let task = tokio::spawn(async move {
            let wait = workspace.finish_sign_in(&listener, begun);
            let result = tokio::time::timeout(PATIENCE, wait).await;
            let error = match result {
                Ok(Ok(())) => None,
                Ok(Err(error)) => {
                    tracing::warn!(%error, "sign-in with ChatGPT");
                    Some(error.code)
                }
                Err(_) => Some("chatgpt_sign_in_failed"),
            };
            *lock(&workspace.chatgpt.attempt) = Attempt {
                error,
                ..Attempt::default()
            };
        });
        *attempt = Attempt {
            url: Some(url.clone()),
            task: Some(task.abort_handle()),
            error: None,
        };
        Ok(url)
    }

    async fn finish_sign_in(&self, listener: &Listener, begun: chatgpt::Attempt) -> Result<()> {
        let (callback, page) = listener.wait(|callback| begun.is_answer(callback)).await?;
        let result = self.exchange(begun, &callback).await;
        let language = self.settings().language.unwrap_or_default();
        page.say(result.is_ok(), language).await;
        if !result?.plan {
            return Err(EngineError::code("chatgpt_declined"));
        }
        self.choose_first_model().await
    }

    async fn exchange(&self, begun: chatgpt::Attempt, callback: &Callback) -> Result<Session> {
        let client = begun.client(callback)?;
        let is_first = begun.is_first();
        match begun.finish(callback, client.clone()).await {
            Ok((session, known)) => {
                self.keep(&session, Some(known)).await?;
                Ok(session)
            }
            Err(error) => {
                if is_first && error.code == "chatgpt_refused" {
                    let mut remembered = self.remembered()?;
                    remembered.refused = Some(client);
                    write_json(&self.home.config.join(FILE), &remembered)?;
                }
                Err(error)
            }
        }
    }

    /// The first model of the list is the one OpenAI recommends.
    async fn choose_first_model(&self) -> Result<()> {
        if self.chosen_model(ID).is_empty()
            && let Some(model) = self.provider_models(ID).await?.into_iter().next()
        {
            self.choose_model(ID, &model)?;
        }
        let mut settings = self.settings();
        if settings.default_provider.is_none() {
            settings.default_provider = Some(ID.to_owned());
            self.save_settings(settings)?;
        }
        Ok(())
    }

    pub fn chatgpt_cancel(&self) {
        let mut attempt = lock(&self.chatgpt.attempt);
        if let Some(task) = attempt.task.take() {
            task.abort();
        }
        *attempt = Attempt::default();
    }

    /// Returns whether OpenAI has ended the session as well. Here it is gone in
    /// any case.
    pub async fn chatgpt_sign_out(&self) -> Result<bool> {
        self.chatgpt_cancel();
        let _guard = self.chatgpt.renewing.lock().await;
        let Some(session) = self.kept_session().await? else {
            return Ok(true);
        };
        // First here. If the keyring does not answer, nothing has happened yet.
        self.secrets.remove(ID).await?;
        *lock(&self.chatgpt.unsaved) = None;
        let ended = if session.refresh.is_empty() {
            Ok(())
        } else {
            chatgpt::end(&self.chatgpt.issuer, &session).await
        };
        if let Err(error) = &ended {
            tracing::warn!(%error, "session with ChatGPT not ended");
        }
        Ok(ended.is_ok())
    }

    /// Access for the next request, renewed if it ends soon.
    pub(super) async fn chatgpt_access(&self) -> Result<String> {
        let _guard = self.chatgpt.renewing.lock().await;
        self.save_renewed().await;
        let session = self.chatgpt_session().await?;
        let session = session.ok_or_else(|| EngineError::code("chatgpt_signed_out"))?;
        if !session.plan {
            return Err(EngineError::code("chatgpt_declined"));
        }
        let now = now();
        let can_renew = !session.refresh.is_empty() && session.renew_from <= now;
        if session.ends_at - EARLY > now || (session.ends_at > now && !can_renew) {
            return Ok(session.access);
        }
        match chatgpt::renew(&self.chatgpt.issuer, &session).await {
            Ok(next) => {
                *lock(&self.chatgpt.unsaved) = Some(next.clone());
                self.save_renewed().await;
                Ok(next.access)
            }
            Err(error) if error.code == "chatgpt_signed_out" => {
                tracing::warn!(%error, "access to ChatGPT not renewed");
                // Do not ask again with the same token. What is left of this
                // access is still good.
                let last = Session {
                    refresh: String::new(),
                    ..session
                };
                self.keep(&last, None).await?;
                if last.ends_at > now {
                    Ok(last.access)
                } else {
                    Err(error)
                }
            }
            // It is still good for a while.
            Err(_) if session.ends_at > now + 30 => Ok(session.access),
            Err(error) => Err(error),
        }
    }

    /// `None` if nobody is signed in, and an error if that cannot be said now.
    pub(super) async fn chatgpt_session(&self) -> Result<Option<Session>> {
        let session = self.kept_session().await?;
        Ok(session.filter(|session| !session.is_over()))
    }

    /// The address of the account whose plan answers questions.
    pub(super) async fn chatgpt_payer(&self) -> Option<String> {
        let session = self.chatgpt_session().await.ok()??;
        if !session.plan {
            return None;
        }
        let known = self.remembered().ok()?.known?;
        Some(known.email).filter(|email| !email.is_empty())
    }

    /// Also one that is over.
    async fn kept_session(&self) -> Result<Option<Session>> {
        if let Some(session) = &*lock(&self.chatgpt.unsaved) {
            return Ok(Some(session.clone()));
        }
        let kept = self.secrets.get(ID).await?;
        Ok(kept.and_then(|(text, _)| serde_json::from_str(&text).ok()))
    }

    /// Does nothing if everything is saved. Otherwise the next question tries again.
    async fn save_renewed(&self) {
        let renewed = lock(&self.chatgpt.unsaved).clone();
        if let Some(session) = renewed
            && let Err(error) = self.keep(&session, None).await
        {
            tracing::warn!(code = error.code, "access to ChatGPT not saved");
        }
    }

    async fn keep(&self, session: &Session, known: Option<Known>) -> Result<()> {
        let text = serde_json::to_string(session).map_err(std::io::Error::from)?;
        self.secrets.set(ID, &text).await?;
        *lock(&self.chatgpt.unsaved) = None;
        if known.is_some() {
            let remembered = Remembered {
                known,
                ..self.remembered()?
            };
            write_json(&self.home.config.join(FILE), &remembered)?;
        }
        Ok(())
    }

    fn remembered(&self) -> Result<Remembered> {
        Ok(read_json(&self.home.config.join(FILE))?.unwrap_or_default())
    }
}
