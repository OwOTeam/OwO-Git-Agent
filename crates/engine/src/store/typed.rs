//! Folders that somebody typed.

use std::path::{Path, PathBuf};

/// `~` stands for the folder of the user, as in a terminal.
pub fn typed_folder(text: &str) -> PathBuf {
    let user = directories::BaseDirs::new();
    with_home(text, user.as_ref().map(|folders| folders.home_dir()))
}

fn with_home(text: &str, home: Option<&Path>) -> PathBuf {
    let text = text.trim();
    let rest = match text.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with(['/', '\\']) => rest,
        _ => return PathBuf::from(text),
    };
    match home {
        Some(home) => home.join(rest.trim_start_matches(['/', '\\'])),
        None => PathBuf::from(text),
    }
}

#[cfg(test)]
mod tests {
    use super::with_home;
    use std::path::Path;

    #[test]
    fn a_tilde_is_the_folder_of_the_user() {
        let typed = |text: &str| with_home(text, Some(Path::new("/home/me")));
        assert_eq!(typed(" ~/a b/项目 "), Path::new("/home/me/a b/项目"));
        assert_eq!(typed("~"), Path::new("/home/me"));
        // A name may begin like that.
        assert_eq!(typed("~x/y"), Path::new("~x/y"));
        assert_eq!(typed("/srv/~"), Path::new("/srv/~"));
        assert_eq!(with_home("~/a", None), Path::new("~/a"));
    }
}
