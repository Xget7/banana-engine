use std::collections::{BTreeMap, VecDeque};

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
}

#[derive(Debug, Default)]
struct Lane {
    allowance: f64,
    waiting: VecDeque<(ToServer, usize)>,
}

#[derive(Debug, Default)]
pub(super) struct Lanes {
    lanes: [Lane; 4],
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

#[derive(Debug, Default)]
pub(super) struct Unheard {
    waiting: BTreeMap<InstanceId, VecDeque<Call>>,
}

impl Unheard {
    pub(super) fn queues(&self, rt: &rook_lua::Runtime, remote: InstanceId, call: &Call) -> bool {
        let reliable = matches!(
            rt.world().dom.class_name(remote),
            "RemoteEvent" | "RemoteFunction"
        );
        reliable
            && (self.waiting.contains_key(&remote) || !rt.is_heard(remote, call.invoke.is_some()))
    }

    pub(super) fn push(&mut self, remote: InstanceId, call: Call) {
        self.waiting.entry(remote).or_default().push_back(call);
    }

    pub(super) fn remotes(&self) -> Vec<InstanceId> {
        self.waiting.keys().copied().collect()
    }

    pub(super) fn next(&mut self, rt: &rook_lua::Runtime, remote: InstanceId) -> Option<Call> {
        let queue = self.waiting.get_mut(&remote)?;
        let heard = (queue.front()).is_some_and(|c| rt.is_heard(remote, c.invoke.is_some()));
        let call = heard.then(|| queue.pop_front()).flatten();
        if queue.is_empty() {
            self.waiting.remove(&remote);
        }
        call
    }

    pub(super) fn remove(&mut self, remote: InstanceId) -> VecDeque<Call> {
        self.waiting.remove(&remote).unwrap_or_default()
    }

    pub(super) fn forget_client(&mut self, index: usize) {
        self.waiting.retain(|_, queue| {
            queue.retain(|call| call.from.is_none_or(|(from, _)| from != index));
            !queue.is_empty()
        });
    }

    pub(super) fn clear(&mut self) {
        self.waiting.clear();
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
