//! LayerCollector:GetLayoutNodeTree: the laid-out GUI tree with each
//! node's absolute bounds, visibility and children through Folders
//! (docs/behavior/gui/scrolling.md and layout.md). The deprecated method
//! has no documented dictionary schema beyond returning a Dictionary, so
//! this is Rook's own node shape.

use glam::Vec2;
use rook_dom::{Dom, InstanceId};

use super::{Layout, gui_children};
use crate::Gui;

/// One node of a LayerCollector's laid-out GUI tree.
#[derive(Debug, Clone)]
pub struct LayoutNode {
    /// The GUI object or LayerCollector at this node.
    pub instance: InstanceId,
    pub class_name: String,
    pub name: String,
    /// `AbsolutePosition`: the top left in screen pixels.
    pub position: Vec2,
    /// `AbsoluteSize`.
    pub size: Vec2,
    /// `AbsoluteRotation` in degrees.
    pub rotation: f32,
    /// Shown: this node's `Visible`/`Enabled` and every ancestor's.
    pub visible: bool,
    /// GUI descendants in child order, with Folders flattened.
    pub children: Vec<LayoutNode>,
}

impl Gui {
    /// The laid-out node tree rooted at the LayerCollector `top`, if it
    /// has a layout now (`Gui::sync_for` first). `None` when it has none.
    pub fn layout_node_tree(&self, dom: &Dom, top: InstanceId) -> Option<LayoutNode> {
        let placed = *self.layout.placed.get(&top)?;
        Some(self.layout_node(dom, &self.layout, top, placed, true))
    }

    fn layout_node(
        &self,
        dom: &Dom,
        layout: &Layout,
        id: InstanceId,
        placed: super::Placed,
        parent_visible: bool,
    ) -> LayoutNode {
        let shown = if dom.is_a(id, "LayerCollector") {
            dom.bool_property(id, "Enabled") != Some(false)
        } else {
            dom.bool_property(id, "Visible") != Some(false)
        };
        let visible = parent_visible && shown;
        let children = gui_children(dom, id)
            .into_iter()
            .filter_map(|child| {
                let placed = *layout.placed.get(&child)?;
                Some(self.layout_node(dom, layout, child, placed, visible))
            })
            .collect();
        LayoutNode {
            instance: id,
            class_name: dom.class_name(id).to_owned(),
            name: dom.name(id).to_owned(),
            position: placed.top_left(),
            size: placed.size(),
            rotation: placed.rotation,
            visible,
            children,
        }
    }
}
