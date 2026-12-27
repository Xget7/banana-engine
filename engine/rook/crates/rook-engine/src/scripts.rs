use super::*;

impl DataModel {
    /// Start every server Script that should run, in tree order.
    ///
    /// A script enabled by one that ran before it in this pass (a game's
    /// loader setting its tagged scripts' `Disabled` to false) starts at
    /// once, as one enabled at any other time does.
    ///
    /// The physics world is built first, as part of loading, as engines
    /// build a level's collision when it loads: otherwise the first query
    /// (a client's first mouse ray, a script's first raycast) builds it in
    /// a frame.
    ///
    /// The pass counts as the end of a frame: what the scripts log reaches
    /// `MessageOut` and the history before their first wait returns
    /// (engine test `a_new_script_reads_its_first_message_when_studio_does`).
    pub fn start(&mut self) {
        self.start_with_core_script(None);
    }

    pub(crate) fn start_with_core_script(&self, starter: Option<InstanceId>) {
        if self.role == Role::Server {
            self.leave_out_unknown_classes();
        }
        {
            let mut w = self.runtime.world_mut();
            let w = &mut *w;
            w.physics.prepare(&mut w.dom);
        }
        self.sync_loadstring();
        let root = self.runtime.world().dom.root();
        self.runtime.world_mut().runs_scripts = true;
        if self.role == Role::Server
            && let Some(patch) = self.core_scripts.as_deref()
        {
            patch.install_server(self);
        }
        if self.role == Role::Client {
            let first = self.runtime.world().dom.find_service("ReplicatedFirst");
            if let Some(first) = first {
                self.start_scripts_under(first);
            }
        }
        self.start_scripts_under(root);
        if let Some(starter) = starter
            && !self.runtime.is_started(starter)
        {
            self.runtime.run_script(starter);
        }
        if self.role == Role::Server {
            self.install_legacy_chat();
        }
        self.runtime.deliver_messages();
    }

    /// After the place's scripts started, which find no ChatServiceRunner
    /// yet (Observed in Studio 0.746).
    fn install_legacy_chat(&self) {
        let (start, left) = {
            let mut world = self.runtime.world_mut();
            let start = world.dom.journal().end();
            let patch = self.core_scripts.as_deref();
            (start, crate::chat::legacy::install(&mut world.dom, patch))
        };
        if let Some(source) = left
            && let Err(e) = self.runtime.run_source("ChatLocalization", &source, None)
        {
            tracing::warn!("installing the chat: {e}");
        }
        // Whatever waits on the runner's copy wakes here.
        self.runtime.dispatch_since(start);
    }

    fn start_scripts_under(&self, id: InstanceId) {
        let mut candidates = vec![id];
        candidates.extend(self.runtime.world().dom.descendants(id));
        for script in candidates {
            if self.should_run(script) {
                self.runtime.run_script(script);
            }
        }
    }

    /// Whether a script starts here: it isn't running, and runs where it
    /// is (`rook_lua`'s rule, which also stops scripts that leave).
    fn should_run(&self, id: InstanceId) -> bool {
        !self.runtime.is_started(id) && self.runtime.runs_here(id)
    }
}
