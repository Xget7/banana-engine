//! Resolving off the engine thread.
//!
//! The engine asks a [`Loader`] for references and collects the results at
//! a fixed point in its frame ([`Loader::poll`]), so disk, network and
//! decoding never hold up a frame and completions reach scripts on the
//! engine thread (docs/design/architecture/content.md). Each loader's fetch threads
//! hand decoding to one process-wide pool ([`set_decode_threads`]), both at
//! below-normal priority and started by the first request. Requests carry a
//! priority that can change while they wait (the player ranks files by
//! distance from the camera); both stages take the most urgent job next.

mod queue;
mod workers;

use workers::*;
pub use workers::{AnimationReader, set_animation_reader, set_decode_threads, set_script_compiler};

use rustc_hash::FxHashMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use queue::Queue;

use crate::decode::audio::Audio;
use crate::decode::image::Image;
use crate::decode::mesh::Mesh;
use crate::{ContentRef, Failure, FailureKind, Fetched, Resolver};

/// Fetch threads per loader. Asset delivery answers in a few hundred
/// milliseconds per request, so a few in flight keep a place with hundreds
/// of assets moving without hammering the service; they wait rather than
/// compute, so they don't come out of the thread budget. As many again
/// start with the first file that needs the network, so files at hand
/// never wait behind it.
const FETCHERS: usize = 4;

/// Jobs queued or running on every loader in the process.
static IN_FLIGHT: AtomicUsize = AtomicUsize::new(0);

// One instance of the simulation per tab. Count after ticket coalescing,
// including work that both starts and finishes between scene packets.
#[cfg(target_os = "emscripten")]
mod progress {
    use super::*;

    pub(super) static REQUESTED: AtomicUsize = AtomicUsize::new(0);
    pub(super) static CANCELLED: AtomicUsize = AtomicUsize::new(0);
    pub(super) static FAILED: AtomicUsize = AtomicUsize::new(0);
    pub(super) static RESOLVE_US: AtomicU64 = AtomicU64::new(0);
    pub(super) static DECODE_US: AtomicU64 = AtomicU64::new(0);

    /// Jobs requested, still pending and failed, followed by elapsed
    /// resolver and decoder time in microseconds and cancellations. Relay
    /// requests are timed separately by the host.
    pub fn load_progress() -> [u64; 6] {
        [
            REQUESTED.load(Ordering::Relaxed) as u64,
            jobs_in_flight() as u64,
            FAILED.load(Ordering::Relaxed) as u64,
            RESOLVE_US.load(Ordering::Relaxed),
            DECODE_US.load(Ordering::Relaxed),
            CANCELLED.load(Ordering::Relaxed) as u64,
        ]
    }
}

#[cfg(target_os = "emscripten")]
pub use progress::load_progress;

static IDLE_SINCE: Mutex<Option<Instant>> = Mutex::new(None);

/// Jobs queued or running on every loader in the process: 0 once
/// everything asked for has been fetched and decoded.
pub(crate) fn jobs_in_flight() -> usize {
    IN_FLIGHT.load(Ordering::Relaxed)
}

/// When every loader in the process last ran out of work, if none has
/// any now (`--bench` times loading by it).
pub fn idle_since() -> Option<Instant> {
    let since = *IDLE_SINCE.lock().expect("idle time");
    since.filter(|_| jobs_in_flight() == 0)
}

fn job_done() {
    if IN_FLIGHT.fetch_sub(1, Ordering::Relaxed) == 1 {
        *IDLE_SINCE.lock().expect("idle time") = Some(Instant::now());
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ticket(pub u64);

type Outcome = Result<Fetched, Failure>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Want {
    /// The bytes as they are.
    Bytes,
    /// A mesh: the worker decodes it into [`Fetched::mesh`]; bytes that
    /// don't decode fail with [`FailureKind::Invalid`], or
    /// [`FailureKind::UnknownVersion`] for a version Rook doesn't read.
    Mesh,
    /// An image as uploaded (what GUI and the sky draw): the worker
    /// decodes it to RGBA8 with mips into [`Fetched::image`], fitted to
    /// 1024 × 1024 (`Image::decode_gui`); bytes that aren't an image fail
    /// with [`FailureKind::Invalid`].
    Image,
    /// An image for a surface in the world (decals, textures, meshes,
    /// effects), as Roblox's client fetches those: its transcode for
    /// textures down to the levels from `1 << n` pixels across (or the
    /// largest it has), at first only `0` (its smallest pack), and larger
    /// as it grows on screen; where there is no transcode, as uploaded.
    /// Decoded into [`Fetched::image`] like [`Want::Image`], in blocks.
    Texture(u8),
    ColorMap,
    /// A sound: the worker decodes it to 16-bit PCM into
    /// [`Fetched::audio`] and frees the file, leaving [`Fetched::bytes`]
    /// empty; bytes that aren't a WAV, Ogg or MP3 sound fail with
    /// [`FailureKind::Invalid`].
    Audio,
    /// A model file (what `require(assetId)` and `InsertService:LoadAsset`
    /// put in): the worker reads it into [`Fetched::model`]; bytes that
    /// aren't a place or model file fail with [`FailureKind::Invalid`].
    Model,
    /// An animation asset: the worker reads its first KeyframeSequence into
    /// what [`set_animation_reader`]'s function makes of the file, leaving
    /// that in [`Fetched::bytes`]; a file without one fails with
    /// [`FailureKind::Invalid`].
    Animation,
}

impl Want {
    /// A texture at its full size, every pack at once: for what Rook
    /// doesn't size on screen (effects, adornments).
    pub const WHOLE_TEXTURE: Want = Want::Texture(u8::MAX);

    /// What a content property must hold: a mesh for the `MeshId` of a
    /// mesh class or MeshPart (`mesh_owner`; files store it as
    /// `MeshContent`, some old MeshParts as `MeshID`) and for a union's
    /// `AssetId` (also `mesh_owner`; files save it as `AssetId`, Rook reads it as `Content`), an image for the image properties
    /// (textures, images, sky faces, the sun and moon), a sound for
    /// Sound's `SoundId` (files store it as `AudioContent`), and anything
    /// for the rest (animations, scripts).
    pub fn for_property(name: &str, mesh_owner: bool) -> Self {
        if mesh_owner
            && matches!(
                name,
                "MeshContent" | "MeshId" | "MeshID" | "Content" | "AssetId"
            )
        {
            Self::Mesh
        } else if matches!(name, "SoundId" | "AudioContent") {
            Self::Audio
        } else if ["Texture", "Image", "ColorMap", "Skybox", "Sun", "Moon"]
            .iter()
            .any(|k| name.contains(k))
        {
            Self::Image
        } else {
            Self::Bytes
        }
    }
}

type Job = (ContentRef, Want);

#[cfg(any(test, target_os = "emscripten"))]
mod budget;
#[cfg(target_os = "emscripten")]
pub fn begin_load_frame(micros: u32) {
    budget::begin_load_frame(micros);
}

/// Optional host decode service. The loader owns the file until a poll
/// has filled it. A declined or failed job runs on the local path.
#[cfg(target_os = "emscripten")]
pub struct AsyncDecoder {
    /// Pending means the pool is full. Retain the resolved file for retry.
    pub start: fn(Want, &Fetched) -> std::task::Poll<Option<u32>>,
    pub poll: fn(u32, Want, &mut Fetched) -> std::task::Poll<bool>,
    pub cancel: fn(u32),
}

#[cfg(target_os = "emscripten")]
static DECODER: OnceLock<AsyncDecoder> = OnceLock::new();

#[cfg(target_os = "emscripten")]
pub fn set_async_decoder(decoder: AsyncDecoder) {
    let _ = DECODER.set(decoder);
}

#[derive(Debug)]
pub struct Loader {
    resolver: Arc<Resolver>,
    workers: Option<Workers>,
    #[cfg(target_os = "emscripten")]
    local: Queue<Job, ()>,
    #[cfg(target_os = "emscripten")]
    decoding: Vec<(Option<u32>, Job, Fetched)>,
    next: u64,
    /// Tickets waiting on each reference in flight (one resolution serves
    /// them all).
    waiting: FxHashMap<Job, Vec<Ticket>>,
}

impl Loader {
    pub fn new(resolver: Arc<Resolver>) -> Self {
        Self {
            resolver,
            workers: None,
            #[cfg(target_os = "emscripten")]
            local: Queue::new(),
            #[cfg(target_os = "emscripten")]
            decoding: Vec::new(),
            next: 0,
            waiting: FxHashMap::default(),
        }
    }

    pub fn resolver(&self) -> &Arc<Resolver> {
        &self.resolver
    }

    /// Queue a reference for its bytes; the result comes from
    /// [`poll`](Self::poll).
    pub fn request(&mut self, r: ContentRef) -> Ticket {
        self.request_as(r, Want::Bytes)
    }

    /// Queue a reference, asking for `want`, ahead of anything with a
    /// priority.
    pub fn request_as(&mut self, r: ContentRef, want: Want) -> Ticket {
        self.request_at(r, want, 0.0)
    }

    /// Queue a reference, asking for `want`, behind requests of a lower
    /// `priority` (a reference already in flight keeps its own).
    pub fn request_at(&mut self, r: ContentRef, want: Want, priority: f32) -> Ticket {
        self.next += 1;
        let ticket = Ticket(self.next);
        let job = (r, want);
        if let Some(tickets) = self.waiting.get_mut(&job) {
            tickets.push(ticket);
            return ticket;
        }
        self.waiting.insert(job.clone(), vec![ticket]);
        IN_FLIGHT.fetch_add(1, Ordering::Relaxed);
        #[cfg(target_os = "emscripten")]
        {
            progress::REQUESTED.fetch_add(1, Ordering::Relaxed);
            self.local.push(job, (), priority);
            return ticket;
        }
        #[cfg(not(target_os = "emscripten"))]
        {
            let workers = self
                .workers
                .get_or_insert_with(|| spawn_fetchers(&self.resolver));
            workers.jobs.push(job, (), priority);
            ticket
        }
    }

    /// Change the priority of a request not picked up yet; nothing once a
    /// worker has it.
    pub fn set_priority(&self, r: ContentRef, want: Want, priority: f32) {
        #[cfg(target_os = "emscripten")]
        self.local.set_priority(&(r.clone(), want), priority);
        if let Some(workers) = &self.workers {
            workers.set_priority(&(r, want), priority);
        }
    }

    /// Requests not delivered yet (`ContentProvider.RequestQueueSize`).
    pub fn queue_size(&self) -> usize {
        self.waiting.values().map(Vec::len).sum()
    }

    /// Results finished since the last call, without waiting.
    pub fn poll(&mut self) -> Vec<(Ticket, Outcome)> {
        let mut out = Vec::new();
        #[cfg(target_os = "emscripten")]
        budget::poll(|slice| self.work(&mut out, Some(slice)));
        let Some(workers) = &self.workers else {
            return out;
        };
        while let Ok((job, outcome)) = workers.done.try_recv() {
            for ticket in self.waiting.remove(&job).unwrap_or_default() {
                out.push((ticket, outcome.clone()));
            }
        }
        out.sort_by_key(|(t, _)| *t);
        out
    }

    /// A host without threads does the jobs here, on the thread that
    /// asks, the most urgent first.
    ///
    /// Without `wait`, as a frame calls it, a job's web requests don't
    /// block: one whose answer isn't here yet is started, the job goes
    /// back in the queue and a later call finds the answer. That starts
    /// up to [`AHEAD`] jobs' requests at once, and the frame goes on
    /// while they arrive. Check the remaining frame budget between jobs.
    ///
    /// With `wait`, every job is done before it returns, each request
    /// blocking.
    #[cfg(target_os = "emscripten")]
    fn work(&mut self, out: &mut Vec<(Ticket, Outcome)>, slice: Option<std::time::Duration>) {
        /// Jobs a call may leave waiting for an answer.
        const AHEAD: usize = 16;
        use std::task::Poll;
        let began = Instant::now();
        let wait = slice.is_none();
        let expired = || slice.is_some_and(|limit| began.elapsed() >= limit);
        // Collect ready results even if a different worker is still busy.
        // A synchronous wait cannot process host messages, so reclaim
        // outstanding jobs and decode from their retained input instead.
        if let Some(service) = DECODER.get() {
            let mut i = 0;
            while i < self.decoding.len() {
                let (id, job, file) = &mut self.decoding[i];
                let started = Instant::now();
                let result = match *id {
                    Some(handle) if wait => {
                        (service.cancel)(handle);
                        Poll::Ready(false)
                    }
                    Some(handle) => (service.poll)(handle, job.1, file),
                    None if wait => Poll::Ready(false),
                    None => match (service.start)(job.1, file) {
                        Poll::Ready(None) => Poll::Ready(false),
                        Poll::Ready(Some(handle)) => {
                            *id = Some(handle);
                            Poll::Pending
                        }
                        Poll::Pending => Poll::Pending,
                    },
                };
                let Poll::Ready(applied) = result else {
                    if expired() {
                        return;
                    }
                    i += 1;
                    continue;
                };
                let (_, job, file) = self.decoding.remove(i);
                let outcome = if applied {
                    if let (Some(model), Some(compile)) = (&file.model, SCRIPT_COMPILER.get()) {
                        model.script_sources().for_each(compile);
                    }
                    Ok(file)
                } else {
                    decode(job.1, file)
                };
                progress::DECODE_US
                    .fetch_add(started.elapsed().as_micros() as u64, Ordering::Relaxed);
                self.deliver(out, job, outcome);
                if expired() {
                    return;
                }
            }
        }
        let mut unanswered = Vec::new();
        // Bound resolved files retained while the decoder pool is full.
        while self.decoding.len() < AHEAD
            && !expired()
            && let Some((job, (), priority)) = self.local.try_pop()
        {
            let resolving = Instant::now();
            let (fetched, waiting) = if wait {
                (self.resolver.resolve_as(&job.0, job.1), false)
            } else {
                crate::resolver::without_blocking(|| self.resolver.resolve_as(&job.0, job.1))
            };
            progress::RESOLVE_US
                .fetch_add(resolving.elapsed().as_micros() as u64, Ordering::Relaxed);
            if waiting {
                unanswered.push((job, priority));
                if unanswered.len() == AHEAD {
                    break;
                }
                continue;
            }
            if !wait
                && let Ok(file) = &fetched
                && needs_decoding(job.1, file)
                && let Some(service) = DECODER.get()
            {
                match (service.start)(job.1, file) {
                    Poll::Ready(None) => {}
                    result => {
                        let id = match result {
                            Poll::Ready(id) => id,
                            Poll::Pending => None,
                        };
                        self.decoding.push((id, job, file.clone()));
                        continue;
                    }
                }
            }
            let outcome = fetched.and_then(|file| {
                if needs_decoding(job.1, &file) {
                    let decoding = Instant::now();
                    let decoded = decode(job.1, file);
                    progress::DECODE_US
                        .fetch_add(decoding.elapsed().as_micros() as u64, Ordering::Relaxed);
                    decoded
                } else {
                    Ok(file)
                }
            });
            self.deliver(out, job, outcome);
        }
        for (job, priority) in unanswered {
            self.local.push(job, (), priority);
        }
    }

    #[cfg(target_os = "emscripten")]
    fn deliver(&mut self, out: &mut Vec<(Ticket, Outcome)>, job: Job, outcome: Outcome) {
        let outcome = outcome.map(|file| match (file.material, &file.image) {
            (Some((id, map)), Some(image)) => file.material_image(id, map, image.clone()),
            _ => file,
        });
        if outcome.is_err() {
            progress::FAILED.fetch_add(1, Ordering::Relaxed);
        }
        job_done();
        for ticket in self.waiting.remove(&job).unwrap_or_default() {
            out.push((ticket, outcome.clone()));
        }
    }

    /// Wait for every request in flight (tools and tests).
    pub fn wait_all(&mut self) -> Vec<(Ticket, Outcome)> {
        let mut out = Vec::new();
        #[cfg(target_os = "emscripten")]
        self.work(&mut out, None);
        #[cfg(not(target_os = "emscripten"))]
        while !self.waiting.is_empty() {
            let Some(workers) = &self.workers else { break };
            let Ok((job, outcome)) = workers.done.recv() else {
                break;
            };
            for ticket in self.waiting.remove(&job).unwrap_or_default() {
                out.push((ticket, outcome.clone()));
            }
        }
        out.sort_by_key(|(t, _)| *t);
        out
    }
}

// A game can remove an owner before its outstanding tickets are
// delivered. Its local queue will never be polled again.
#[cfg(target_os = "emscripten")]
impl Drop for Loader {
    fn drop(&mut self) {
        if let Some(service) = DECODER.get() {
            for (id, _, _) in self.decoding.drain(..) {
                if let Some(id) = id {
                    (service.cancel)(id);
                }
            }
        }
        progress::CANCELLED.fetch_add(self.waiting.len(), Ordering::Relaxed);
        for _ in 0..self.waiting.len() {
            job_done();
        }
    }
}

#[cfg(test)]
#[expect(
    clippy::disallowed_methods,
    reason = "tests set up files on the machine running them"
)]
mod tests;
