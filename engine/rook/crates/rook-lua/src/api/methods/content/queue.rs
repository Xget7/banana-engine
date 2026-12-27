use mlua::Thread;
use rook_content::{ContentRef, Want};
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Debug, Default)]
pub struct ContentQueue {
    pub(crate) outbox: Vec<(u64, ContentRef, Want)>,
    meshes: FxHashMap<u64, String>,
    lost_meshes: FxHashSet<String>,
    mesh_waiting: Vec<(Thread, Vec<String>)>,
    next: u64,
}

impl ContentQueue {
    pub fn id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    pub fn ask(&mut self, r: ContentRef, want: Want) -> u64 {
        let request = self.id();
        self.outbox.push((request, r, want));
        request
    }

    pub(crate) fn lost_mesh(&self, uri: &str) -> bool {
        self.lost_meshes.contains(uri)
    }

    pub fn wait_for_meshes(&mut self, thread: Thread, missing: Vec<(String, ContentRef)>) {
        let mut uris = Vec::new();
        for (uri, r) in missing {
            if !self.meshes.values().any(|asked| *asked == uri) {
                let request = self.ask(r, Want::Mesh);
                self.meshes.insert(request, uri.clone());
            }
            uris.push(uri);
        }
        self.mesh_waiting.push((thread, uris));
    }

    pub(crate) fn mesh_request(&self, request: u64) -> Option<&str> {
        self.meshes.get(&request).map(String::as_str)
    }

    pub(crate) fn mesh_arrived(&mut self, request: u64, kept: bool) -> Vec<Thread> {
        let Some(uri) = self.meshes.remove(&request) else {
            return Vec::new();
        };
        if !kept {
            self.lost_meshes.insert(uri);
        }
        let asked = &self.meshes;
        let (ready, waiting) = std::mem::take(&mut self.mesh_waiting)
            .into_iter()
            .partition::<Vec<_>, _>(|(_, uris)| {
                !uris.iter().any(|uri| asked.values().any(|a| a == uri))
            });
        self.mesh_waiting = waiting;
        ready.into_iter().map(|(thread, _)| thread).collect()
    }
}
