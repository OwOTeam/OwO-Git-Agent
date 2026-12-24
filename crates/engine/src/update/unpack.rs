//! Unpacks the archive of a release to the disk. Only for files whose
//! signature was checked; other archives stay in memory (`archive/`).

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use crate::error::{EngineError, Result};

/// Both libraries refuse names that lead out of the folder.
pub fn unpack(archive: &Path, folder: &Path, zipped: bool) -> Result<()> {
    let file = BufReader::new(File::open(archive)?);
    if zipped {
        let mut archive = zip::ZipArchive::new(file).map_err(incomplete)?;
        return archive.extract(folder).map_err(incomplete);
    }
    let file = flate2::bufread::GzDecoder::new(file);
    tar::Archive::new(file).unpack(folder).map_err(incomplete)
}

fn incomplete(error: impl std::fmt::Display) -> EngineError {
    EngineError::new("update_incomplete", error.to_string())
}
