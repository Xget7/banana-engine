use super::*;
use glam::{Mat3, Vec3};
use rook_content::decode::mesh::Mesh;
use rook_render::{BlueprintLook, DrawShape, MeshHash, PartInstance};
use rook_types::{PartShape, TrussLook, TrussStyle};
use std::collections::HashMap;

const STRIDE: usize = 18;
const FILE: usize = 7;
const CELL: f32 = 4.0;
const NEAR: f32 = 0.5;

#[derive(Default)]
pub(crate) struct Sketches {
    files: Vec<Arc<Mesh>>,
    parts: HashMap<u32, Vec<PartInstance>>,
}

fn hash(file: usize) -> MeshHash {
    let mut bytes = [0; 32];
    bytes[..8].copy_from_slice(&(file as u64).to_le_bytes());
    MeshHash(bytes)
}

fn part(row: &[f32]) -> Result<PartInstance, String> {
    if !row.iter().all(|n| n.is_finite()) {
        return Err("a blueprint part isn't made of numbers".into());
    }
    let vector = |at: usize| Vec3::from_slice(&row[at..at + 3]);
    let axes = [vector(5), vector(8), vector(11)];
    let rotation = Mat3::from_cols_array_2d(&axes.map(|row| row.to_array())).transpose();
    let (kind, extra) = (row[0] as usize, row[1]);
    let (position, size) = (vector(2), vector(14));
    let mut fitted = size;
    let shape = match kind {
        0..5 => {
            let own = PartShape::ALL[kind];
            if extra == 0.0 {
                fitted = own.extent(size);
            }
            DrawShape::Part(own)
        }
        5 => {
            let truss = TrussLook::of(size, TrussStyle::from_u32(extra as u32));
            return Ok(PartInstance {
                color: [row[17]; 3],
                ..PartInstance::plain(
                    DrawShape::Truss(truss.shape),
                    position + rotation * truss.offset,
                    rotation * truss.turn,
                    Vec3::ONE,
                )
            });
        }
        6 => DrawShape::Head,
        FILE => DrawShape::File(hash(extra as usize)),
        _ => return Err(format!("no blueprint shape {kind}")),
    };
    Ok(PartInstance {
        color: [row[17]; 3],
        ..PartInstance::plain(shape, position, rotation, fitted)
    })
}

fn cell(at: Vec3) -> [i32; 3] {
    (at / CELL).floor().as_ivec3().to_array()
}

fn standing(parts: &[PartInstance], world: &[PartInstance]) -> Vec<bool> {
    let mut wanted: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
    for (i, part) in parts.iter().enumerate() {
        wanted.entry(cell(part.position)).or_default().push(i);
    }
    let file = |shape| matches!(shape, DrawShape::File(_));
    let mut found = vec![false; parts.len()];
    for real in world {
        let (low, high) = (cell(real.position - NEAR), cell(real.position + NEAR));
        for x in low[0]..=high[0] {
            for y in low[1]..=high[1] {
                for z in low[2]..=high[2] {
                    for &i in wanted.get(&[x, y, z]).into_iter().flatten() {
                        let part = &parts[i];
                        found[i] |= part.position.distance(real.position) < NEAR
                            && file(part.shape) == file(real.shape)
                            && part.size.abs_diff_eq(real.size, 0.1);
                    }
                }
            }
        }
    }
    found
}

#[wasm_bindgen]
impl View {
    pub fn blueprint_mesh(&mut self, bytes: &[u8]) -> Result<u32, JsValue> {
        let mesh = Mesh::decode_file(bytes).map_err(|e| e.to_string())?;
        self.sketches.files.push(Arc::new(mesh));
        Ok(self.sketches.files.len() as u32 - 1)
    }

    pub fn blueprint_draw(&mut self, key: u32, rows: &[f32]) -> Result<u32, JsValue> {
        if rows.is_empty() || !rows.len().is_multiple_of(STRIDE) {
            return Err("a blueprint needs whole parts".into());
        }
        let parts = rows
            .as_chunks::<STRIDE>()
            .0
            .iter()
            .map(|row| part(row))
            .collect::<Result<Vec<_>, _>>()?;
        let meshes = self
            .sketches
            .files
            .iter()
            .enumerate()
            .map(|(i, mesh)| (hash(i), Arc::clone(mesh)))
            .collect();
        let hidden = BlueprintLook {
            lines: 0.0,
            faces: 0.0,
            opacity: 0.0,
        };
        self.renderer.set_blueprint(key, &parts, &meshes, hidden);
        let count = parts.len() as u32;
        self.sketches.parts.insert(key, parts);
        Ok(count)
    }

    pub fn blueprint_look(&mut self, key: u32, lines: f32, faces: f32, opacity: f32) {
        self.renderer.look_blueprint(
            key,
            BlueprintLook {
                lines,
                faces,
                opacity,
            },
        );
    }

    pub fn blueprint_remove(&mut self, key: u32) {
        self.sketches.parts.remove(&key);
        self.renderer.remove_blueprint(key);
    }

    pub fn blueprint_expect(&mut self, key: u32) {
        if let Some(parts) = self.sketches.parts.get_mut(&key) {
            let mut standing = standing(parts, &self.scene.parts).into_iter();
            parts.retain(|_| standing.next() == Some(false));
        }
    }

    pub fn blueprint_covered(&self, key: u32) -> f32 {
        let Some(parts) = self.sketches.parts.get(&key) else {
            return 0.0;
        };
        if parts.is_empty() {
            return 1.0;
        }
        let found = standing(parts, &self.scene.parts);
        found.iter().filter(|&&f| f).count() as f32 / parts.len() as f32
    }

    pub fn blueprint_stats(&self) -> Vec<u32> {
        let (faces, edges) = self.renderer.blueprint_counts();
        vec![self.sketches.parts.len() as u32, faces, edges]
    }

    pub fn redraw(&mut self) -> Result<bool, JsValue> {
        let Some(camera) = self.camera.filter(|_| self.renderer.blueprints_changed()) else {
            return Ok(false);
        };
        self.present(camera, self.time)?;
        Ok(true)
    }
}
