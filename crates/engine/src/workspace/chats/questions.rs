//! Questions of the model to the user, while an answer is on its way.

use std::collections::HashMap;
use std::sync::Mutex;

use owo_git_domain::chat::{Consent, Question};
use tokio::sync::oneshot;

use super::super::terminals::random_id;
use super::super::{Workspace, lock};
use crate::ai::{Progress, ProgressSender};
use crate::error::{EngineError, Result};

#[derive(Default)]
pub struct Questions(Mutex<HashMap<String, oneshot::Sender<Consent>>>);

/// Takes the question back when the window is closed.
struct Open<'a>(&'a Questions, String);

impl Drop for Open<'_> {
    fn drop(&mut self) {
        lock(&self.0.0).remove(&self.1);
    }
}

impl Workspace {
    /// Waits however long it takes. If the user stops the answer, the question
    /// goes with it.
    pub(super) async fn ask_user(
        &self,
        progress: &ProgressSender,
        question: Question,
    ) -> Result<Consent> {
        let id = random_id()?;
        let (sender, answer) = oneshot::channel();
        lock(&self.questions.0).insert(id.clone(), sender);
        let _open = Open(&self.questions, id.clone());
        let sent = progress.send(Progress::Asks { id, question }).await;
        sent.map_err(|_| EngineError::code("cancelled"))?;
        answer.await.map_err(|_| EngineError::code("cancelled"))
    }

    /// Before the service stops. Nobody will answer any more.
    pub fn drop_questions(&self) {
        lock(&self.questions.0).clear();
    }

    pub fn answer_chat(&self, question: &str, consent: Consent) -> Result<()> {
        let sender = lock(&self.questions.0).remove(question);
        // Another window was faster, or the answer was stopped.
        let sender = sender.ok_or_else(|| EngineError::code("git_outdated_view"))?;
        let _ = sender.send(consent);
        Ok(())
    }
}
