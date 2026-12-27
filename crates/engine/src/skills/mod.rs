//! Skills of AI agents: which there are, whether they are on, and new ones
//! from the public registry skills.sh.
//!
//! A skill is a folder with a `SKILL.md`. It is only read and copied here,
//! never run.

mod agents;
mod market;
mod pack;
mod pack_files;
mod patch;
mod settings_file;
mod switch;

use std::path::{Path, PathBuf};

use owo_git_domain::diff::fingerprint;
use owo_git_domain::skill::{SkillInfo, body, read_skill};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use agents::AgentView;
use agents::{AGENTS, Agent, find_agent};
pub use market::{Audit, MARKET, Market, MarketSkill, MarketSkillDetail};
pub use pack::{Pack, PackOrder, PackPlace, write_source};
pub(crate) use patch::{patched, patched_toml};
pub(crate) use settings_file::{read, replace, replace_if, rewrite, unreadable};
pub use switch::SkillState;

use crate::error::{EngineError, Result};
use crate::true_path::true_path;

const MAX_TEXT: u64 = 1_000_000;
const MOST_PER_FOLDER: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillPlace {
    User,
    Project,
    /// Came with the agent.
    System,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Skill {
    /// Of the agent and the folder.
    pub id: String,
    pub agent: &'static str,
    pub place: SkillPlace,
    /// Name of the folder. Agents use it to call and to turn off the skill.
    pub folder: String,
    pub path: String,
    /// Same for one skill that several agents reach through links.
    pub origin: String,
    #[serde(flatten)]
    pub info: SkillInfo,
    /// Repository it was installed from, if a lock file tells.
    pub source: Option<String>,
    pub state: SkillState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillList {
    pub agents: Vec<AgentView>,
    pub skills: Vec<Skill>,
    /// Folders without a readable `SKILL.md`, and damaged settings.
    pub problems: Vec<SkillProblem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillProblem {
    pub path: String,
    pub error: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillText {
    pub text: String,
    /// Everything in the folder, so that scripts do not go unnoticed.
    pub files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillChange {
    pub agent: String,
    /// Name of the folder.
    pub skill: String,
    pub enabled: bool,
}

/// Looks at the folders of one user, and of one project if given.
pub struct Skills {
    home: PathBuf,
    project: Option<PathBuf>,
}

impl Skills {
    pub fn new(home: PathBuf, project: Option<PathBuf>) -> Self {
        Skills { home, project }
    }

    /// Reads many small files, so call it on a thread that may wait.
    pub fn list(&self) -> SkillList {
        let mut list = SkillList {
            agents: AGENTS.iter().map(|agent| agent.view(&self.home)).collect(),
            skills: Vec::new(),
            problems: Vec::new(),
        };
        for agent in AGENTS.iter().filter(|agent| agent.installed(&self.home)) {
            let settings = match switch::Settings::read(agent, &self.home, self.project()) {
                Ok(settings) => settings,
                Err(error) => {
                    list.problems.push(SkillProblem {
                        path: error.detail,
                        error: error.code,
                    });
                    switch::Settings::unreadable(agent)
                }
            };
            for (place, folder) in self.folders(agent) {
                self.collect(agent, place, &folder, &settings, &mut list);
            }
        }
        list
    }

    fn project(&self) -> Option<&Path> {
        self.project.as_deref()
    }

    fn folders(&self, agent: &Agent) -> Vec<(SkillPlace, PathBuf)> {
        let mut folders = Vec::new();
        if let Some(project) = &self.project {
            let own = agent.project_folders.iter();
            folders.extend(own.map(|path| (SkillPlace::Project, project.join(path))));
        }
        let user = agent.user_folders.iter();
        folders.extend(user.map(|path| (SkillPlace::User, self.home.join(path))));
        let system = agent.system_folders.iter();
        folders.extend(system.map(|path| (SkillPlace::System, self.home.join(path))));
        folders
    }

    fn collect(
        &self,
        agent: &'static Agent,
        place: SkillPlace,
        folder: &Path,
        settings: &switch::Settings,
        list: &mut SkillList,
    ) {
        let Ok(entries) = std::fs::read_dir(folder) else {
            return; // Most of the possible folders do not exist.
        };
        let sources = self.sources(place, folder);
        let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        paths.sort();
        for path in paths.into_iter().take(MOST_PER_FOLDER) {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            // Follows links: skills are often linked from one shared folder.
            if name.starts_with('.') || !path.is_dir() {
                continue;
            }
            if place == SkillPlace::Project
                && !agent.follows_outside_project_links
                && self
                    .project()
                    .is_some_and(|project| !is_inside_project(project, &path))
            {
                continue;
            }
            let Some(text) = read_text(&path.join("SKILL.md")) else {
                let problem = SkillProblem {
                    path: path.display().to_string(),
                    error: "skill_unreadable",
                };
                if !list.problems.contains(&problem) {
                    list.problems.push(problem);
                }
                continue;
            };
            let origin = true_path(&path).unwrap_or_else(|_| path.clone());
            let id = format!("{}\n{}", agent.id, path.display());
            list.skills.push(Skill {
                id: fingerprint(id.as_bytes()),
                agent: agent.id,
                place,
                info: read_skill(&text, &name),
                source: sources
                    .iter()
                    .find(|(known, _)| *known == name)
                    .map(|(_, source)| source.clone()),
                state: settings.state(&name, &path, place),
                origin: origin.display().to_string(),
                path: path.display().to_string(),
                folder: name.into_owned(),
            });
        }
    }

    /// Lock files of the `skills` command line tool and of this program.
    fn sources(&self, place: SkillPlace, folder: &Path) -> Vec<(String, String)> {
        let mut files = vec![folder.join(market::RECORD)];
        match (place, self.project()) {
            (SkillPlace::Project, Some(project)) => files.push(project.join("skills-lock.json")),
            _ => files.push(self.home.join(".agents/.skill-lock.json")),
        }
        let mut sources = Vec::new();
        for file in files {
            let content = read_text(&file).unwrap_or_default();
            let content: Value = serde_json::from_str(&content).unwrap_or_default();
            let skills = content["skills"].as_object().into_iter().flatten();
            sources.extend(skills.filter_map(|(name, skill)| {
                Some((name.clone(), skill["source"].as_str()?.to_owned()))
            }));
        }
        sources
    }

    /// The instructions of a listed skill. The id decides, not a path, so
    /// nothing else can be read this way.
    pub fn text(&self, id: &str) -> Result<SkillText> {
        let skill = self.find(|skill| skill.id == id)?;
        let folder = Path::new(&skill.path);
        let text = read_text(&folder.join("SKILL.md"));
        let text = text.ok_or_else(|| EngineError::code("skill_unreadable"))?;
        let mut files = Vec::new();
        list_files(folder, folder, 0, &mut files);
        files.sort();
        Ok(SkillText {
            text: body(&text).to_owned(),
            files,
        })
    }

    /// Turns a skill on or off, for the project if there is one.
    pub fn change(&self, change: &SkillChange) -> Result<()> {
        let agent = find_agent(&change.agent)
            .ok_or_else(|| EngineError::new("unknown_skill", &change.agent))?;
        let skill = self.find(|skill| skill.agent == agent.id && skill.folder == change.skill)?;
        switch::write(
            agent,
            &self.home,
            self.project(),
            &skill.folder,
            Path::new(&skill.path),
            change.enabled,
        )
    }

    fn find(&self, wanted: impl Fn(&Skill) -> bool) -> Result<Skill> {
        let skills = self.list().skills;
        let found = skills.into_iter().find(|skill| wanted(skill));
        found.ok_or_else(|| EngineError::code("unknown_skill"))
    }

    /// Copies a skill into the folders of agents. Nothing is overwritten.
    pub fn install(&self, skill: &MarketSkillDetail, agents: &[String]) -> Result<()> {
        let mut folders = Vec::new();
        for id in agents {
            let agent = find_agent(id).ok_or_else(|| EngineError::new("unknown_skill", id))?;
            let folder = agent.folder_for_new(&self.home, self.project());
            folders.extend(folder.filter(|folder| !folders.contains(folder)));
        }
        if folders.is_empty() {
            return Err(EngineError::code("bad_request"));
        }
        market::install(skill, &folders)
    }
}

/// Whether the home folder shows signs that an agent is in use.
pub(crate) fn agent_installed(id: &str, home: &Path) -> bool {
    find_agent(id).is_some_and(|agent| agent.installed(home))
}

fn is_inside_project(project: &Path, path: &Path) -> bool {
    let Ok(root) = true_path(project) else {
        return false;
    };
    true_path(path).is_ok_and(|real| real.starts_with(&root))
}

fn list_files(root: &Path, folder: &Path, depth: usize, files: &mut Vec<String>) {
    const DEPTH: usize = 6;
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        if files.len() >= MOST_PER_FOLDER {
            return;
        }
        let path = entry.path();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            if depth < DEPTH && entry.file_name() != ".git" {
                list_files(root, &path, depth + 1, files);
            }
        } else if let Ok(name) = path.strip_prefix(root) {
            files.push(name.to_string_lossy().replace('\\', "/"));
        }
    }
}

fn read_text(path: &Path) -> Option<String> {
    let info = std::fs::metadata(path).ok()?;
    if !info.is_file() || info.len() > MAX_TEXT {
        return None;
    }
    Some(String::from_utf8_lossy(&std::fs::read(path).ok()?).into_owned())
}
