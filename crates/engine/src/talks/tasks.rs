//! The task list an agent keeps while it works. Different versions use
//! different tools for it.

use owo_git_domain::board::Step;
use serde_json::Value;

#[derive(Default, Clone)]
pub struct TaskList(Vec<Task>);

#[derive(Clone)]
struct Task {
    text: String,
    state: State,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Pending,
    Running,
    Done,
}

impl TaskList {
    /// Follows one call of a tool. Other tools change nothing.
    pub fn follow(&mut self, tool: &str, input: &Value) {
        match tool {
            "TodoWrite" => self.0 = tasks(&input["todos"]),
            "TaskCreate" => self.0.extend(task(input)),
            "TaskUpdate" => {
                if let (Some(index), Some(state)) =
                    (number(&input["taskId"]), input["status"].as_str())
                {
                    self.set(index, read_state(state));
                }
            }
            "update_plan" => self.update(input),
            _ => {}
        }
    }

    /// The whole list, or only what changed in it.
    fn update(&mut self, input: &Value) {
        if input["items"].is_array() {
            self.0 = tasks(&input["items"]);
        }
        for index in items(&input["done"]).iter().filter_map(number) {
            self.set(index, State::Done);
        }
        if input["advance"].as_bool() == Some(true) {
            for task in self
                .0
                .iter_mut()
                .filter(|task| task.state == State::Running)
            {
                task.state = State::Done;
            }
            let next = self.0.iter_mut().find(|task| task.state == State::Pending);
            if let Some(next) = next {
                next.state = State::Running;
            }
        }
        if let Some(index) = number(&input["start"]) {
            self.set(index, State::Running);
        }
    }

    /// Tasks are numbered from 1 in the order of their creation.
    fn set(&mut self, number: usize, state: State) {
        let index = number.checked_sub(1);
        if let Some(task) = index.and_then(|index| self.0.get_mut(index)) {
            task.state = state;
        }
    }

    /// Whether a tool changes the list.
    pub fn knows(tool: &str) -> bool {
        matches!(
            tool,
            "TodoWrite" | "TaskCreate" | "TaskUpdate" | "update_plan"
        )
    }

    /// The step that is worked on.
    pub fn running(&self) -> Option<&str> {
        let running = self.0.iter().find(|task| task.state == State::Running);
        running.map(|task| &task.text[..])
    }

    /// The list as it stands. `ended` says that the agent gave its answer.
    pub fn steps(&self, ended: bool) -> Vec<Step> {
        let count = |state: State| self.0.iter().filter(|task| task.state == state).count();
        // Agents leave the last task running when they finish.
        let finished = ended && count(State::Pending) == 0 && count(State::Running) == 1;
        let steps = self.0.iter().map(|task| Step {
            text: task.text.clone(),
            done: task.state == State::Done || finished,
        });
        steps.collect()
    }
}

fn items(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn number(value: &Value) -> Option<usize> {
    let text = value.as_str().and_then(|text| text.parse().ok());
    value.as_u64().or(text).map(|number| number as usize)
}

fn tasks(list: &Value) -> Vec<Task> {
    items(list).iter().filter_map(task).collect()
}

fn task(item: &Value) -> Option<Task> {
    let names = ["content", "subject", "step"];
    let text = names.iter().find_map(|name| item[*name].as_str())?;
    Some(Task {
        text: text.to_owned(),
        state: read_state(item["status"].as_str().unwrap_or_default()),
    })
}

fn read_state(state: &str) -> State {
    match state {
        "completed" | "deleted" => State::Done,
        "in_progress" => State::Running,
        _ => State::Pending,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn follows_the_tools_of_different_versions() {
        let mut list = TaskList::default();
        list.follow("TaskCreate", &json!({ "subject": "a" }));
        list.follow("TaskCreate", &json!({ "subject": "b" }));
        list.follow(
            "TaskUpdate",
            &json!({ "taskId": "1", "status": "completed" }),
        );
        let done = |list: &TaskList, ended| {
            list.steps(ended)
                .iter()
                .map(|step| step.done)
                .collect::<Vec<_>>()
        };
        assert_eq!(done(&list, false), [true, false]);
        list.follow("update_plan", &json!({ "done": [2] }));
        assert_eq!(done(&list, false), [true, true]);
        list.follow(
            "TodoWrite",
            &json!({ "todos": [{ "content": "c", "status": "in_progress" }] }),
        );
        assert_eq!(done(&list, false), [false]);
        assert_eq!(done(&list, true), [true]);
        list.follow("Bash", &json!({ "command": "ls" }));
        assert_eq!(list.steps(false).len(), 1);
    }
}
