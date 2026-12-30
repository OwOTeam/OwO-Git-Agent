use owo_git_domain::task::command::{CommandDisplay, CommandOutput, runs, shown};
use owo_git_domain::task::{Permission, settle};

use super::*;
use crate::agents::{End, Event};

// Keeps recent failures within 128,000 characters per task.
const OUTPUTS: usize = 32;

impl Live {
    pub(super) fn request(
        &self,
        id: &str,
        name: &str,
        about: &str,
        display: Option<CommandDisplay>,
    ) -> Result<()> {
        self.change(|task| {
            let about = self.about(task, name, about, display);
            task.steps.push(Step::Request {
                id: id.to_owned(),
                name: name.to_owned(),
                about,
                allowed: None,
                unanswered: false,
            });
            task.state = State::Asking;
        })
    }

    /// Writes down what the agent reported.
    pub fn follow(&self, event: Event) -> Result<()> {
        if let Event::Asks {
            id,
            name,
            about,
            display,
        } = event
        {
            return self.request(&id, &name, &about, display);
        }
        let urgent = matches!(
            &event,
            Event::Ended(_)
                | Event::Known(_)
                | Event::ToolEnded {
                    output: Some(_),
                    ..
                }
        );
        let mut task = lock(&self.task);
        match event {
            Event::Known(conversation) => task.conversation = Some(conversation),
            Event::Text(text) => task.steps.push(Step::Agent { text }),
            Event::Tool {
                id,
                name,
                about,
                display,
            } => {
                let about = self.about(&mut task, &name, &about, display);
                task.steps.push(Step::Tool {
                    about,
                    id,
                    name,
                    outcome: Outcome::Running,
                });
            }
            Event::ToolEnded {
                id,
                outcome,
                output,
            } => {
                if let Some(at) = finish(&mut task.steps, &id, outcome)
                    && let Some(output) = output
                {
                    keep_output(&mut task, at, output);
                }
            }
            Event::Used(used) => {
                task.tokens += used.tokens;
                task.counted = used.total.or(task.counted);
            }
            Event::Works(model) => task.works = Some(model),
            Event::Ended(end) => {
                settle(&mut task.steps);
                if end == End::Done {
                    task.result = None;
                }
                match end {
                    // It is only ready after the check.
                    End::Done if task.check.is_some() && task.permission != Permission::Plan => {
                        task.state = State::Working
                    }
                    End::Done => task.state = State::Ready,
                    End::Stopped => task.state = State::Stopped,
                    End::Failed { code, detail } => task.problem(code, detail),
                };
            }
            // Handled elsewhere.
            Event::Asks { .. } | Event::Limits { .. } => {}
        }
        task.updated_at = now_exactly();
        if urgent || lock(&self.saved).elapsed() > PAUSE {
            self.save(&mut task)?;
        }
        Ok(())
    }

    fn about(
        &self,
        task: &mut Task,
        name: &str,
        about: &str,
        display: Option<CommandDisplay>,
    ) -> String {
        if !runs(name) {
            return self.short(about);
        }
        let (about, display) = shown(about, display);
        if let Some(display) = display {
            task.command_displays.insert(task.steps.len(), display);
        }
        about
    }
}

fn keep_output(task: &mut Task, at: usize, output: CommandOutput) {
    task.command_outputs.insert(at, output);
    if task.command_outputs.len() > OUTPUTS {
        let _ = task.command_outputs.pop_first();
    }
}
