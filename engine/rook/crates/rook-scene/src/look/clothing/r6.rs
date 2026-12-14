//! Clothing on R6 bodies, as an Approximation: each face of a body part's
//! box draws its own rectangle of the template, the way the template
//! unfolds the box (creator-docs classic-clothing). Roblox draws R6
//! clothing on bevelled limb meshes (`avatar/meshes/*.mesh`); Rook keeps
//! the boxes.

use rook_types::NormalId;

use super::*;

/// A template rectangle in pixels (left, top, width, height) for each face,
/// in `NormalId` order, the Bottom's turned half round.
///
/// Each limb's outer bounds are measured from the packages' R15
/// compositing meshes' UVs (2026-12-12); the faces inside them follow the
/// template's labels (Inference). Seen from outside with `NormalId`'s
/// image frames (sides up +Y, Top and Bottom up +Z), each rectangle lands
/// unturned, but for DOWN, whose top meets FRONT.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Limb {
    faces: [[u16; 4]; 6],
    shows: Shows,
}

const TORSO_LIMB: Limb = Limb {
    faces: [
        [165, 74, 64, 128],  // Right: R
        [231, 8, 128, 64],   // Top: UP
        [427, 74, 128, 128], // Back: BACK
        [361, 74, 64, 128],  // Left: L
        [231, 204, 128, 64], // Bottom: DOWN
        [231, 74, 128, 128], // Front: FRONT
    ],
    shows: TORSO,
};
/// The character's right arm and leg: L, B, R, F from the left, U above
/// F and D below it.
const RIGHT_LIMB: [[u16; 4]; 6] = [
    [151, 355, 64, 128],
    [217, 289, 64, 64],
    [85, 355, 64, 128],
    [19, 355, 64, 128],
    [217, 485, 64, 64],
    [217, 355, 64, 128],
];
/// The left arm and leg: F, L, B, R from the left.
const LEFT_LIMB: [[u16; 4]; 6] = [
    [506, 355, 64, 128],
    [308, 289, 64, 64],
    [440, 355, 64, 128],
    [374, 355, 64, 128],
    [308, 485, 64, 64],
    [308, 355, 64, 128],
];

pub(super) fn limb(part: &str) -> Option<Limb> {
    Some(match part {
        "Torso" => TORSO_LIMB,
        "Right Arm" => Limb {
            faces: RIGHT_LIMB,
            shows: ARM,
        },
        "Left Arm" => Limb {
            faces: LEFT_LIMB,
            shows: ARM,
        },
        "Right Leg" => Limb {
            faces: RIGHT_LIMB,
            shows: LEG,
        },
        "Left Leg" => Limb {
            faces: LEFT_LIMB,
            shows: LEG,
        },
        _ => return None,
    })
}

/// A quad covering a `w` × `h` canvas whose UVs reach the template's
/// `rect`, turned half round for the Bottom.
pub(super) fn face_quad(face: NormalId, [x, y, w, h]: [u16; 4]) -> Mesh {
    let (w, h) = (f32::from(w), f32::from(h));
    let min = [f32::from(x) / TEMPLATE[0], f32::from(y) / TEMPLATE[1]];
    let max = [
        (f32::from(x) + w) / TEMPLATE[0],
        (f32::from(y) + h) / TEMPLATE[1],
    ];
    // Canvas corners bottom-left, bottom-right, top-right, top-left (Y
    // up), and the template's corners they take (V down).
    let mut uvs = vec![
        [min[0], max[1]],
        [max[0], max[1]],
        [max[0], min[1]],
        [min[0], min[1]],
    ];
    if face == NormalId::Bottom {
        uvs.rotate_left(2);
    }
    Mesh {
        positions: vec![[0.0, 0.0, 0.0], [w, 0.0, 0.0], [w, h, 0.0], [0.0, h, 0.0]],
        uvs,
        indices: vec![0, 1, 2, 0, 2, 3],
        ..Mesh::default()
    }
}

impl SceneCache {
    /// The image on each face of `part`'s box, once the templates have
    /// loaded.
    pub(super) fn r6_clothing(
        &mut self,
        dom: &Dom,
        part: InstanceId,
        character: InstanceId,
        limb: Limb,
    ) -> Option<Vec<(ImageHash, ImagePlacement)>> {
        let mut key = blake3::Hasher::new();
        key.update(b"rook clothing r6\0");
        let worn = self.worn(dom, part, character, limb.shows, &mut key)?;
        let mut out = Vec::new();
        for (i, rect) in limb.faces.into_iter().enumerate() {
            let face = NormalId::from_u32(i as u32)?;
            let mut face_key = key.clone();
            face_key.update(&[i as u8]);
            for n in rect {
                face_key.update(&n.to_le_bytes());
            }
            let hash = ImageHash(*face_key.finalize().as_bytes());
            let size = (u32::from(rect[2]), u32::from(rect[3]));
            let image = self.painted(&worn, &face_quad(face, rect), size, hash)?;
            out.push((image, ImagePlacement::Face(face)));
        }
        Some(out)
    }
}
