use std::io;
use std::path::Path;

use rook_dom::InstanceId;

use crate::Runtime;
use crate::api::methods::content::preload;
use crate::api::methods::web::capture::{self, CaptureFrame, CaptureRequest};
use crate::api::methods::web::data_stores;
use crate::services_area::SERVICES;

pub trait ServicesRuntime {
    fn set_screen_capture(&self, on: bool);
    fn take_capture_requests(&self) -> Vec<CaptureRequest>;
    fn deliver_capture(&self, request: u64, frame: Option<&CaptureFrame>);
    fn take_content_answers(&self) -> Vec<(u64, bool)>;
    fn deliver_content(&self, results: &[(u64, bool)]);
    fn keep_data_stores(&self, dir: &Path) -> io::Result<()>;
    fn leave_text_channels(&self, player: InstanceId);
}

impl ServicesRuntime for Runtime {
    fn set_screen_capture(&self, on: bool) {
        self.world_mut().area[SERVICES].captures.enable(on);
    }

    fn take_capture_requests(&self) -> Vec<CaptureRequest> {
        std::mem::take(&mut self.world_mut().area[SERVICES].captures.outbox)
    }

    fn deliver_capture(&self, request: u64, frame: Option<&CaptureFrame>) {
        self.guarded(|| {
            capture::deliver(self.lua(), request, frame);
            crate::runtime::threads::drain_deferred(self.lua());
        });
    }

    fn take_content_answers(&self) -> Vec<(u64, bool)> {
        std::mem::take(&mut self.world_mut().area[SERVICES].content.answered)
    }

    fn deliver_content(&self, results: &[(u64, bool)]) {
        if results.is_empty() {
            return;
        }
        self.guarded(|| {
            preload::deliver(self.lua(), results);
            crate::runtime::threads::drain_deferred(self.lua());
        });
    }

    fn keep_data_stores(&self, dir: &Path) -> io::Result<()> {
        data_stores::keep(self.lua(), dir)
    }

    fn leave_text_channels(&self, player: InstanceId) {
        let left: Vec<InstanceId> = {
            let w = self.world();
            let dom = &w.dom;
            let Some(user) = dom.number_property(player, "UserId") else {
                return;
            };
            let is_user = |id: InstanceId| dom.number_property(id, "UserId") == Some(user);
            let still_here = (dom.find_service("Players"))
                .is_some_and(|players| dom.children(players).iter().any(|&id| is_user(id)));
            if still_here {
                return;
            }
            let Some(chat) = dom.find_service("TextChatService") else {
                return;
            };
            (dom.descendants(chat).into_iter())
                .filter(|&id| dom.is_a(id, "TextSource") && is_user(id))
                .collect()
        };
        for source in left {
            self.destroy(source);
        }
    }
}
