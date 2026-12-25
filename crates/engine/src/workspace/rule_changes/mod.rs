//! Making, changing, switching off and deleting rulesets (ADR-0047). It counts
//! for everybody who works on the repository, so the user sees both states
//! first. What is shown and what is sent comes from the same function.

mod send;
mod views;

use owo_git_domain::branch_rules::{Wish, fits, warnings};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::Workspace;
use super::branch_rules::{Applied, applied};
use crate::error::{EngineError, Result};
use crate::github::{GitHub, Place, Said, change, holds, new_ruleset, read_ruleset, whole, with};

pub use views::{RulesDone, RulesForm, RulesPlan, RulesPreview, Standing};

const LONGEST_NAME: usize = 100;

/// What goes to GitHub.
enum Send {
    Create(Value),
    Change(u64, Value),
    Delete(u64),
}

struct Prepared {
    /// As GitHub gave it. `Null` if there is none yet.
    old: Value,
    /// What it will look like. `Null` if it is deleted.
    new: Value,
    send: Send,
    seen: String,
    applied: Applied,
}

impl Workspace {
    pub async fn rules_form(&self, id: &str, branch: &str, set: Option<u64>) -> Result<RulesForm> {
        let (github, place) = self.on_github(id).await?;
        let (names, checks) = tokio::join!(
            github.ruleset_names(&place),
            github.check_names(&place, branch)
        );
        let names = names?.into_iter().filter(|(id, _)| Some(*id) != set);
        let names = names.map(|(_, name)| name).collect();
        let checks = checks.ok().map(|names| names.into_iter().collect());
        let Some(set) = set else {
            return Ok(RulesForm {
                set: None,
                name: String::new(),
                wish: Wish::recommended(),
                admins: false,
                others: Vec::new(),
                more_exceptions: 0,
                branches: vec![format!("refs/heads/{branch}")],
                names,
                checks,
            });
        };
        let text = github.ruleset(&place, set).await?;
        may_be_changed(&github, &place, &text).await?;
        let said = read_ruleset(&text);
        Ok(RulesForm {
            set: Some(set),
            name: said.name,
            wish: said.wish,
            admins: said.admins,
            others: said.others,
            more_exceptions: said.more_exceptions,
            branches: said.branches,
            names,
            checks,
        })
    }

    pub async fn preview_rules(
        &self,
        id: &str,
        branch: &str,
        plan: &RulesPlan,
    ) -> Result<RulesPreview> {
        let (github, place) = self.on_github(id).await?;
        let (prepared, around) = tokio::join!(
            self.prepare(id, &github, &place, branch, plan),
            self.surroundings(id, &github, &place, branch)
        );
        let prepared = prepared?;
        let (around, usual) = around;
        let (old, new) = (read_ruleset(&prepared.old), read_ruleset(&prepared.new));
        let known = if prepared.old.is_null() { &new } else { &old };
        let own = prepared.old["id"].as_u64();
        let was_at_work = prepared.applied.sets.iter().any(|set| set.id == own);
        let others = prepared.applied.sets.iter().filter(|set| set.id != own);
        let others = others.chain(&prepared.applied.older.set);
        let rest = Wish::of(others.flat_map(|set| &set.rules).map(|rule| &rule.demand));
        let covers = |said: &Said| said.on && is_for(said, branch, usual.as_deref());
        let before = match own.is_some() && was_at_work {
            true => rest.and(&old.wish),
            false => rest.clone(),
        };
        let after = match covers(&new) {
            true => rest.and(&new.wish),
            false => rest,
        };
        let found = warnings(&before, &after, &around);
        Ok(RulesPreview {
            nothing: prepared.old == prepared.new,
            seen: prepared.seen,
            name: if new.name.is_empty() { &old } else { &new }.name.clone(),
            branches: known.branches.clone(),
            except: known.except.clone(),
            others: known.others.clone(),
            more_exceptions: known.more_exceptions,
            before: Standing {
                wish: before,
                admins: old.admins,
                on: old.on,
            },
            after: Standing {
                wish: after,
                admins: new.admins,
                on: new.on,
            },
            warnings: found,
        })
    }

    pub async fn change_rules(
        &self,
        id: &str,
        branch: &str,
        plan: &RulesPlan,
        seen: &str,
    ) -> Result<RulesDone> {
        let _one_after_the_other = self.lock_remote(id).await;
        let (github, place) = self.on_github(id).await?;
        let prepared = self.prepare(id, &github, &place, branch, plan).await?;
        if prepared.seen != seen {
            return Err(EngineError::code("branch_rules_changed"));
        }
        let kept = match &prepared.send {
            Send::Create(_) => None,
            // Before anything happens. Without it, nobody could go back.
            Send::Change(..) => Some(self.keep_rules(id, &prepared.old, false)?),
            Send::Delete(_) => Some(self.keep_rules(id, &prepared.old, true)?),
        };
        let done = self.send_rules(&github, &place, &prepared).await;
        // After a lost connection, nobody knows whether it has arrived.
        let refused = |error: &EngineError| error.code != "github_unreachable";
        if done.as_ref().is_err_and(refused)
            && let Some(key) = &kept
        {
            self.forget_rules(id, key);
        }
        let (set, text) = done?;
        if let RulesPlan::Restore { kept } = plan {
            self.forget_rules(id, kept);
        }
        let sent = match &prepared.send {
            Send::Create(body) | Send::Change(_, body) => body,
            Send::Delete(_) => {
                return Ok(RulesDone {
                    set: None,
                    works: true,
                    as_shown: true,
                    kept,
                });
            }
        };
        let said = read_ruleset(&text);
        Ok(RulesDone {
            set: Some(set),
            works: !said.on || self.is_at_work(&github, &place, branch, set, &said).await,
            as_shown: holds(&text, sent),
            kept,
        })
    }

    async fn prepare(
        &self,
        id: &str,
        github: &GitHub,
        place: &Place,
        branch: &str,
        plan: &RulesPlan,
    ) -> Result<Prepared> {
        if branch.is_empty() {
            return Err(EngineError::new("bad_request", "branch"));
        }
        let applied = applied(github, place, branch).await?;
        if !applied.manages {
            return Err(EngineError::code("branch_rules_no_right"));
        }
        let (old, new, send) = match plan {
            RulesPlan::Create { name, wish, admins } => {
                let (name, wish) = check(name, wish)?;
                if wish.is_empty() {
                    return Err(EngineError::new("bad_request", "wish"));
                }
                let body = new_ruleset(&name, branch, &wish, *admins);
                (Value::Null, body.clone(), Send::Create(body))
            }
            RulesPlan::Change {
                set,
                name,
                wish,
                admins,
            } => {
                let old = github.ruleset(place, *set).await?;
                may_be_changed(github, place, &old).await?;
                let (name, wish) = check(name, wish)?;
                let body = change(&old, &name, &wish, *admins);
                let new = with(&old, &body);
                let left = read_ruleset(&new);
                // That would end the protection without saying so.
                if left.wish.is_empty() && left.others.is_empty() {
                    return Err(EngineError::new("bad_request", "wish"));
                }
                (old, new, Send::Change(*set, body))
            }
            RulesPlan::Switch { set, on } => {
                let old = github.ruleset(place, *set).await?;
                belongs_here(&old)?;
                let to = if *on { "active" } else { "disabled" };
                let body = match old["enforcement"] == to {
                    true => json!({}),
                    false => json!({ "enforcement": to }),
                };
                (old.clone(), with(&old, &body), Send::Change(*set, body))
            }
            RulesPlan::Delete { set } => {
                let old = github.ruleset(place, *set).await?;
                // What is not known cannot be made again.
                may_be_changed(github, place, &old).await?;
                (old, Value::Null, Send::Delete(*set))
            }
            RulesPlan::Restore { kept } => {
                let kept = self.kept(id, kept)?;
                let body = whole(&kept.text);
                match github.ruleset(place, kept.set).await {
                    Ok(old) => {
                        may_be_changed(github, place, &old).await?;
                        (old.clone(), with(&old, &body), Send::Change(kept.set, body))
                    }
                    Err(error) if error.code == "branch_rules_changed" => {
                        (Value::Null, body.clone(), Send::Create(body))
                    }
                    Err(error) => return Err(error),
                }
            }
        };
        let around = json!([applied.sets, applied.older]);
        let seen = Sha256::digest(format!("{old}\n{around}"));
        Ok(Prepared {
            seen: seen.iter().map(|byte| format!("{byte:02x}")).collect(),
            old,
            new,
            send,
            applied,
        })
    }
}

fn check(name: &str, wish: &Wish) -> Result<(String, Wish)> {
    let name = name.trim();
    let wish = wish.clone().tidy();
    if name.is_empty() || name.chars().count() > LONGEST_NAME {
        return Err(EngineError::new("bad_request", "name"));
    }
    if !wish.is_possible() {
        return Err(EngineError::new("bad_request", "wish"));
    }
    Ok((name.to_owned(), wish))
}

fn belongs_here(set: &Value) -> Result<()> {
    if set["source_type"] != "Repository" {
        let owner = set["source"].as_str().unwrap_or_default();
        return Err(EngineError::new("branch_rules_elsewhere", owner));
    }
    if set["target"] != "branch" {
        return Err(EngineError::new("bad_request", "set"));
    }
    Ok(())
}

/// Saving could delete what is not shown.
async fn may_be_changed(github: &GitHub, place: &Place, set: &Value) -> Result<()> {
    belongs_here(set)?;
    if !set["bypass_actors"].is_array() {
        return Err(EngineError::new("branch_rules_incomplete", "bypass_actors"));
    }
    match github.is_whole(place, set).await? {
        true => Ok(()),
        false => Err(EngineError::new("branch_rules_incomplete", "rules")),
    }
}

fn is_for(said: &Said, branch: &str, usual: Option<&str>) -> bool {
    let name = format!("refs/heads/{branch}");
    let meant = |pattern: &String| match pattern.as_str() {
        "~ALL" => true,
        "~DEFAULT_BRANCH" => usual == Some(branch),
        pattern => fits(pattern, &name),
    };
    said.branches.iter().any(meant) && !said.except.iter().any(meant)
}
