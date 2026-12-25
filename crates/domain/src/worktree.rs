//! Several folders of one repository, each with its own branch. Git calls them
//! worktrees.

/// One of the folders, as `git worktree list --porcelain -z` describes it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Checkout {
    pub path: String,
    /// `None` before the first commit.
    pub head: Option<String>,
    /// `None` if a commit is checked out instead of a branch.
    pub branch: Option<String>,
    /// Without files: only the history is there.
    pub bare: bool,
    /// Must not be deleted. The reason can be empty.
    pub locked: Option<String>,
    /// Git would forget it, usually because the folder is gone.
    pub lost: bool,
}

/// The first one is the folder in which the repository was made.
pub fn parse_checkouts(output: &[u8]) -> Vec<Checkout> {
    let text = String::from_utf8_lossy(output);
    let mut all: Vec<Checkout> = Vec::new();
    for line in text.split('\0') {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        if word == "worktree" {
            all.push(Checkout {
                path: rest.to_owned(),
                ..Checkout::default()
            });
            continue;
        }
        let Some(one) = all.last_mut() else {
            continue;
        };
        match word {
            // Zeros stand for a branch without a commit.
            "HEAD" => one.head = Some(rest.to_owned()).filter(|id| id.contains(|c| c != '0')),
            "branch" => {
                let name = rest.strip_prefix("refs/heads/").unwrap_or(rest);
                one.branch = Some(name.to_owned());
            }
            "bare" => one.bare = true,
            "locked" => one.locked = Some(rest.to_owned()),
            "prunable" => one.lost = true,
            _ => {}
        }
    }
    all
}

/// The name of a folder for this branch, next to the project.
pub fn folder_name(project: &str, branch: &str) -> String {
    let allowed = |c: char| {
        if c.is_alphanumeric() || "._-".contains(c) {
            c
        } else {
            '-'
        }
    };
    let branch: String = branch.chars().map(allowed).collect();
    let name = format!("{project}-{}", branch.trim_matches(['-', '.']));
    name.trim_end_matches(['-', '.']).to_owned()
}

#[cfg(test)]
mod tests {
    use super::{Checkout, folder_name, parse_checkouts};

    #[test]
    fn reads_what_git_says_about_the_folders() {
        let output = "worktree /p/my 网店\0HEAD aaa1\0branch refs/heads/main\0\0\
            worktree /p/topic\0HEAD bbb2\0branch refs/heads/feat/topic\0locked on a stick\0\0\
            worktree /p/gone\0HEAD ccc3\0detached\0locked\0prunable gitdir file points to non-existent location\0\0\
            worktree /p/new\0HEAD 0000\0branch refs/heads/new\0\0";
        let found = parse_checkouts(output.as_bytes());
        let main = Checkout {
            path: "/p/my 网店".into(),
            head: Some("aaa1".into()),
            branch: Some("main".into()),
            ..Checkout::default()
        };
        assert_eq!(found[0], main);
        assert_eq!(found[1].branch.as_deref(), Some("feat/topic"));
        assert_eq!(found[1].locked.as_deref(), Some("on a stick"));
        assert_eq!((found[2].branch.as_deref(), found[2].lost), (None, true));
        assert_eq!(found[2].locked.as_deref(), Some(""));
        assert_eq!((found.len(), found[3].head.as_deref()), (4, None));
        assert!(parse_checkouts(b"").is_empty());
        let bare = parse_checkouts(b"worktree /p/x.git\0bare\0\0");
        assert!(bare[0].bare && bare[0].head.is_none());
    }

    #[test]
    fn names_of_branches_become_names_of_folders() {
        assert_eq!(folder_name("shop", "feat/登录 page"), "shop-feat-登录-page");
        assert_eq!(folder_name("shop", "v1.2"), "shop-v1.2");
        // Windows drops dots and slashes at the end, or refuses them.
        assert_eq!(folder_name("shop", "a:b*."), "shop-a-b");
        assert_eq!(folder_name("shop", "///"), "shop");
    }
}
