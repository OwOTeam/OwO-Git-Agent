use super::{Workspace, agent_models, lock};
use crate::{Result, store::write_settings};
use owo_git_domain::model::Settings;

impl Workspace {
    pub fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }

    pub fn save_settings(&self, settings: Settings) -> Result<Settings> {
        agent_models::check_models(&settings.agent_models)?;
        // Do not block unrelated changes when a key was removed after selection.
        if let Some(id) = &settings.default_provider
            && self.settings().default_provider != settings.default_provider
        {
            self.check_default(id)?;
        }
        self.update_read_settings(&settings, || {
            write_settings(&self.home.config.join("settings.json"), &settings)?;
            if !settings.online_pictures {
                self.pictures.forget();
            }
            Ok(())
        })?;
        self.forget_refused_talks();
        Ok(settings)
    }
}
