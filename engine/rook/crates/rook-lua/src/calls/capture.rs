use crate::{CaptureFrame, CaptureRequest, Runtime};

impl Runtime {
    pub fn set_screen_capture(&self, on: bool) {
        self.world_mut().captures.enabled = on;
    }

    pub fn take_capture_requests(&self) -> Vec<CaptureRequest> {
        std::mem::take(&mut self.world_mut().captures.outbox)
    }

    pub fn deliver_capture(&self, request: u64, frame: Option<&CaptureFrame>) {
        self.guarded(|| {
            crate::api::methods::web::capture::deliver(&self.lua, request, frame);
            crate::runtime::threads::drain_deferred(&self.lua);
        });
    }
}
