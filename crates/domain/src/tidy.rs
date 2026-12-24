//! Tidying up commits before they are pushed: order, join, reword, drop.

use std::collections::HashSet;

use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TidyAction {
    Keep,
    /// Becomes part of the commit before it.
    Join,
    Drop,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TidyStep {
    pub commit: String,
    pub action: TidyAction,
    /// New message of a kept commit. `None` leaves it as it is.
    #[serde(default)]
    pub message: Option<String>,
}

/// One instruction for `git rebase`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Todo {
    Pick(String),
    Fixup(String),
    /// Gives the commit that was just made this message.
    Message(String),
    /// An empty list would mean "stop" to Git.
    Nothing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TidyError {
    /// Not the same commits as before, so the list is outdated.
    OtherCommits,
    /// The first commit that stays has nothing before it to join.
    NothingToJoin,
    EmptyMessage,
}

/// Turns the wishes into instructions. `steps` are oldest first; `known` are
/// the commits that may be rewritten.
pub fn plan(steps: &[TidyStep], known: &[String]) -> Result<Vec<Todo>, TidyError> {
    let wanted: HashSet<&str> = steps.iter().map(|step| step.commit.as_str()).collect();
    let same = steps.len() == known.len()
        && wanted.len() == known.len()
        && known.iter().all(|id| wanted.contains(id.as_str()));
    if !same {
        return Err(TidyError::OtherCommits);
    }
    let mut todos = Vec::new();
    // The message comes after everything that was joined.
    let mut message: Option<String> = None;
    let mut started = false;
    for step in steps {
        match step.action {
            TidyAction::Drop => {}
            TidyAction::Join if !started => return Err(TidyError::NothingToJoin),
            TidyAction::Join => todos.push(Todo::Fixup(step.commit.clone())),
            TidyAction::Keep => {
                todos.extend(message.take().map(Todo::Message));
                todos.push(Todo::Pick(step.commit.clone()));
                started = true;
                if let Some(text) = &step.message {
                    let text = text.trim();
                    if text.is_empty() {
                        return Err(TidyError::EmptyMessage);
                    }
                    message = Some(text.to_owned());
                }
            }
        }
    }
    todos.extend(message.map(Todo::Message));
    if todos.is_empty() {
        todos.push(Todo::Nothing);
    }
    Ok(todos)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(commit: &str, action: TidyAction, message: Option<&str>) -> TidyStep {
        TidyStep {
            commit: commit.to_owned(),
            action,
            message: message.map(str::to_owned),
        }
    }

    fn ids(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn renames_after_joining() {
        use TidyAction::{Drop, Join, Keep};
        let steps = [
            step("b", Keep, Some(" feat: b ")),
            step("a", Join, None),
            step("c", Drop, None),
            step("d", Keep, None),
        ];
        let todos = plan(&steps, &ids(&["a", "b", "c", "d"]));
        assert_eq!(
            todos,
            Ok(vec![
                Todo::Pick("b".into()),
                Todo::Fixup("a".into()),
                Todo::Message("feat: b".into()),
                Todo::Pick("d".into()),
            ])
        );
    }

    #[test]
    fn refuses_what_cannot_work() {
        use TidyAction::{Drop, Join, Keep};
        let known = ids(&["a", "b"]);
        let try_plan = |steps: &[TidyStep]| plan(steps, &known).unwrap_err();
        let first_joins = [step("a", Drop, None), step("b", Join, None)];
        assert_eq!(try_plan(&first_joins), TidyError::NothingToJoin);
        assert_eq!(try_plan(&[step("a", Keep, None)]), TidyError::OtherCommits);
        let twice = [step("a", Keep, None), step("a", Keep, None)];
        assert_eq!(try_plan(&twice), TidyError::OtherCommits);
        let unnamed = [step("a", Keep, Some(" ")), step("b", Keep, None)];
        assert_eq!(try_plan(&unnamed), TidyError::EmptyMessage);
        let none = [step("a", Drop, None), step("b", Drop, None)];
        assert_eq!(plan(&none, &known), Ok(vec![Todo::Nothing]));
    }
}
