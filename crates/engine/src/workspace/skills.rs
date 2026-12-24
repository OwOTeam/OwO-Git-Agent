//! Skills of the agents on this computer, for all projects or one.

use std::path::PathBuf;

use super::Workspace;
use crate::error::{EngineError, Result};
use crate::skills::{
    MARKET, Market, MarketSkill, MarketSkillDetail, SkillChange, SkillList, SkillText, Skills,
};
use crate::store::Home;

/// Folder with the skills of the user, and address of the registry.
pub(super) struct SkillPlaces {
    pub(super) user: Option<PathBuf>,
    market: String,
}

impl SkillPlaces {
    pub(super) fn new(home: &Home) -> Self {
        if home.isolated {
            // Tests must not see or change the real agents.
            let market = std::env::var("OWO_GIT_AGENT_SKILLS_API");
            return SkillPlaces {
                user: Some(home.data.join("user")),
                market: market.unwrap_or_else(|_| MARKET.to_owned()),
            };
        }
        SkillPlaces {
            user: directories::BaseDirs::new().map(|folders| folders.home_dir().to_path_buf()),
            market: MARKET.to_owned(),
        }
    }
}

impl Workspace {
    /// For tests: another registry.
    pub fn with_market(mut self, base_url: &str) -> Self {
        self.skill_places.market = base_url.to_owned();
        self
    }

    pub(super) fn skills_of(&self, project: Option<&str>) -> Result<Skills> {
        let user = self.skill_places.user.clone();
        let user = user.ok_or_else(|| EngineError::code("no_home_folder"))?;
        let project = match project {
            Some(id) => Some(PathBuf::from(self.repo(id)?.path)),
            None => None,
        };
        Ok(Skills::new(user, project))
    }

    pub async fn skills(&self, project: Option<&str>) -> Result<SkillList> {
        let skills = self.skills_of(project)?;
        waiting(move || Ok(skills.list())).await
    }

    pub async fn skill_text(&self, project: Option<&str>, id: &str) -> Result<SkillText> {
        let (skills, id) = (self.skills_of(project)?, id.to_owned());
        waiting(move || skills.text(&id)).await
    }

    pub async fn change_skill(
        &self,
        project: Option<&str>,
        change: SkillChange,
    ) -> Result<SkillList> {
        let skills = self.skills_of(project)?;
        let _guard = self.skill_lock.lock().await;
        waiting(move || {
            skills.change(&change)?;
            Ok(skills.list())
        })
        .await
    }

    pub async fn search_skills(&self, words: &str) -> Result<Vec<MarketSkill>> {
        Market::new(&self.skill_places.market)?.search(words).await
    }

    pub async fn market_skill(&self, id: &str) -> Result<MarketSkillDetail> {
        Market::new(&self.skill_places.market)?.detail(id).await
    }

    /// `hash` is what the user has read. If the registry has something else by
    /// now, nothing is installed.
    pub async fn install_skill(
        &self,
        project: Option<&str>,
        id: &str,
        hash: &str,
        agents: Vec<String>,
    ) -> Result<SkillList> {
        let skills = self.skills_of(project)?;
        let skill = self.market_skill(id).await?;
        if skill.hash != hash {
            return Err(EngineError::new("skill_changed", id));
        }
        let _guard = self.skill_lock.lock().await;
        waiting(move || {
            skills.install(&skill, &agents)?;
            Ok(skills.list())
        })
        .await
    }
}

/// Reads and writes files on a thread that may wait for the disk.
pub(super) async fn waiting<T: Send + 'static>(
    action: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(action)
        .await
        .map_err(|error| EngineError::new("io_failed", error.to_string()))?
}
