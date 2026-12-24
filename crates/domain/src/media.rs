//! Files that may be handed to the player of the system.

/// Sound and film. The same endings as in `web/src/lib/formats.ts`, which a
/// test compares. Nothing that could be a program belongs here.
const ENDINGS: &[&str] = &[
    "mp3", "wav", "ogg", "oga", "opus", "flac", "m4a", "aac", "weba", "mp4", "m4v", "webm", "ogv",
    "mov", "mkv", "avi", "wmv", "mpg", "mpeg", "wma", "aif", "aiff", "mid", "midi",
];

/// Whether the system opens this file with a player, judged by its name, as
/// the system does it, too.
pub fn is_media(path: &str) -> bool {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let ending = name
        .rsplit_once('.')
        .map(|(_, ending)| ending.to_lowercase());
    ending.is_some_and(|ending| ENDINGS.contains(&ending.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_sound_and_film() {
        for path in ["a.mp4", "film/Trip.MKV", "x.tar.mp3", ".hidden.wav"] {
            assert!(is_media(path), "{path}");
        }
        for path in [
            "run.sh",
            "mp4",
            "a.mp4.exe",
            "a.mp4/run",
            "a.mp4\\run",
            "a.desktop",
            "a.mp4 ",
            "a.",
            "",
        ] {
            assert!(!is_media(path), "{path}");
        }
    }
}
