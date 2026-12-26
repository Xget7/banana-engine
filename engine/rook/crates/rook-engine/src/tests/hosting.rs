use std::path::{Path, PathBuf};

use super::*;
use crate::session::host::CloseReason;

mod bounds;
mod hostile;
mod isolation;
mod places;
mod saving;
mod scale;
mod shutdown;
mod waiting;

struct TempFolder(PathBuf);

impl TempFolder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir()
            .join("rook-hosting-tests")
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn options(&self) -> Options {
        Options {
            data_stores: Some(self.0.clone()),
            ..Options::default()
        }
    }
}

impl std::ops::Deref for TempFolder {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn ran(options: &Options, source: &str) -> (Server, Vec<String>) {
    let server = Server::new(options).unwrap();
    server.run_extra_script(source).unwrap();
    let said = lines(&server);
    (server, said)
}
