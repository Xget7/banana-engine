//! The `Animate` script every character gets, as on Roblox: a LocalScript
//! that plays the idle, walk, run, jump, fall, climb, swim and sit
//! animations as the Humanoid moves (docs/behavior/characters/animation.md).
//! Rook doesn't ship it: the engine builds it from Roblox's client
//! packages ([`AnimateSource`]).

use std::sync::Arc;

use rook_dom::{Dom, DomError, InstanceId};

use super::RigType;
use crate::runtime::world::World;

/// Builds a detached LocalScript named `Animate`, with its children (the
/// StringValues and Animations it reads), for a rig type; `None` when
/// Roblox's files for it can't be had.
pub type BuildAnimate = dyn Fn(&mut Dom, RigType) -> Option<InstanceId> + Send + Sync;

#[derive(Clone)]
pub struct AnimateSource(pub Arc<BuildAnimate>);

impl std::fmt::Debug for AnimateSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AnimateSource")
    }
}

/// Give `character` the default `Animate` unless it already has a child of
/// that name, from StarterCharacterScripts or a StarterCharacter.
/// Inference: by analogy with `Health`, which a script of that name in
/// StarterCharacterScripts replaces (Confirmed: creator-docs
/// StarterCharacterScripts); developers replace `Animate` the same way.
pub(super) fn install(w: &mut World, character: InstanceId) -> Result<(), DomError> {
    let Some(source) = w.animate.clone() else {
        return Ok(());
    };
    if w.dom
        .find_first_child(character, "Animate", false)
        .is_some()
    {
        return Ok(());
    }
    let rig = match (w.dom.find_first_child_of_class(character, "Humanoid"))
        .and_then(|h| w.dom.enum_item_property(h, "RigType"))
    {
        Some("R6") => RigType::R6,
        _ => RigType::R15,
    };
    match (source.0)(&mut w.dom, rig) {
        Some(script) => w.dom.set_parent(script, Some(character)),
        None => Ok(()),
    }
}
