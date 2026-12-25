//! Pure rules of OwO! Git Agent.
//!
//! Nothing here reads a file, starts a process or opens a connection, so every
//! rule can be tested with plain strings. For Go readers: think of this crate
//! as an `internal/domain` package that imports only the standard library.

pub mod address;
pub mod advice;
pub mod blame;
pub mod board;
pub mod branch_rules;
pub mod chat;
pub mod codes;
pub mod conflict;
pub mod contributors;
pub mod credit;
pub mod diff;
pub mod edit;
pub mod failure;
pub mod follow;
pub mod git_command;
pub mod git_folder;
pub mod hidden;
pub mod history;
pub mod ignore;
pub mod labels;
pub mod leaks;
pub mod logo;
pub mod media;
pub mod model;
pub mod pace;
pub mod packages;
pub mod picture;
pub mod plan;
pub mod prices;
pub mod prompt;
pub mod proposal;
pub mod pushed;
pub mod queue;
pub mod quota;
pub mod redact;
pub mod reflog;
pub mod rehearsal;
pub mod release;
pub mod remote;
pub mod remote_tag;
pub mod requests;
pub mod rewriting;
pub mod secrets;
pub mod signature;
pub mod signing_key;
pub mod skill;
pub mod skill_pack;
pub mod status;
pub mod storage;
pub mod submodule;
pub mod takeover;
pub mod task;
pub mod tidy;
pub mod time;
pub mod trial;
pub mod usage;
pub mod visits;
pub mod wiki;
pub mod words;
pub mod work;
pub mod workflow;
pub mod worktree;
