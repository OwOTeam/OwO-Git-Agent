//! A second repository that borrows the commits of the first one.

use std::path::Path;

use owo_git_domain::rehearsal::Moment;

use crate::error::{EngineError, Result};
use crate::git::Git;
use crate::git::run::Network;
use crate::git::snapshot::copy_index;
use crate::true_path::true_path;

/// Settings of the project that change the result and start nothing.
const SETTINGS: [&str; 12] = [
    "branch.",
    "commit.cleanup",
    "core.autocrlf",
    "core.eol",
    "core.filemode",
    "core.ignorecase",
    "core.symlinks",
    "extensions.objectformat",
    "merge.ff",
    "pull.",
    "rebase.",
    "user.",
];
/// Files of the copy are written as Git keeps them. A file can stand in the
/// folder in another way than Git would write it today, for example with other
/// ends of lines, and still count as unchanged. Converted, it would not.
const AS_KEPT: &str = "* -text !eol !ident !working-tree-encoding\n";
/// What Git keeps about an operation that is not finished.
const UNFINISHED: [&str; 12] = [
    "AUTO_MERGE",
    "CHERRY_PICK_HEAD",
    "MERGE_HEAD",
    "MERGE_MODE",
    "MERGE_MSG",
    "ORIG_HEAD",
    "REVERT_HEAD",
    "SQUASH_MSG",
    "logs/HEAD",
    "rebase-apply",
    "rebase-merge",
    "sequencer",
];

/// Branches follow a remote only if it is known. Nothing can be reached there.
pub(super) fn is_harmless(name: &str) -> bool {
    // These can name a way to merge, which is a program.
    let merges = name.ends_with(".mergeoptions") || matches!(name, "pull.twohead" | "pull.octopus");
    let known = !merges && SETTINGS.iter().any(|known| name.starts_with(known));
    known || (name.starts_with("remote.") && (name.ends_with(".url") || name.ends_with(".fetch")))
}

impl Git {
    /// `files` is a snapshot, and `now` says where all branches point.
    pub(super) async fn copy_to(&self, folder: &Path, files: &str, now: &Moment) -> Result<Git> {
        tokio::fs::create_dir_all(folder).await?;
        let copy = Git {
            stands_for: Some(self.path().to_owned()),
            ..Git::cut_off(folder)
        };
        let format = self.line(&["rev-parse", "--show-object-format"]).await?;
        copy.run(&["init", "--quiet", &format!("--object-format={format}")])
            .await?;
        let of = async |name: &str| {
            let path = self.line(&["rev-parse", "--git-path", name]).await?;
            Ok::<_, EngineError>(self.path().join(path))
        };
        let git = folder.join(".git");
        let objects = true_path(of("objects").await?)?;
        let borrowed = format!("{}\n", objects.display());
        tokio::fs::create_dir_all(git.join("objects/info")).await?;
        tokio::fs::write(git.join("objects/info/alternates"), borrowed).await?;

        let settings = self.run(&["config", "--local", "--list", "-z"]).await?;
        for entry in String::from_utf8_lossy(&settings).split('\0') {
            if let Some((name, value)) = entry.split_once('\n')
                && is_harmless(name)
            {
                copy.run(&["config", "--add", name, value]).await?;
            }
        }
        let nowhere = if cfg!(windows) { "NUL" } else { "/dev/null" };
        for (name, value) in [
            ("core.hooksPath", nowhere),
            ("commit.gpgSign", "false"),
            ("tag.gpgSign", "false"),
            ("gc.auto", "0"),
        ] {
            copy.run(&["config", name, value]).await?;
        }

        let pointers = now.pointers.iter();
        let lines: String = pointers
            .map(|p| format!("create {} {}\n", p.name, p.commit))
            .collect();
        copy.run_with_input(&["update-ref", "--stdin"], lines.as_bytes())
            .await?;
        match (&now.branch, &now.head) {
            (Some(branch), _) => {
                let name = format!("refs/heads/{branch}");
                copy.run(&["symbolic-ref", "HEAD", &name]).await?;
            }
            (None, Some(commit)) => {
                copy.run(&["update-ref", "--no-deref", "HEAD", commit])
                    .await?;
            }
            (None, None) => {}
        }
        for name in UNFINISHED.iter().chain(&["logs/refs/stash"]) {
            copy_all(&of(name).await?, &git.join(name))?;
        }

        tokio::fs::create_dir_all(git.join("info")).await?;
        tokio::fs::write(git.join("info/attributes"), AS_KEPT).await?;
        // First the files, with an index only for that, then what is staged.
        copy.run(&["read-tree", files]).await?;
        copy.run(&["checkout-index", "--all", "--force"]).await?;
        let index = of("index").await?;
        if index.is_file() {
            copy_index(&index, &git.join("index"))?;
            copy.forget_sizes().await?;
        } else {
            copy.run(&["read-tree", "--empty"]).await?;
        }
        // Says "needs update" for every changed file, which is no failure.
        let refresh = ["update-index", "-q", "--refresh"];
        copy.execute(&refresh, None, &[], Network::None).await?;
        Ok(copy)
    }

    /// The index still describes the files of the project. Where the size is
    /// another one, Git says "changed" without a look at the content. So those
    /// entries are written again, which leaves out what the file looked like.
    async fn forget_sizes(&self) -> Result<()> {
        // Without "-0", a file in conflict is listed as changed as well, and
        // writing its entry again would settle the conflict.
        let args = [
            "diff-files",
            "-0",
            "--raw",
            "--no-abbrev",
            "-z",
            "--diff-filter=M",
        ];
        let output = self.run(&args).await?;
        let mut entries = Vec::new();
        let mut parts = output.split(|&byte| byte == 0);
        // ":<mode> <mode in the folder> <blob> <blob in the folder> M", then the path
        while let (Some(facts), Some(path)) = (parts.next(), parts.next()) {
            let facts = String::from_utf8_lossy(facts);
            let mut words = facts.trim_start_matches(':').split(' ');
            let (Some(mode), Some(blob)) = (words.next(), words.nth(1)) else {
                continue;
            };
            // Another repository has no size.
            if mode != "160000" {
                entries.extend_from_slice(format!("{mode} {blob} 0\t").as_bytes());
                entries.extend_from_slice(path);
                entries.push(0);
            }
        }
        if !entries.is_empty() {
            let args = ["update-index", "-z", "--index-info"];
            self.run_with_input(&args, &entries).await?;
        }
        Ok(())
    }
}

/// What is not there does not have to be copied.
fn copy_all(from: &Path, to: &Path) -> Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_all(&entry.path(), &to.join(entry.file_name()))?;
        }
    } else if from.is_file() {
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(from, to)?;
    }
    Ok(())
}
