//! How long the GPU takes over each frame, read without waiting for it
//! ([`Renderer::adapt_render_scale`]). A frame measured writes a
//! timestamp as its first commands start and another as its tone pass
//! ends. Once the GPU is done with the frame they're copied to a buffer
//! of the frame's own, which maps when the copy is done, so each frame's
//! time is read a few frames later.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// Frames measured at once: a frame isn't measured while all are out.
const SLOTS: u32 = 4;

/// Where a slot's pair of timestamps is resolved to: a resolve's offset
/// must be a multiple of this.
const STRIDE: u64 = wgpu::QUERY_RESOLVE_BUFFER_ALIGNMENT;

/// The frame's first pass does nothing but this, as a pass without work
/// may write no timestamp (Metal's don't).
const START: &str = "@compute @workgroup_size(1) fn start() {}";

/// What a slot's map came to, set by its callback.
const WAITING: u8 = 0;
const MAPPED: u8 = 1;
const FAILED: u8 = 2;

#[derive(Debug)]
struct Slot {
    readback: wgpu::Buffer,
    /// Set once the GPU is done with the frame that wrote the slot.
    done: Arc<AtomicBool>,
    /// Whether the slot's timestamps have been copied out and the
    /// readback asked to map.
    copied: bool,
    map: Arc<AtomicU8>,
}

#[derive(Debug)]
pub(crate) struct FrameClock {
    start: wgpu::ComputePipeline,
    queries: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    slots: Vec<Slot>,
    /// The slot the frame being recorded writes, if it's measured.
    recording: Option<u32>,
    /// The slots of frames submitted and not yet read, oldest first.
    out: VecDeque<u32>,
    /// The slot the next frame measured writes.
    next: u32,
    /// Nanoseconds a tick.
    period: f64,
    /// When the last frame read ended, in ticks.
    last_end: Option<u64>,
}

impl FrameClock {
    /// A clock for `device`, if it has timestamps.
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rook frame start"),
            source: wgpu::ShaderSource::Wgsl(START.into()),
        });
        let start = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("rook frame start"),
            layout: None,
            module: &module,
            entry_point: Some("start"),
            compilation_options: Default::default(),
            cache: None,
        });
        let slots = (0..SLOTS)
            .map(|_| Slot {
                readback: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("rook frame time readback"),
                    size: 2 * wgpu::QUERY_SIZE as u64,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                }),
                done: Arc::new(AtomicBool::new(false)),
                copied: false,
                map: Arc::new(AtomicU8::new(WAITING)),
            })
            .collect();
        Some(Self {
            start,
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("rook frame times"),
                ty: wgpu::QueryType::Timestamp,
                count: 2 * SLOTS,
            }),
            resolved: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("rook frame times"),
                size: u64::from(SLOTS) * STRIDE,
                usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }),
            slots,
            recording: None,
            out: VecDeque::new(),
            next: 0,
            period: f64::from(queue.get_timestamp_period()),
            last_end: None,
        })
    }

    /// Start measuring the frame `encoder` records, if a slot is free:
    /// its first timestamp, written by a pass of its own so it comes
    /// before any other of the frame's commands.
    pub(crate) fn begin(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if self.out.len() as u32 == SLOTS {
            return;
        }
        let slot = self.next;
        self.next = (slot + 1) % SLOTS;
        self.recording = Some(slot);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("rook frame start"),
            timestamp_writes: Some(wgpu::ComputePassTimestampWrites {
                query_set: &self.queries,
                beginning_of_pass_write_index: Some(2 * slot),
                end_of_pass_write_index: None,
            }),
        });
        pass.set_pipeline(&self.start);
        pass.dispatch_workgroups(1, 1, 1);
    }

    /// The tone pass's timestamp, as it ends, for a frame measured.
    pub(crate) fn end_writes(&self) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        let slot = self.recording?;
        Some(wgpu::RenderPassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: None,
            end_of_pass_write_index: Some(2 * slot + 1),
        })
    }

    /// The measured frame's encoder has gone to `queue`: wait for the GPU
    /// to be done with it.
    pub(crate) fn submitted(&mut self, queue: &wgpu::Queue) {
        let Some(slot) = self.recording.take() else {
            return;
        };
        let Slot { done, copied, .. } = &mut self.slots[slot as usize];
        done.store(false, Ordering::Release);
        *copied = false;
        let done = done.clone();
        queue.on_submitted_work_done(move || done.store(true, Ordering::Release));
        self.out.push_back(slot);
    }

    /// The frames read since the last call, in the order they were
    /// drawn, each in milliseconds: from its first command, or the end of
    /// the frame before where that ran on past it (the GPU starts on a
    /// frame before the last is done), to its tone pass's end.
    pub(crate) fn finished(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<f32> {
        // Natively the callbacks run from a poll; on the web, from the
        // page's event loop.
        let _ = device.poll(wgpu::PollType::Poll);
        self.copy_done(device, queue);
        let mut times = Vec::new();
        while let Some(&slot) = self.out.front() {
            let Slot {
                readback,
                copied,
                map,
                ..
            } = &self.slots[slot as usize];
            if !copied {
                break;
            }
            let ticks = match map.load(Ordering::Acquire) {
                WAITING => break,
                MAPPED => {
                    let ticks = readback.slice(..).get_mapped_range().ok().map(|bytes| {
                        let tick = |i: usize| {
                            let mut b = [0; 8];
                            b.copy_from_slice(&bytes[i * 8..i * 8 + 8]);
                            u64::from_le_bytes(b)
                        };
                        (tick(0), tick(1))
                    });
                    readback.unmap();
                    ticks
                }
                _ => None,
            };
            self.out.pop_front();
            if let Some((begin, end)) = ticks {
                times.extend(self.span(begin, end));
            }
        }
        times
    }

    /// Copy out the timestamps of the frames the GPU is done with, and
    /// map them. Not in the frame's own commands: a pass's last timestamp
    /// can land after the commands that follow it have run (Metal's do).
    fn copy_done(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let ready: Vec<u32> = (self.out.iter().copied())
            .filter(|&s| {
                let slot = &self.slots[s as usize];
                !slot.copied && slot.done.load(Ordering::Acquire)
            })
            .collect();
        if ready.is_empty() {
            return;
        }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("rook frame times"),
        });
        for &slot in &ready {
            let at = u64::from(slot) * STRIDE;
            encoder.resolve_query_set(&self.queries, 2 * slot..2 * slot + 2, &self.resolved, at);
            let readback = &self.slots[slot as usize].readback;
            encoder.copy_buffer_to_buffer(&self.resolved, at, readback, 0, readback.size());
        }
        queue.submit([encoder.finish()]);
        for slot in ready {
            let Slot {
                readback,
                copied,
                map,
                ..
            } = &mut self.slots[slot as usize];
            *copied = true;
            map.store(WAITING, Ordering::Release);
            let map = map.clone();
            readback.map_async(wgpu::MapMode::Read, .., move |result| {
                map.store(
                    if result.is_ok() { MAPPED } else { FAILED },
                    Ordering::Release,
                );
            });
        }
    }

    /// A frame's time from its timestamps, chained to the frame before.
    fn span(&mut self, begin: u64, end: u64) -> Option<f32> {
        if begin == 0 || end <= begin {
            return None;
        }
        // A clock that went back (a GPU that reset it) starts the chain
        // again.
        let start = match self.last_end {
            Some(last) if last <= end => begin.max(last),
            _ => begin,
        };
        self.last_end = Some(end);
        Some(((end - start) as f64 * self.period / 1e6) as f32)
    }
}
