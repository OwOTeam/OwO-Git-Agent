use super::{TaskBill, TaskPayer, TaskResult, TaskRoute};
use crate::git::Beginning;
use crate::store::{MoreOfTask, read_json, second_of_task, write_json, write_second};
use crate::workspace::relay::Binding;
use crate::{EngineError, Result};
use owo_git_domain::agent_model::AgentModel;
use owo_git_domain::board::Agent;
use owo_git_domain::task::command::{CommandDisplay, CommandOutput};
use owo_git_domain::task::{Check, Permission, State, Step, route};
use owo_git_domain::usage::Tokens;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    // Only the projection returned by Live::task sets this field.
    #[serde(skip_deserializing, skip_serializing_if = "std::ops::Not::not")]
    pub starting: bool,
    #[serde(skip)]
    pub(in crate::workspace) binding: Option<Binding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<TaskRoute>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payer: Option<TaskPayer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bill: Option<TaskBill>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<TaskResult>,
    pub id: String,
    pub title: String,
    pub agent: Agent,
    pub permission: Permission,
    pub push: bool,
    /// What it is started with. Without a value, the agent decides.
    pub model: Option<String>,
    /// This and the next one are kept in a second file, see ADR-0059.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// What it really works with, as far as the agent says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub works: Option<AgentModel>,
    pub state: State,
    pub created_at: String,
    pub updated_at: String,
    /// A folder and a branch of its own. `None` works in the project itself.
    pub tree: Option<Tree>,
    pub beginning: Beginning,
    /// How the agent calls its conversation, to go on with it.
    pub conversation: Option<String>,
    pub steps: Vec<Step>,
    // Serialized for the API, read from the companion file.
    #[serde(skip_deserializing, skip_serializing_if = "BTreeMap::is_empty")]
    pub command_displays: BTreeMap<usize, CommandDisplay>,
    #[serde(skip_deserializing, skip_serializing_if = "BTreeMap::is_empty")]
    pub command_outputs: BTreeMap<usize, CommandOutput>,
    pub tokens: Tokens,
    /// What the agent itself counts for the conversation, see `Used::total`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counted: Option<Tokens>,
    /// Runs when the agent says that it is done.
    #[serde(default)]
    pub check: Option<Check>,
    /// How often the check has sent the agent back since the user said something.
    #[serde(default)]
    pub tries: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tree {
    pub folder: PathBuf,
    pub branch: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Routed {
    task: Task,
    binding: Binding,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct CommandNotes {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    command_displays: BTreeMap<usize, CommandDisplay>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    command_outputs: BTreeMap<usize, CommandOutput>,
}

/// 1.0.0 reads both the record and MoreOfTask strictly. Keep this optional
/// companion in the same secondary directory under its own name.
pub(super) fn commands_of(file: &Path) -> PathBuf {
    second_of_task(file).with_extension("commands.json")
}

impl Task {
    pub(super) fn load(file: &Path, routed: bool) -> Result<Option<Self>> {
        let bad = || EngineError::code("bad_file");
        if routed {
            let Some(Routed { mut task, binding }) = read_json(file)? else {
                return Ok(None);
            };
            let route = task.route.as_ref().ok_or_else(bad)?;
            if task.agent != route::executor(&route.provider)
                || task.model.as_ref() != Some(&route.model)
                || task.payer != Some(binding.payer)
                || task.bill.is_none()
                || route::validate(route).is_err()
            {
                return Err(bad());
            }
            task.binding = Some(binding);
            task.read_commands(file);
            return Ok(Some(task));
        }
        let Some(mut task) = read_json::<Task>(file)? else {
            return Ok(None);
        };
        if task.route.is_some() || task.payer.is_some() || task.bill.is_some() {
            return Err(bad());
        }
        if let Some(more) = read_json::<MoreOfTask>(&second_of_task(file))? {
            task.effort = more.effort;
            task.works = more.works;
        }
        task.read_commands(file);
        Ok(Some(task))
    }

    pub(super) fn write(&mut self, file: &Path) -> Result<()> {
        let notes = CommandNotes {
            command_displays: std::mem::take(&mut self.command_displays),
            command_outputs: std::mem::take(&mut self.command_outputs),
        };
        // The steps exist on disk before their annotations can be written.
        let saved = self.write_record(file).and_then(|()| {
            write_second(&commands_of(file), &notes).map_err(|error| EngineError::code(error.code))
        });
        self.command_displays = notes.command_displays;
        self.command_outputs = notes.command_outputs;
        saved
    }

    /// They only say more about a task, so it opens without them as well.
    fn read_commands(&mut self, file: &Path) {
        if let Ok(Some(notes)) = read_json::<CommandNotes>(&commands_of(file)) {
            self.command_displays = notes.command_displays;
            self.command_outputs = notes.command_outputs;
        }
    }

    fn write_record(&mut self, file: &Path) -> Result<()> {
        if let Some(binding) = &self.binding {
            #[derive(Serialize)]
            struct Saved<'a> {
                task: &'a Task,
                binding: &'a Binding,
            }
            return write_json(
                file,
                &Saved {
                    task: self,
                    binding,
                },
            );
        }
        let task = self;
        let more = MoreOfTask {
            effort: task.effort.take(),
            works: task.works.take(),
        };
        // Taken out only for the moment of writing: the first file is without.
        let saved =
            write_second(&second_of_task(file), &more).and_then(|()| write_json(file, task));
        task.effort = more.effort;
        task.works = more.works;
        saved?;
        Ok(())
    }
}
