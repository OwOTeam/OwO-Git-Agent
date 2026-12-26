//! Digests with a key of this computer: they tell whether something is the
//! same as before, and nobody can find out what it was by trying.

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use crate::error::{EngineError, Result};

pub(crate) fn new_key() -> Result<String> {
    let mut random = [0; 32];
    getrandom::fill(&mut random).map_err(|_| EngineError::code("no_random"))?;
    Ok(hex(&random))
}

pub(crate) fn digest(key: &[u8], parts: &[impl AsRef<[u8]>]) -> String {
    // Any length is a valid key.
    let Ok(mut code) = Hmac::<Sha256>::new_from_slice(key) else {
        return String::new();
    };
    for part in parts {
        code.update(part.as_ref());
        code.update(&[0]);
    }
    hex(&code.finalize().into_bytes()[..16])
}

/// Takes as long for a wrong key as for the right one.
pub(crate) fn same(left: &str, right: &str) -> bool {
    let pairs = left.bytes().zip(right.bytes());
    let differences = pairs.fold(0, |found, (a, b)| found | (a ^ b));
    left.len() == right.len() && differences == 0
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
