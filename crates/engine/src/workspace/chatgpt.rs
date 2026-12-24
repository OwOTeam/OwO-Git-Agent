//! The ChatGPT account of the user, whose plan pays for questions (ADR-0027).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::task::AbortHandle;

use super::{Workspace, lock};
use crate::chatgpt::{self, API, ISSUER, Known, Listener, Session};
use crate::error::{EngineError, Result};
use crate::ledger::now;
use crate::store::{Home, read_json, write_json};

pub(super) const ID: &str = "chatgpt";
const FILE: &str = "chatgpt.json";
/// As long as somebody may look for a password.
const PATIENCE: Duration = Duration::from_secs(600);
/// A long answer must not outlive its access.
const EARLY: i64 = 600;

pub(super) struct Access {
    issuer: String,
    pub api: String,
    attempt: Mutex<Attempt>,
    /// The token for new access works only once, so one asks for it at a time.
    renewing: tokio::sync::Mutex<()>,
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
        let session = self.chatgpt_session().await;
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
        let mut remembered = self.remembered()?;
        if remembered.host.is_empty() {
            remembered.host = chatgpt::new_host()?;
            write_json(&self.home.config.join(FILE), &remembered)?;
        }
        let known = remembered.known.filter(|_| !other);
        let before = self.chatgpt_session().await;
        let hint = before.as_ref().filter(|_| known.is_some());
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
        let result = match begun.finish(callback).await {
            Ok((session, known)) => self.keep(&session, Some(known)).await.map(|()| session),
            Err(error) => Err(error),
        };
        let language = self.settings().language.unwrap_or_default();
        page.say(result.is_ok(), language).await;
        if !result?.plan {
            return Err(EngineError::code("chatgpt_declined"));
        }
        self.choose_first_model().await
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
        let Some(session) = self.chatgpt_session().await else {
            return Ok(true);
        };
        let ended = chatgpt::end(&self.chatgpt.issuer, &session).await;
        if let Err(error) = &ended {
            tracing::warn!(%error, "session with ChatGPT not ended");
        }
        self.secrets.remove(ID).await?;
        Ok(ended.is_ok())
    }

    /// Access for the next request, renewed if it ends soon.
    pub(super) async fn chatgpt_access(&self) -> Result<String> {
        let _guard = self.chatgpt.renewing.lock().await;
        let session = self.chatgpt_session().await;
        let session = session.ok_or_else(|| EngineError::code("chatgpt_signed_out"))?;
        if !session.plan {
            return Err(EngineError::code("chatgpt_declined"));
        }
        if session.ends_at - EARLY > now() {
            return Ok(session.access);
        }
        match chatgpt::renew(&self.chatgpt.issuer, &session).await {
            Ok(next) => {
                self.keep(&next, None).await?;
                Ok(next.access)
            }
            Err(error) if error.code == "chatgpt_signed_out" => {
                self.secrets.remove(ID).await?;
                Err(error)
            }
            // It is still good for a while.
            Err(_) if session.ends_at > now() + 30 => Ok(session.access),
            Err(error) => Err(error),
        }
    }

    pub(super) async fn chatgpt_session(&self) -> Option<Session> {
        let (text, _) = self.secrets.get(ID, None).await?;
        serde_json::from_str(&text).ok()
    }

    async fn keep(&self, session: &Session, known: Option<Known>) -> Result<()> {
        let text = serde_json::to_string(session).map_err(std::io::Error::from)?;
        self.secrets.set(ID, &text).await?;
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
