use super::*;

impl Workspace {
    // The button authorizes a preflight on this copy only. Do not release
    // other pending requests until the agent confirms subscription billing.
    pub(in crate::workspace) fn confirm_project(&self, access: &Access) -> Result<()> {
        let mut reads = lock(&self.requests.reads);
        access.check(self)?;
        if access.grant.get().is_none() {
            return Ok(());
        }
        let project = &access.key.project;
        if lock(&self.registry).get(project)?.ai_policy != AiPolicy::Allow {
            return Err(EngineError::code("ask_denied"));
        }
        if reads.sharing.saved.level(project) != SharingLevel::Ask {
            reads.save_levels(self, Some(project), Some(SharingLevel::Ask))?;
            reads.allow_sharing(Some(project));
            self.requests.changed_reads();
        }
        Ok(())
    }

    pub(in crate::workspace::requests::reads) fn answer_sharing(
        &self,
        reads: &mut Reads,
        at: usize,
        decision: ReadDecision,
    ) -> Result<()> {
        let one = &reads.open[at];
        let over = || EngineError::code("request_over");
        let access = one
            .readers
            .first()
            .and_then(|r| r.access.as_ref())
            .ok_or_else(over)?;
        if access.refusal(self).is_some()
            || lock(&self.registry).get(&one.project)?.ai_policy != AiPolicy::Allow
        {
            return Err(over());
        }
        let level = reads.sharing.saved.level(&one.project);
        match decision {
            ReadDecision::No => reads.finish(at, Some(DENIED)),
            ReadDecision::Once => {
                if one.ask.is_none()
                    && level != SharingLevel::Each
                    && !access.key.visitor.connection.is_empty()
                {
                    reads.sharing.once.push(access.key.clone());
                }
                reads.finish(at, None);
            }
            ReadDecision::Project if one.lasting(level) && one.ask.is_some() => {
                let _ = access.grant.set(());
                reads.finish(at, None);
            }
            ReadDecision::Project if one.lasting(level) => {
                let project = one.project.clone();
                reads.save_levels(self, Some(&project), Some(SharingLevel::Ask))?;
                reads.allow_sharing(Some(&project));
            }
            _ => return Err(EngineError::code("bad_request")),
        }
        Ok(())
    }
}
