//! Rook's own messages (`tracing` events) as lines on the host's output,
//! where the worker collects them for the page's report: a warning says
//! why a mesh, a sound or a rig didn't load. Rook's console writes from a
//! thread of its own, which a tab's single-threaded module doesn't have.

use std::fmt::{Debug, Write as _};
use std::sync::atomic::{AtomicU8, Ordering};

use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};

/// The least severe level shown, as [`rank`] counts it: warnings and up
/// until the page asks for more.
static SHOWN: AtomicU8 = AtomicU8::new(2);

fn rank(level: Level) -> u8 {
    match level {
        Level::ERROR => 1,
        Level::WARN => 2,
        Level::INFO => 3,
        Level::DEBUG => 4,
        Level::TRACE => 5,
    }
}

/// Show events down to `level` (1 errors only, 5 everything).
pub fn show(level: u8) {
    SHOWN.store(level.clamp(1, 5), Ordering::Relaxed);
    // Each callsite keeps the answer `enabled` gave it the first time.
    tracing::callsite::rebuild_interest_cache();
}

/// Start printing events. Call once, first thing in `main`.
pub fn install() {
    tracing::subscriber::set_global_default(Lines)
        .expect("no subscriber was installed before this one");
}

struct Lines;

impl Subscriber for Lines {
    fn enabled(&self, meta: &Metadata<'_>) -> bool {
        rank(*meta.level()) <= SHOWN.load(Ordering::Relaxed)
    }

    // Spans carry nothing the lines show.
    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }
    fn record(&self, _: &Id, _: &Record<'_>) {}
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn enter(&self, _: &Id) {}
    fn exit(&self, _: &Id) {}

    fn event(&self, event: &Event<'_>) {
        let meta = event.metadata();
        let mut line = Line(String::new());
        event.record(&mut line);
        println!("[rook] {} {}:{}", meta.level(), meta.target(), line.0);
    }
}

/// An event's message, then its other fields as `name=value`.
struct Line(String);

impl Visit for Line {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        // A String can't fail to take more text.
        let _ = if field.name() == "message" {
            write!(self.0, " {value:?}")
        } else {
            write!(self.0, " {}={value:?}", field.name())
        };
    }
}
