//! Pictures from the internet in documents, if the user wants them.

use std::sync::Arc;

use super::Workspace;
use crate::error::{EngineError, Result};
use crate::pictures::{OnlinePictures, Picture};

impl Workspace {
    /// Gets every picture through a proxy, for tests.
    pub fn with_picture_proxy(mut self, url: &str) -> Self {
        self.pictures = OnlinePictures::new(Some(url.to_owned()));
        self
    }

    /// Nothing leaves this computer unless the setting is on.
    pub async fn online_picture(&self, address: &str) -> Result<Arc<Picture>> {
        let off = || EngineError::new("pictures_off", address);
        if !self.settings().online_pictures {
            return Err(off());
        }
        let picture = self.pictures.get(address).await?;
        // Switched off while the picture was on its way.
        if !self.settings().online_pictures {
            self.pictures.forget();
            return Err(off());
        }
        Ok(picture)
    }
}
