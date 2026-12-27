use rook_dom::InstanceId;

use crate::{PromptAction, Runtime};

pub trait PromptsRuntime {
    fn update_prompts(&self);
    fn prompt_key(&self, key: u32, down: bool) -> bool;
    fn take_prompt_actions(&self) -> Vec<PromptAction>;
    fn deliver_prompt_action(&self, player: InstanceId, action: PromptAction);
}

impl PromptsRuntime for Runtime {
    fn update_prompts(&self) {
        self.guarded(|| {
            crate::api::methods::prompts::update(self.lua());
            crate::runtime::threads::drain_deferred(self.lua());
        });
    }

    fn prompt_key(&self, key: u32, down: bool) -> bool {
        self.guarded(|| {
            let taken = crate::api::methods::prompts::key(self.lua(), key, down);
            crate::runtime::threads::drain_deferred(self.lua());
            taken
        })
    }

    fn take_prompt_actions(&self) -> Vec<PromptAction> {
        self.guarded(|| crate::api::methods::prompts::take_actions(self.lua()))
    }

    fn deliver_prompt_action(&self, player: InstanceId, action: PromptAction) {
        self.guarded(|| {
            crate::api::methods::prompts::deliver(self.lua(), player, action);
            crate::runtime::threads::drain_deferred(self.lua());
        });
    }
}
