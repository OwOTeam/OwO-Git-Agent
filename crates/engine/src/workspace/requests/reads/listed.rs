use super::{AiPolicy, EXPIRED, REFUSED, RepoEntry, Result, Workspace, lock};

impl Workspace {
    pub(in crate::workspace) fn update_listed(&self, entry: RepoEntry) -> Result<RepoEntry> {
        let mut reads = lock(&self.requests.reads);
        let was_allowed = lock(&self.registry).get(&entry.id)?.ai_policy == AiPolicy::Allow;
        let saved = lock(&self.registry).update(entry)?;
        if saved.ai_policy == AiPolicy::LocalOnly || was_allowed && saved.ai_policy == AiPolicy::Ask
        {
            let why = if saved.ai_policy == AiPolicy::LocalOnly {
                "ai_local_only"
            } else {
                REFUSED
            };
            reads.stop_sharing(|key| key.project == saved.id, why);
        }
        for at in (0..reads.open.len()).rev() {
            let one = &mut reads.open[at];
            if one.project != saved.id {
                continue;
            }
            if one.ends().is_over() {
                reads.finish(at, Some(EXPIRED));
            } else if one.talk.is_some() || saved.ai_policy == AiPolicy::Ask {
                one.name.clone_from(&saved.name);
            } else {
                reads.finish(
                    at,
                    (saved.ai_policy == AiPolicy::LocalOnly).then_some("ai_local_only"),
                );
            }
        }
        self.requests.changed_reads();
        Ok(saved)
    }

    pub(in crate::workspace) fn remove_listed(&self, id: &str) -> Result<RepoEntry> {
        let mut reads = lock(&self.requests.reads);
        let removed = lock(&self.registry).remove(id)?;
        reads.stop_sharing(|key| key.project == id, "unknown_project");
        if let Some(at) = reads.open.iter().position(|one| one.project == id) {
            reads.finish(at, Some("unknown_project"));
        }
        self.requests.changed_reads();
        // An exception may be stricter than the default. Keep it until the
        // removal has reached disk, even if the registry cannot be saved.
        reads.save_levels(self, Some(id), None)?;
        Ok(removed)
    }
}
impl super::Reads {
    pub fn who(&self, id: &str) -> Option<(Option<String>, String)> {
        let one = self.open.iter().find(|one| one.id == id)?;
        Some((one.readers.first()?.name.clone(), one.name.clone()))
    }
}
