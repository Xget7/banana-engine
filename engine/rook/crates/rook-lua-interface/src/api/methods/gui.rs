//! GUI's methods: GuiService and PlayerGui, StyleRules, text sizes, TextBox focus and TextChatService.

use crate::api::methods::{RawMethod, first, mutate, ret_instances};

mod adornment_text;
pub(crate) mod chat_window;
pub(crate) mod dialog;
pub(crate) mod drag;
pub(crate) mod helpers;
pub(crate) mod layout_nodes;
pub(crate) mod layouts;
pub(crate) mod path2d;
mod plugin_gui;
pub(crate) mod screen;
pub(crate) mod scrolling;
pub(crate) mod service;
mod styles;
pub(crate) mod text;
pub(crate) mod text_chat;
pub(crate) mod textbox;
pub(crate) mod video_frame;

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    first(
        &[
            adornment_text::native,
            chat_window::native,
            dialog::native,
            drag::native,
            layout_nodes::native,
            layouts::native,
            path2d::native,
            plugin_gui::native,
            screen::native,
            scrolling::native,
            service::native,
            textbox::native,
            text::native,
            styles::native,
            text_chat::native,
            video_frame::native,
        ],
        owner,
        name,
    )
}

pub(crate) fn luau_source(owner: &str, name: &str) -> Option<&'static str> {
    first(&[screen::luau_source, text_chat::luau_source], owner, name)
}
