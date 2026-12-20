//! UIGridStyleLayout `SortOrder.Custom`: an order computed by the
//! script's custom sort function and kept by the GUI for layout
//! (docs/behavior/gui/layout.md#ui-layouts).

use super::{gui_children, visible};
use rook_dom::{Dom, InstanceId};

use crate::Gui;

/// One child a custom sort function compares: its instance, name and
/// LayoutOrder, the automatic re-sort triggers besides being added or
/// removed.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomSortChild {
    pub id: InstanceId,
    pub name: String,
    pub layout_order: i64,
}

/// What a custom sort depends on: the layout's SortOrder and its visible
/// GUI children through Folders, in child order.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomSortInput {
    pub order: Option<&'static str>,
    pub children: Vec<CustomSortChild>,
}

impl Gui {
    /// What `layout`'s custom sort sees now (visible GUI children through
    /// Folders and the layout's SortOrder), to tell when to call the
    /// script's sort function again.
    pub fn custom_sort_input(&self, dom: &Dom, layout: InstanceId) -> CustomSortInput {
        let children = dom
            .parent(layout)
            .map(|parent| gui_children(dom, parent))
            .unwrap_or_default()
            .into_iter()
            .filter(|&id| visible(dom, id))
            .map(|id| CustomSortChild {
                id,
                name: dom.name(id).to_owned(),
                layout_order: dom.number_property(id, "LayoutOrder").unwrap_or(0.0) as i64,
            })
            .collect();
        CustomSortInput {
            order: dom.enum_item_property(layout, "SortOrder"),
            children,
        }
    }

    /// Set (or with `None` clear) the custom order of `layout` and mark
    /// its tree to lay out again when it changed.
    pub fn set_custom_order(&mut self, layout: InstanceId, order: Option<Vec<InstanceId>>) {
        let changed = match &order {
            Some(order) => self.custom_orders.get(&layout) != Some(order),
            None => self.custom_orders.contains_key(&layout),
        };
        if !changed {
            return;
        }
        match order {
            Some(order) => {
                self.custom_orders.insert(layout, order);
            }
            None => {
                self.custom_orders.remove(&layout);
            }
        }
        self.changed.insert(layout);
    }

    /// Lay `layout`'s tree out again, as `ApplyLayout` forces.
    pub fn relayout(&mut self, layout: InstanceId) {
        self.changed.insert(layout);
    }

    /// Set or clear `layout`'s custom order and lay its tree out now.
    pub fn apply_custom_order(
        &mut self,
        dom: &mut Dom,
        layout: InstanceId,
        order: Option<Vec<InstanceId>>,
    ) {
        self.set_custom_order(layout, order);
        self.sync_for(dom, layout);
    }
}
