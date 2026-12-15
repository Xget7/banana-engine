//! Reuse the surviving contiguous slots while a view and batch are unchanged.
//! LOD decisions, material bindings and GUI cuts still happen every frame.

use super::{OpaqueView, Range, Receivers, cull};
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq)]
struct View {
    planes: cull::Frustum,
    margin: f32,
    receivers: Option<Receivers>,
    screen: Option<cull::Footprint>,
}

#[derive(Default, Debug)]
struct Spans {
    view: Option<View>,
    ranges: Vec<Range<u32>>,
}

#[derive(Default, Debug)]
pub(crate) struct Selection(Mutex<[Spans; 2]>);

impl Selection {
    pub(crate) fn invalidate(&mut self) {
        for pass in self.0.get_mut().unwrap() {
            pass.view = None;
        }
    }
}

impl OpaqueView<'_> {
    pub(crate) fn selected(
        &self,
        k: usize,
        screen: Option<cull::Footprint>,
        mut emit: impl FnMut(Range<u32>),
    ) {
        let batch = &self.batches.list[self.batches.order[k]];
        let key = View {
            planes: *self.view,
            receivers: self.receivers,
            margin: self.margin,
            screen,
        };
        let mut selections = batch.selection.0.lock().unwrap();
        let pass = &mut selections[usize::from(self.receivers.is_some())];
        if pass.view != Some(key) {
            pass.ranges.clear();
            for run in self.runs(k) {
                let spans = cull::visible_spans(run, |at| {
                    let slot = &batch.prepared[(at - batch.region.start) as usize];
                    !screen.is_some_and(|p| p.tiny(slot.bounds)) && self.keeps(slot)
                });
                pass.ranges.extend(spans);
            }
            pass.view = Some(key);
        }
        for range in &pass.ranges {
            emit(range.clone());
        }
    }
}
