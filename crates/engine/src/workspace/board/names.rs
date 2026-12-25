//! Titles and descriptions by a model. Nothing changes before the user has
//! compared them.

use owo_git_domain::board::naming::{MOST_NAMES, Named, Naming, NamingReply, naming, proposals};
use owo_git_domain::model::Language;
use owo_git_domain::redact::Masked;
use owo_git_domain::usage::{Feature, Tokens, rough_tokens};
use serde::Serialize;
use serde_json::{Value, json};

use super::BoardView;
use crate::ai::{
    Effort, Message, ProgressSender, Request, Speaker, find_provider, reply::json_part,
};
use crate::error::{EngineError, Result};
use crate::ledger::now;
use crate::workspace::Workspace;
use crate::workspace::cards::check_words;

/// What a request would send, to whom, and about what it costs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NamingCost {
    /// Its name, as people know it.
    pub provider: &'static str,
    pub model: String,
    /// Runs on this computer or in the own network.
    pub local: bool,
    /// Paid by a plan, so a request costs nothing more.
    pub plan: bool,
    pub cards: usize,
    pub characters: usize,
    /// Billionths of a dollar. `None` if the price is not known.
    pub cost: Option<u64>,
}

impl Workspace {
    /// Sends nothing.
    pub async fn plan_names(
        &self,
        id: &str,
        cards: &[String],
        language: Language,
    ) -> Result<NamingCost> {
        let repo = self.project(id)?;
        let model = self.model_to_show(&repo).await?;
        let asked = self.naming(id, &repo.name, cards, language).await?;
        let tokens = Tokens {
            input: rough_tokens(&asked.system) + rough_tokens(&asked.user),
            output: asked.expected_answer(),
            ..Tokens::default()
        };
        Ok(NamingCost {
            cost: self.ledger.cost(&model, &model.name, &tokens, now()),
            provider: find_provider(model.provider).map_or(model.provider, |spec| spec.name),
            local: model.local,
            plan: model.plan,
            cards: asked.cards.len(),
            characters: asked.user.chars().count(),
            model: model.name,
        })
    }

    /// Asks the model. The board stays as it is.
    pub async fn propose_names(
        &self,
        id: &str,
        cards: &[String],
        language: Language,
        progress: &ProgressSender,
    ) -> Result<Vec<Named>> {
        let repo = self.project(id)?;
        let model = self.model_for(&repo).await?;
        let asked = self.naming(id, &repo.name, cards, language).await?;
        let request = Request {
            system: asked.system.clone(),
            messages: vec![Message {
                speaker: Speaker::User,
                text: asked.user.clone(),
            }],
            schema: Some(schema()),
            effort: Effort::Low,
            tools: Vec::new(),
            rounds: Vec::new(),
        };
        let reply = self.ask(&model, &request, progress, id, Feature::Board);
        let reply = reply.await?.text;
        let reply: NamingReply = serde_json::from_str(json_part(&reply))
            .map_err(|error| EngineError::new("ai_bad_reply", error.to_string()))?;
        Ok(proposals(reply, &asked, &self.load_board(id)?))
    }

    /// Takes over what the user agreed to, or the words before that.
    pub fn name_cards(&self, id: &str, names: &[Named]) -> Result<BoardView> {
        for named in names {
            check_words(&named.title, &named.note)?;
        }
        self.change_board(id, |board| {
            board.name(names);
            Ok(())
        })
    }

    async fn naming(
        &self,
        id: &str,
        project: &str,
        cards: &[String],
        language: Language,
    ) -> Result<Naming> {
        if cards.len() > MOST_NAMES {
            return Err(EngineError::new("bad_request", "cards"));
        }
        let mut board = self.load_board(id)?;
        let talks = self.sorted_talks(id, &mut board).await?.0;
        let mut asked = naming(language, project, &talks, &board, cards);
        if asked.cards.is_empty() {
            return Err(EngineError::new("bad_request", "cards"));
        }
        asked.user = Masked::default().mask(&asked.user);
        Ok(asked)
    }
}

fn schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["names"],
        "properties": {
            "names": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["card", "title", "note"],
                    "properties": {
                        "card": { "type": "integer" },
                        "title": { "type": "string" },
                        "note": { "type": "string" }
                    }
                }
            }
        }
    })
}
