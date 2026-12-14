//! Build missing index levels on the simulation side, once per mesh sent.
//! Only the render packet gets the extra levels. Physics, saved assets and
//! the original full-detail vertex and triangle order are unchanged.
use rook_content::decode::mesh::Mesh;

mod eligible;
mod simplify;

/// Keep scratch allocations and CPU work bounded on the single-threaded worker.
/// Meshes outside the budget stay at the detail supplied by the place.
pub fn prepare(frame: &mut rook_render::remote::RemoteFrame) {
    // Both the capture and its consumer use the unmodified asset. Missing
    // sidecar entries stay at authored fidelity, with no worker retry.
    if cfg!(feature = "offline-geometry") {
        return;
    }
    let mut budget = 60_000;
    for mesh in frame.new_meshes_mut() {
        let count = mesh.indices.len();
        if (3 * 128..=budget).contains(&count) && simplify::generate(mesh, &simplify::ERRORS) {
            budget -= count;
        }
    }
}
