use super::*;

impl Workspace {
    /// A project may use its own gateway or key. Never erase the user's
    /// subscription limits just because this copy took another route.
    pub(in crate::workspace) fn learn_copy(&self, agent: Agent, account: &Account) -> Result<()> {
        let program = Program::from(agent);
        let id = program.id();
        if account.subscription && !account.gateway {
            if !account
                .windows
                .iter()
                .any(|w| w.scope.is_none() && w.resets_at.is_some_and(|reset| reset > now()))
            {
                return Err(EngineError::code("ask_denied"));
            }
            self.plans
                .learn(id, &account.windows, Some(&account.credits), true)?;
            lock(&self.plans.accounts).insert(id.into(), Ok(account.clone()));
            self.reserve_changed(program);
        }
        Ok(())
    }

    // A changed identity or route requires fresh consent on the next call.
    // Keep the quota data and the reserve guard for other tasks intact.
    pub(in crate::workspace) fn forget_payer(&self, agent: Agent) {
        let mut accounts = lock(&self.plans.accounts);
        if let Some(Ok(account)) = accounts.get_mut(Program::from(agent).id()) {
            account.login = None;
        }
    }
}
