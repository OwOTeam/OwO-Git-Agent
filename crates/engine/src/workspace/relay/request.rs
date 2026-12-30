//! The two client protocols share billing and interruption rules.
use super::lock;
use super::{EngineError, Result, Turn, Workspace};
use crate::store::UNREADABLE;
use owo_git_domain::usage::Feature;

impl Workspace {
    /// The relay has its own wire history but uses the same price and entry
    /// lifetime as ask. Never also call Ledger::task for this turn.
    pub(super) async fn relay_request(
        &self,
        target: (crate::ai::Connection, bool),
        turn: Option<&Turn>,
        body: &serde_json::Value,
        thoughts: &mut crate::ai::relay::Thoughts,
        output: Option<&crate::ai::relay::Output>,
    ) -> Result<Vec<serde_json::Value>> {
        let (connection, local) = target;
        let request = crate::ai::relay::Request::new(&connection, body, thoughts)?;
        let mut model = crate::ai::connect(connection)?;
        model.local = local;
        let (project, feature) =
            turn.map_or(("", Feature::Test), |t| (t.project.as_str(), Feature::Task));
        let mut entry = self.ledger.begin(&model, project, feature);
        entry.task = turn.and_then(|t| self.live_task(project, &t.task).ok());
        let retry = turn.map(|t| t.attempt("responses".into()));
        let result = request
            .run(&mut entry.bill, thoughts, output)
            .await
            .inspect_err(|error| entry.fail(error.code));
        if let (Some(turn), Some(retry)) = (turn, retry) {
            turn.finished(&result, entry.bill.reached, retry);
        }
        result
    }
}

impl Turn {
    // Claim a retry at admission. Two concurrent first attempts with identical
    // bodies can each receive one rejection before either is retried.
    pub(super) fn attempt(&self, key: String) -> (String, bool) {
        let mut pending = lock(&self.retried);
        let mut retry = false;
        if let Some(count) = pending.get_mut(&key) {
            retry = true;
            *count -= 1;
            if *count == 0 {
                pending.remove(&key);
            }
        }
        (key, retry)
    }

    /// The project, the address or the key is not what was agreed to. If the
    /// keyring only does not answer, nothing is sent, and the task may ask again.
    pub(super) fn refused(&self, error: &EngineError) {
        if error.code != UNREADABLE {
            self.stopped.cancel();
        }
    }

    pub(super) fn finished<T>(
        &self,
        result: &Result<T>,
        reached: bool,
        (key, already): (String, bool),
    ) {
        let Err(error) = result else { return };
        let retry = matches!(error.code, "ai_rate_limited" | "ai_unavailable");
        if retry && !reached && !already {
            let mut pending = lock(&self.retried);
            if pending.len() < 128 {
                *pending.entry(key).or_default() += 1;
                return;
            }
        }
        if reached
            || retry
            || matches!(
                error.code,
                "cancelled"
                    | "ai_interrupted"
                    | "ai_timeout"
                    | "ai_unreachable"
                    | "ai_bad_reply"
                    | "ai_reply_cut"
            )
        {
            self.stopped.cancel();
        }
    }
}
