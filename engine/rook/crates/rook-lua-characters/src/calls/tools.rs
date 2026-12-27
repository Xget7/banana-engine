use crate::characters_area::AT;
use rook_dom::InstanceId;

use crate::{Runtime, ToolActivation, ToolMove};

pub trait ToolsRuntime {
    fn take_tool_moves(&self) -> Vec<ToolMove>;
    fn repeat_tool_move(
        &self,
        player: InstanceId,
        tool: InstanceId,
        parent: InstanceId,
    ) -> Option<InstanceId>;
    fn take_tool_activations(&self) -> Vec<ToolActivation>;
    fn deliver_tool_activation(&self, player: Option<InstanceId>, activation: ToolActivation);
    fn activate_tools(&self, down: bool);
    fn drop_tools(&self);
    fn tool_touched(&self, part: InstanceId, other: InstanceId);
}

impl ToolsRuntime for Runtime {
    fn take_tool_moves(&self) -> Vec<ToolMove> {
        std::mem::take(&mut self.world_mut().area[AT].tool_moves)
    }

    fn repeat_tool_move(
        &self,
        player: InstanceId,
        tool: InstanceId,
        parent: InstanceId,
    ) -> Option<InstanceId> {
        self.guarded(|| crate::api::methods::tools::repeat_move(self.lua(), player, tool, parent))
    }

    fn take_tool_activations(&self) -> Vec<ToolActivation> {
        std::mem::take(&mut self.world_mut().area[AT].tool_activations)
    }

    fn deliver_tool_activation(&self, player: Option<InstanceId>, activation: ToolActivation) {
        self.guarded(|| {
            crate::api::methods::tools::deliver_activation(self.lua(), player, activation);
            crate::runtime::threads::drain_deferred(self.lua());
        });
    }

    fn activate_tools(&self, down: bool) {
        self.guarded(|| {
            crate::api::methods::tools::activate_held(self.lua(), down);
            crate::runtime::threads::drain_deferred(self.lua());
        });
    }

    fn drop_tools(&self) {
        self.guarded(|| {
            crate::api::methods::tools::drop_held(self.lua());
            crate::runtime::threads::drain_deferred(self.lua());
        });
    }

    fn tool_touched(&self, part: InstanceId, other: InstanceId) {
        self.guarded(|| crate::api::methods::tools::touched(self.lua(), part, other));
    }
}
