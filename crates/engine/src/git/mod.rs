//! Works on one repository by running the installed `git`.
//!
//! Using the real program keeps hooks, credentials, signing and the user's own
//! configuration working exactly as on the command line (ADR-0002).

mod arrival;
mod backup;
mod backup_files;
mod branch;
mod change;
mod config;
mod conflict;
mod content;
mod delivery;
mod fetch;
mod files;
mod finish;
mod hide;
mod hook;
mod ignore;
mod init;
mod inner;
mod inspect;
mod integrate;
mod keep;
mod leaks;
mod live;
mod log;
mod merge_files;
mod model_path;
mod outgoing;
mod past;
mod place;
mod rehearse;
mod remote;
mod rewrite;
mod rules;
mod run;
mod screen;
mod search;
mod signature;
mod small;
mod snapshot;
mod spare;
mod submodule;
mod submodule_commits;
mod submodule_conflict;
mod submodule_edit;
mod submodule_loss;
mod sync;
mod tag;
mod undo_discard;
mod worktree;
mod write;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

pub use backup::Backup;
pub use backup_files::BackupView;
pub use branch::check_revision;
pub use config::ConfigScope;
pub use conflict::{ConflictFile, ConflictOverview, Resolution, Side, SideRole, WholeFile};
pub use content::Place;
pub use finish::{Decision, Pending};
pub use hook::{CHECKED, Hook, HookState};
pub use ignore::{IgnoreRules, Ignored, RuleFile, RulePlace};
pub(crate) use init::Around;
pub(crate) use inner::own_storage;
pub use inspect::{CommitDetail, CommitRef, Operation, OperationKind};
pub use integrate::{Integration, IntegrationPreview, OperationStep, RebaseStop};
pub use leaks::Reachable;
pub use log::{LogPage, LogQuery};
pub(crate) use model_path::Target;
pub use past::Comparison;
pub use place::WorkPlace;
pub(crate) use rehearse::stamp;
pub use rehearse::{About, ONLY_IN_A_FOLDER, Reach, Wish, is_apart};
pub use rewrite::{ResetMode, Unpublished};
pub use rules::{Affected, NewRule, RuleChoice, RuleTrial};
pub use run::git_version;
pub(crate) use run::short_name;
pub use search::compare_texts;
pub use small::SmallFiles;
pub use snapshot::Beginning;
pub use submodule::{Home, check_version};
pub use submodule_commits::Moved;
pub use submodule_conflict::SubmoduleSides;
pub use sync::PushMode;
pub use tag::NewTag;
pub use undo_discard::UndoDiscard;
pub use worktree::Start;
pub(crate) use worktree::{branch_in, further_folders, shared_by, shared_storage, straight};

use owo_git_domain::transfer::Step;

use crate::transfer::Transfer;

/// A handle on one repository. It holds no state besides places, so it can be
/// created for every request.
#[derive(Debug, Clone)]
pub struct Git {
    path: PathBuf,
    /// Only in a hook: what Git is about to commit can be in another place.
    index: Option<PathBuf>,
    /// A copy for a trial: nothing may leave the computer or come from outside.
    cut_off: bool,
    /// `path` is only the history. The folder that belongs to it can be gone.
    history: bool,
    /// The folder of the project, if this is a copy of it. Only there are the
    /// files that Git ignores.
    stands_for: Option<PathBuf>,
    /// How long a remote may say nothing, if not as long as usual.
    patience: Option<Duration>,
    /// Who is told how far it is, and who can stop it.
    transfer: Option<Arc<Transfer>>,
}

impl Git {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Git {
            path: path.into(),
            index: None,
            cut_off: false,
            history: false,
            stands_for: None,
            patience: None,
            transfer: None,
        }
    }

    /// The history of a submodule, for what needs no files. By itself, Git
    /// refuses to read one as long as its folder is missing.
    pub fn of_history(storage: impl Into<PathBuf>) -> Self {
        Git {
            history: true,
            ..Git::new(storage)
        }
    }

    /// A repository in which something is only tried out.
    fn cut_off(path: impl Into<PathBuf>) -> Self {
        Git {
            cut_off: true,
            ..Git::new(path)
        }
    }

    /// The same repository, seen from a folder in it.
    fn below(&self, folder: &Path) -> Self {
        Git {
            path: self.path.join(folder),
            ..self.clone()
        }
    }

    pub fn with_index(mut self, index: Option<PathBuf>) -> Self {
        self.index = index;
        self
    }

    pub(crate) fn reporting_to(mut self, transfer: &Arc<Transfer>) -> Self {
        self.transfer = Some(Arc::clone(transfer));
        self
    }

    /// Says what comes next, if somebody wants to know.
    pub(crate) fn tell(&self, step: Step) {
        if let Some(transfer) = &self.transfer {
            transfer.at(step);
        }
    }

    /// For tests: nobody wants to wait ten minutes there.
    pub fn patient_for(mut self, time: Duration) -> Self {
        self.patience = Some(time);
        self
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}
