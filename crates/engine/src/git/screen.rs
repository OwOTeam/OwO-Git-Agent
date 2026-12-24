//! Looks for secrets in what is about to be committed or pushed. Only reads.
//! What a secret looks like is decided in `owo_git_domain::secrets`.

use std::io::{self, Write};

use owo_git_domain::secrets::{PatchReader, Report};

use super::Git;
use crate::error::Result;

/// The same output whatever the user has set for their own terminal. Two lines
/// around a change are enough to see the name that belongs to a new value.
const PATCH: &[&str] = &[
    "--patch",
    "--unified=2",
    "--no-ext-diff",
    "--no-textconv",
    "--no-color",
    "--no-relative",
    "--find-renames",
    "--submodule=short",
    "--src-prefix=a/",
    "--dst-prefix=b/",
];

/// Takes the output of Git without keeping it.
#[derive(Default)]
struct Sink(PatchReader);

impl Write for Sink {
    fn write(&mut self, piece: &[u8]) -> io::Result<usize> {
        self.0.read(piece);
        Ok(piece.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Git {
    /// What the next commit adds. When the last commit is replaced, all of it
    /// is new again.
    pub async fn screen_staged(&self, amend: bool) -> Result<Report> {
        let before;
        let mut args = vec!["diff", "--cached"];
        args.extend(PATCH);
        if amend {
            before = match self.resolve("HEAD^").await {
                Ok(parent) => parent,
                Err(_) => self.empty_tree().await?,
            };
            args.push(&before);
        }
        self.screen(&args).await
    }

    /// What a commit of everything in a folder adds. Nothing is staged for it.
    pub async fn screen_folder(&self, folder: &str) -> Result<Report> {
        let place = if folder.is_empty() { "." } else { folder };
        let mut args = vec!["diff"];
        args.extend(PATCH);
        let before = match self.resolve("HEAD").await {
            Ok(head) => head,
            Err(_) => self.empty_tree().await?,
        };
        args.extend([before.as_str(), "--", place]);
        let mut sink = Sink::default();
        self.stream(&args, &mut sink).await?;
        // Files that are new to Git are not in that output.
        let args = [
            "ls-files",
            "-z",
            "--others",
            "--exclude-standard",
            "--",
            place,
        ];
        let names = self.run(&args).await?;
        for name in String::from_utf8_lossy(&names).split('\0') {
            if name.is_empty() {
                continue;
            }
            let file = self.inside(name)?;
            // A link is stored as the place it leads to, not as its content.
            let plain = tokio::fs::symlink_metadata(&file).await;
            if plain.is_ok_and(|about| about.is_file()) {
                sink.0.new_file(name, &tokio::fs::read(&file).await?);
            }
        }
        Ok(sink.0.finish())
    }

    /// The commits that a push sends for the first time. `None` stands for the
    /// branch in use.
    pub async fn screen_unpushed(&self, tags: Option<&[String]>) -> Result<Report> {
        let mut names: Vec<String> = match tags {
            Some(tags) => tags.iter().map(|tag| format!("refs/tags/{tag}")).collect(),
            None => vec!["HEAD".to_owned()],
        };
        if tags.is_none() && self.resolve("HEAD").await.is_err() {
            return Ok(Report::default());
        }
        // Without a remote, the whole history is new to the other side.
        if let Ok(remote) = self.default_remote().await {
            names.extend(["--not".to_owned(), format!("--remotes={remote}")]);
        }
        let mut args = vec!["log", "--no-show-signature", "--format=%x00%H"];
        args.extend(PATCH);
        args.extend(names.iter().map(String::as_str));
        args.push("--");
        self.screen(&args).await
    }

    async fn screen(&self, args: &[&str]) -> Result<Report> {
        let mut sink = Sink::default();
        self.stream(args, &mut sink).await?;
        Ok(sink.0.finish())
    }
}
