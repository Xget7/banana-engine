use std::io::{self, Write};
use std::path::Path;

use rook_platform::Platform;
use rook_platform::clipboard::Clipboard;
use rook_platform::credentials::Credentials;
use rook_platform::files::{Entry, Files};
use rook_platform::network::{Network, Request, Response};
use rook_platform::parallel::Serial;
use rook_platform::threads::Threads;

fn absent(path: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::NotFound,
        format!("no file system: {}", path.display()),
    )
}

/// A tab has no disk: reads find nothing, writes are dropped.
#[derive(Debug)]
struct EmptyFiles;

impl Files for EmptyFiles {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        Err(absent(path))
    }
    fn write(&self, _: &Path, _: &[u8]) -> io::Result<()> {
        Ok(())
    }
    fn create(&self, _: &Path) -> io::Result<Box<dyn Write + Send>> {
        Ok(Box::new(io::sink()))
    }
    fn create_dir_all(&self, _: &Path) -> io::Result<()> {
        Ok(())
    }
    fn list(&self, _: &Path) -> io::Result<Vec<Entry>> {
        Ok(Vec::new())
    }
    fn remove_file(&self, path: &Path) -> io::Result<()> {
        Err(absent(path))
    }
    fn rename(&self, from: &Path, _: &Path) -> io::Result<()> {
        Err(absent(from))
    }
    fn exists(&self, _: &Path) -> bool {
        false
    }
}

/// Refuses every thread and names it, so the run shows what Rook wanted one for.
#[derive(Debug)]
struct NoThreads;

impl Threads for NoThreads {
    fn spawn(&self, name: &str, _: Box<dyn FnOnce() + Send>) -> io::Result<()> {
        println!("[host] thread refused: {name}");
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "this host has no threads",
        ))
    }
}

/// Refuses every request and names it, so the run proves nothing left the machine.
#[derive(Debug)]
struct Offline;

impl Network for Offline {
    fn send(&self, request: &Request<'_>) -> Result<Response, String> {
        println!("[host] request refused: {} {}", request.method, request.url);
        Err("this host is offline".into())
    }
}

#[derive(Debug)]
struct NoClipboard;

impl Clipboard for NoClipboard {
    fn text(&self) -> Option<String> {
        None
    }
    fn set_text(&self, _: &str) {}
}

#[derive(Debug)]
struct NoCredentials;

impl Credentials for NoCredentials {
    fn get(&self, _: &str) -> io::Result<Option<String>> {
        Ok(None)
    }
    fn set(&self, _: &str, _: &str) -> io::Result<()> {
        Ok(())
    }
    fn clear(&self, _: &str) -> io::Result<bool> {
        Ok(false)
    }
}

fn install_host() {
    rook_platform::install(Platform {
        files: Box::new(EmptyFiles),
        workers: Box::new(Serial),
        threads: Box::new(NoThreads),
        network: Box::new(Offline),
        clipboard: Box::new(NoClipboard),
        credentials: Box::new(NoCredentials),
    })
    .expect("no platform was installed before this one");
}
