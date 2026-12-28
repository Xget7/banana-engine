use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetworkLimits {
    pub requests_per_second: u32,
    pub message_bytes: usize,
    pub unreliable_bytes: usize,
    pub waiting_messages: usize,
    pub waiting_bytes: usize,
}

impl Default for NetworkLimits {
    fn default() -> Self {
        Self {
            requests_per_second: 500,
            message_bytes: rook_lua::MESSAGE_LIMIT,
            unreliable_bytes: rook_lua::UNRELIABLE_LIMIT,
            waiting_messages: 2048,
            waiting_bytes: 16 << 20,
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct Held {
    messages: usize,
    bytes: usize,
    told: bool,
}

impl Held {
    pub(super) fn take(&mut self, bytes: usize, limits: &NetworkLimits) -> bool {
        let fits = self.messages < limits.waiting_messages
            && self.bytes.saturating_add(bytes) <= limits.waiting_bytes;
        if fits {
            self.messages += 1;
            self.bytes += bytes;
        }
        fits
    }

    pub(super) fn free(&mut self, bytes: usize) {
        self.messages -= 1;
        self.bytes -= bytes;
        if self.messages == 0 {
            self.told = false;
        }
    }

    pub(super) fn tell_once(&mut self) -> bool {
        !std::mem::replace(&mut self.told, true)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Event,
    Invoke,
    Unreliable,
    Action,
    Track,
}

#[derive(Debug, Default)]
struct Lane {
    allowance: f64,
    waiting: VecDeque<(ToServer, usize)>,
}

#[derive(Debug, Default)]
pub(super) struct Lanes {
    lanes: [Lane; 5],
    filled: Option<f64>,
}

impl Lanes {
    pub(super) fn refill(&mut self, now: f64, limits: &NetworkLimits) {
        let rate = f64::from(limits.requests_per_second);
        let more = match self.filled.replace(now) {
            Some(before) => (now - before).max(0.0) * rate,
            None => rate,
        };
        for lane in &mut self.lanes {
            lane.allowance = (lane.allowance + more).min(rate);
        }
    }

    pub(super) fn admits_now(&mut self, kind: Kind) -> bool {
        let lane = &mut self.lanes[kind as usize];
        let now = lane.waiting.is_empty() && lane.allowance >= 1.0;
        if now {
            lane.allowance -= 1.0;
        }
        now
    }

    pub(super) fn wait(&mut self, kind: Kind, message: ToServer, bytes: usize) {
        self.lanes[kind as usize]
            .waiting
            .push_back((message, bytes));
    }

    pub(super) fn next(&mut self) -> Option<(ToServer, usize)> {
        let lane = (self.lanes.iter_mut())
            .find(|lane| lane.allowance >= 1.0 && !lane.waiting.is_empty())?;
        lane.allowance -= 1.0;
        lane.waiting.pop_front()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Call {
    pub(super) from: Option<(usize, InstanceId)>,
    pub(super) invoke: Option<u64>,
    pub(super) args: Vec<NetValue>,
    pub(super) bytes: usize,
}

impl Call {
    pub(super) fn run(&self, rt: &rook_lua::Runtime, remote: InstanceId) {
        let player = self.from.map(|(_, player)| player);
        match self.invoke {
            Some(call) => rt.deliver_invoke(remote, player, call, &self.args),
            None => rt.deliver_event(remote, player, &self.args),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct Unheard(Arc<Mutex<Queue>>);

#[derive(Debug, Default)]
struct Queue {
    waiting: BTreeMap<InstanceId, VecDeque<Call>>,
    connected: Vec<(Option<(usize, InstanceId)>, usize)>,
}

impl rook_lua::QueuedEvents for Queue {
    fn take(&mut self, remote: InstanceId) -> Option<(Option<InstanceId>, Vec<NetValue>)> {
        let queue = self.waiting.get_mut(&remote)?;
        let event = queue.front()?.invoke.is_none();
        let call = event.then(|| queue.pop_front()).flatten()?;
        if queue.is_empty() {
            self.waiting.remove(&remote);
        }
        let player = call.from.map(|(_, player)| player);
        self.connected.push((call.from, call.bytes));
        Some((player, call.args))
    }
}

impl Unheard {
    pub(super) fn share_with(&self, rt: &rook_lua::Runtime) {
        rt.set_queued_events(self.0.clone());
    }

    fn queue(&self) -> MutexGuard<'_, Queue> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn queues(&self, rt: &rook_lua::Runtime, remote: InstanceId, call: &Call) -> bool {
        let reliable = matches!(
            rt.world().dom.class_name(remote),
            "RemoteEvent" | "RemoteFunction"
        );
        let behind = self.queue().waiting.contains_key(&remote);
        reliable && (behind || !rt.is_heard(remote, call.invoke.is_some()))
    }

    pub(super) fn push(&self, remote: InstanceId, call: Call) {
        self.queue()
            .waiting
            .entry(remote)
            .or_default()
            .push_back(call);
    }

    pub(super) fn remotes(&self) -> Vec<InstanceId> {
        self.queue().waiting.keys().copied().collect()
    }

    pub(super) fn next(&self, rt: &rook_lua::Runtime, remote: InstanceId) -> Option<Call> {
        let invoke = (self.queue().waiting.get(&remote))?
            .front()?
            .invoke
            .is_some();
        if !rt.is_heard(remote, invoke) {
            return None;
        }
        let mut queue = self.queue();
        let calls = queue.waiting.get_mut(&remote)?;
        let call = calls.pop_front();
        if calls.is_empty() {
            queue.waiting.remove(&remote);
        }
        call
    }

    pub(super) fn connected(&self) -> Vec<(Option<(usize, InstanceId)>, usize)> {
        std::mem::take(&mut self.queue().connected)
    }

    pub(super) fn remove(&self, remote: InstanceId) -> VecDeque<Call> {
        self.queue().waiting.remove(&remote).unwrap_or_default()
    }

    pub(super) fn forget_client(&self, index: usize) {
        let mut queue = self.queue();
        queue.waiting.retain(|_, calls| {
            calls.retain(|call| call.from.is_none_or(|(from, _)| from != index));
            !calls.is_empty()
        });
        queue
            .connected
            .retain(|(from, _)| from.is_none_or(|(from, _)| from != index));
    }

    pub(super) fn clear(&self) {
        let mut queue = self.queue();
        queue.waiting.clear();
        queue.connected.clear();
    }
}

pub(super) fn is_there(rt: &rook_lua::Runtime, id: InstanceId) -> bool {
    let w = rt.world();
    w.dom.contains(id) && !w.dom.is_destroyed(id)
}

pub(super) fn tell_discarded(rt: &rook_lua::Runtime, remote: InstanceId, invoke: bool) {
    let mut w = rt.world_mut();
    let name = w.dom.full_name(remote);
    let (what, member) = match (invoke, w.is_client) {
        (false, false) => ("event", "OnServerEvent"),
        (false, true) => ("event", "OnClientEvent"),
        (true, false) => ("function", "OnServerInvoke"),
        (true, true) => ("function", "OnClientInvoke"),
    };
    w.push_log(
        rook_lua::MessageType::Error,
        format!(
            "Remote {what} invocation discarded for {name}: too many are waiting, did you forget to implement {member}?"
        ),
    );
}
