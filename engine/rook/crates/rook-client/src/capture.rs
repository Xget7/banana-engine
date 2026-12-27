use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use rook_lua::Runtime;
use rook_lua_services::{CaptureFrame, CaptureRequest, ServicesRuntime};
use rook_render::{Camera, Renderer};

type Screen = Arc<[Arc<[rook_types::GuiQuad]>]>;

pub(crate) type Job = Box<dyn FnOnce(&mut Renderer, &Camera) + Send>;

struct Frames {
    bare: Option<CaptureFrame>,
    with_screen_gui: Option<CaptureFrame>,
}

#[derive(Default)]
pub(crate) struct Captures {
    waiting: Option<(Vec<CaptureRequest>, Receiver<Frames>)>,
}

impl Captures {
    pub(crate) fn job(&mut self, runtime: &Runtime, width: u32, height: u32) -> Option<Job> {
        if self.waiting.is_some() {
            return None;
        }
        let requests = runtime.take_capture_requests();
        if requests.is_empty() {
            return None;
        }
        let bare = requests.iter().any(|r| !r.screen_gui);
        let with_screen_gui = requests.iter().any(|r| r.screen_gui);
        let screen = {
            let mut world = runtime.world_mut();
            let world = &mut *world;
            world.gui.draw(&world.dom)
        };
        let (sender, receiver) = channel();
        self.waiting = Some((requests, receiver));
        Some(Box::new(move |renderer, camera| {
            renderer.set_cursor(None);
            let mut read = || read(renderer, width, height, camera);
            let with_screen_gui = with_screen_gui.then(&mut read).flatten();
            let bare = bare
                .then(|| {
                    renderer.set_gui(Some(&Screen::from([])), None);
                    let frame = self::read(renderer, width, height, camera);
                    renderer.set_gui(Some(&screen), None);
                    frame
                })
                .flatten();
            let _ = sender.send(Frames {
                bare,
                with_screen_gui,
            });
        }))
    }

    pub(crate) fn deliver(&mut self, runtime: &Runtime) {
        let Some((_, receiver)) = &self.waiting else {
            return;
        };
        let frames = match receiver.try_recv() {
            Ok(frames) => Some(frames),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => None,
        };
        for request in self.waiting.take().into_iter().flat_map(|w| w.0) {
            let frame = frames.as_ref().and_then(|frames| {
                if request.screen_gui {
                    frames.with_screen_gui.as_ref()
                } else {
                    frames.bare.as_ref()
                }
            });
            runtime.deliver_capture(request.id, frame);
        }
    }
}

fn read(renderer: &mut Renderer, width: u32, height: u32, camera: &Camera) -> Option<CaptureFrame> {
    if !CaptureFrame::fits(width, height) {
        return None;
    }
    match renderer.render_to_image(width, height, camera) {
        Ok(pixels) => Some(CaptureFrame {
            width,
            height,
            pixels,
        }),
        Err(error) => {
            tracing::warn!("reading a screenshot back failed: {error}");
            None
        }
    }
}

#[cfg(test)]
mod tests;
