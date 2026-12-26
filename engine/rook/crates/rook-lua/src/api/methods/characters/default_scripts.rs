//! The scripts every character gets, as on Roblox: `Animate`, a
//! LocalScript that plays the idle, walk, run, jump, fall, climb, swim and
//! sit animations as the Humanoid moves
//! (docs/behavior/characters/animation.md), and `Health`, a server Script
//! that regenerates it (docs/behavior/characters/spawning.md).
//! Rook doesn't ship them: the engine builds them from Roblox's client
//! packages ([`DefaultScripts`]).

use crate::characters_area::AT;
use std::sync::Arc;

use rook_dom::{Dom, DomError, InstanceId};

use super::RigType;
use crate::runtime::world::World;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefaultScript {
    Animate,
    Health,
}

impl DefaultScript {
    pub fn name(self) -> &'static str {
        match self {
            Self::Animate => "Animate",
            Self::Health => "Health",
        }
    }
}

/// Builds a detached script of that name, with its children (the
/// StringValues and Animations `Animate` reads), for a rig type; `None`
/// when Roblox's files for it can't be had.
pub type BuildDefaultScript =
    dyn Fn(&mut Dom, DefaultScript, RigType) -> Option<InstanceId> + Send + Sync;

#[derive(Clone)]
pub struct DefaultScripts(pub Arc<BuildDefaultScript>);

impl std::fmt::Debug for DefaultScripts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DefaultScripts")
    }
}

/// Give `character` each default script unless it already has a child of
/// that name, from StarterCharacterScripts or a StarterCharacter: any
/// class takes its place (measured).
pub(super) fn install(w: &mut World, character: InstanceId) -> Result<(), DomError> {
    let Some(source) = w.area[AT].default_scripts.clone() else {
        return Ok(());
    };
    let rig = match (w.dom.find_first_child_of_class(character, "Humanoid"))
        .and_then(|h| w.dom.enum_item_property(h, "RigType"))
    {
        Some("R6") => RigType::R6,
        _ => RigType::R15,
    };
    for script in [DefaultScript::Animate, DefaultScript::Health] {
        if w.dom
            .find_first_child(character, script.name(), false)
            .is_some()
        {
            continue;
        }
        if let Some(built) = (source.0)(&mut w.dom, script, rig) {
            w.dom.set_parent(built, Some(character))?;
        }
    }
    Ok(())
}
