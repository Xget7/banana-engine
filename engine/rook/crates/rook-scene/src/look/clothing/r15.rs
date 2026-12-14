//! Clothing on R15 bodies: each body part's mesh reads its clothing
//! through its UVs from the layout one of Roblox's compositing meshes
//! paints the template into (`avatar/compositing/R15Composit*.mesh`).

use super::*;

/// Where a body part's clothing goes: the compositing mesh laying the
/// template out as the part's mesh UVs read it, the size it paints, and
/// which clothing it shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Region {
    pub(super) mesh: &'static str,
    width: u32,
    height: u32,
    shows: Shows,
}

pub(super) const COMPOSITING: &str = "rbxasset://avatar/compositing/";

/// Measured from the packages' meshes (2026-12-12): the torso's lays the
/// template's torso out over 388 × 272 pixels, each arm's its arm over
/// 264 × 284.
const TORSO_REGION: Region = Region {
    mesh: "R15CompositTorsoBase.mesh",
    width: 388,
    height: 272,
    shows: TORSO,
};
const LEFT_ARM: Region = Region {
    mesh: "R15CompositLeftArmBase.mesh",
    width: 264,
    height: 284,
    shows: ARM,
};
const RIGHT_ARM: Region = Region {
    mesh: "R15CompositRightArmBase.mesh",
    ..LEFT_ARM
};
/// Inference: the packages have no R15 leg meshes, and the Pants
/// template's legs sit where the Shirt's arms do (creator-docs
/// classic-clothing), so legs are laid out as arms.
const LEFT_LEG: Region = Region {
    shows: LEG,
    ..LEFT_ARM
};
const RIGHT_LEG: Region = Region {
    shows: LEG,
    ..RIGHT_ARM
};

pub(super) fn region(part: &str) -> Option<Region> {
    Some(match part {
        "UpperTorso" | "LowerTorso" => TORSO_REGION,
        "LeftUpperArm" | "LeftLowerArm" | "LeftHand" => LEFT_ARM,
        "RightUpperArm" | "RightLowerArm" | "RightHand" => RIGHT_ARM,
        "LeftUpperLeg" | "LeftLowerLeg" | "LeftFoot" => LEFT_LEG,
        "RightUpperLeg" | "RightLowerLeg" | "RightFoot" => RIGHT_LEG,
        _ => return None,
    })
}

/// The classic package uses one 1024 x 512 atlas. Each compositing
/// mesh addresses the region sampled by the corresponding limb.
pub(super) fn package_region(part: &str) -> Option<Region> {
    let (mesh, shows) = match part {
        "Torso" => ("CompositTorsoBase.mesh", TORSO),
        "Left Arm" => ("CompositLeftArmBase.mesh", ARM),
        "Right Arm" => ("CompositRightArmBase.mesh", ARM),
        "Left Leg" => ("CompositLeftLegBase.mesh", LEG),
        "Right Leg" => ("CompositRightLegBase.mesh", LEG),
        _ => return None,
    };
    Some(Region {
        mesh,
        width: 1024,
        height: 512,
        shows,
    })
}

impl SceneCache {
    /// The image `part` draws through its UVs, once its compositing mesh
    /// and the templates have loaded.
    pub(super) fn mesh_clothing(
        &mut self,
        dom: &Dom,
        part: InstanceId,
        character: InstanceId,
        region: Region,
    ) -> Option<ImageHash> {
        // Both asked for at once, so neither waits on the other.
        let url = format!("{COMPOSITING}{}", region.mesh);
        let mesh = self.file_state(part, &url, Want::Mesh);
        let mut key = blake3::Hasher::new();
        key.update(b"rook clothing mesh v2\0");
        let worn = self.worn(dom, part, character, region.shows, &mut key)?;
        let FileState::Loaded(mesh_hash) = mesh else {
            return None;
        };
        key.update(&mesh_hash);
        let mesh = self.scene.meshes.get(&MeshHash(mesh_hash))?.clone();
        let hash = ImageHash(*key.finalize().as_bytes());
        self.painted(&worn, &mesh, (region.width, region.height), hash)
    }
}
