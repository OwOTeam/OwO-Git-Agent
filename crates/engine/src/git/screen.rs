//! Looks for secrets in what is about to be committed or pushed. Only reads.
//! What a secret looks like is decided in `owo_git_domain::secrets`.

use std::io::{self, Write};

use owo_git_domain::git_command::{Parts, parts};
use owo_git_domain::secrets::{PatchReader, Report};
use owo_git_domain::trial;

use super::{Git, Wish};
use crate::error::Result;

/// The same output whatever the user has set for their own terminal. Two lines
/// around a change are enough to see the name that belongs to a new value.
pub(super) const PATCH: &[&str] = &[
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
            before = self.before_commit(true).await?;
            args.push(&before);
        }
        self.screen(&args).await
    }

    /// What the next commit is compared with.
    async fn before_commit(&self, amend: bool) -> Result<String> {
        match self.resolve(if amend { "HEAD^" } else { "HEAD" }).await {
            Ok(commit) => Ok(commit),
            Err(_) => self.empty_tree().await,
        }
    }

    /// What a commit of everything in a folder adds. Nothing is staged for it.
    pub async fn screen_folder(&self, folder: &str) -> Result<Report> {
        let place = if folder.is_empty() { "." } else { folder };
        let mut args = vec!["diff"];
        args.extend(PATCH);
        let before = self.before_commit(false).await?;
        args.extend([before.as_str(), "--", place]);
        let mut sink = Sink::default();
        self.stream(&args, None, &mut sink).await?;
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

    /// The commits that a push sends for the first time. `None` instead of tags
    /// stands for the branch in use, and instead of a remote for the main one.
    pub async fn screen_unpushed(
        &self,
        tags: Option<&[String]>,
        remote: Option<&str>,
    ) -> Result<Report> {
        let names = match tags {
            Some(tags) => tags.iter().map(|tag| format!("refs/tags/{tag}")).collect(),
            None => match self.resolve("HEAD").await {
                Ok(head) => vec![head],
                Err(_) => return Ok(Report::default()),
            },
        };
        let remote = self.chosen_remote(remote).await.ok();
        self.screen_new(names, remote.as_deref()).await
    }

    async fn screen_new(&self, names: Vec<String>, remote: Option<&str>) -> Result<Report> {
        let mut args = vec!["log", "--no-show-signature", "--format=%x00%H"];
        args.extend(PATCH);
        // A merge can have lines that neither side had.
        args.push("--diff-merges=remerge");
        // Thousands of tags would be too long for the command line of Windows.
        args.push("--stdin");
        // Without a remote, the whole history is new to the other side.
        let known = remote.map(|remote| format!("--remotes={remote}"));
        if let Some(known) = &known {
            args.extend(["--not", known]);
        }
        args.push("--");
        self.screen_with(&args, Some(names.join("\n").as_bytes()))
            .await
    }

    /// What a command of an agent or a model would commit or push. Rather more
    /// than too little: it is only shown to the user, who decides.
    pub async fn screen_wish(&self, wish: &Wish) -> Result<Report> {
        match parts(&wish.args) {
            Some(Parts {
                name: "commit",
                rest,
                ..
            }) => Git::new(&wish.folder).screen_commit(rest).await,
            Some(Parts {
                name: "push", rest, ..
            }) => self.screen_push(rest).await,
            _ => Ok(Report::default()),
        }
    }

    /// The same for several commands, one after the other. What an earlier one
    /// adds is not staged yet, so a commit after it is taken for all changes.
    pub async fn screen_wishes(&self, wishes: &[Wish]) -> Result<Report> {
        let mut all = Report::default();
        for (at, wish) in wishes.iter().enumerate() {
            let commits = parts(&wish.args).is_some_and(|parts| parts.name == "commit");
            all.join(match commits && at > 0 {
                true => self.screen_folder("").await?,
                false => self.screen_wish(wish).await?,
            });
        }
        Ok(all)
    }

    async fn screen_commit(&self, rest: &[String]) -> Result<Report> {
        let has = |option: &str| rest.iter().any(|word| word == option);
        let read = trial::read("commit", rest);
        let amend = has("--amend");
        let (all, places) = match &read {
            Some(read) => (read.letters.contains('a') || has("--all"), &read.words[..]),
            None => (true, &[][..]),
        };
        if !all && places.is_empty() {
            return self.screen_staged(amend).await;
        }
        let before = self.before_commit(amend).await?;
        let mut args = vec!["diff"];
        args.extend(PATCH);
        args.push(&before);
        // A pattern would be taken for the name of a file.
        let plain = |place: &&str| !place.contains(['*', '?', '[', ':']);
        if !all && places.iter().all(plain) {
            args.push("--");
            args.extend(places);
        }
        self.screen(&args).await
    }

    async fn screen_push(&self, rest: &[String]) -> Result<Report> {
        let has = |options: &[&str]| rest.iter().any(|word| options.contains(&word.as_str()));
        let words = match trial::read("push", rest) {
            Some(read) => read.words,
            None => rest
                .iter()
                .map(String::as_str)
                .filter(|word| !word.starts_with('-'))
                .collect(),
        };
        let mut names = Vec::new();
        for word in words.iter().skip(1) {
            let from = word.trim_start_matches('+').split(':').next();
            // What cannot be found is not pushed, or is deleted there.
            if let Some(from) = from.filter(|from| !from.is_empty())
                && let Ok(commit) = self.resolve(from).await
            {
                names.push(commit);
            }
        }
        if has(&["--all", "--branches", "--mirror"]) {
            names.push("--branches".to_owned());
        }
        if has(&["--tags", "--follow-tags", "--mirror"]) {
            names.push("--tags".to_owned());
        }
        if names.is_empty() {
            names.extend(self.resolve("HEAD").await.ok());
        }
        if names.is_empty() {
            return Ok(Report::default());
        }
        let remote = match words.first() {
            Some(place) if self.has_remote(place).await? => Some((*place).to_owned()),
            Some(_) => None,
            None => self.default_remote().await.ok(),
        };
        self.screen_new(names, remote.as_deref()).await
    }

    async fn screen(&self, args: &[&str]) -> Result<Report> {
        self.screen_with(args, None).await
    }

    async fn screen_with(&self, args: &[&str], input: Option<&[u8]>) -> Result<Report> {
        let mut sink = Sink::default();
        self.stream(args, input, &mut sink).await?;
        Ok(sink.0.finish())
    }
}
