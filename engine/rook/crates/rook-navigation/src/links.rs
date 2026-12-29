use std::cmp::Ordering;
use std::sync::{Arc, LazyLock};

use glam::{Vec3, Vec3Swizzles};
use rook_dom::{Dom, InstanceId};
use rook_physics::in_workspace_world;
use rook_reflection::{ClassId, database};
use rook_types::{CFrame, Vector3};

use super::geometry::NavSnapshot;
use super::islands::Islands;
use super::mesh::Crossing as Toll;
use super::search::{MAX_WAYPOINTS, Route};
use super::{Action, Agent};

const CLASS: &str = "PathfindingLink";
const MAX_LEGS: usize = 256;
const STRAIGHT: f32 = 1.0 - 1e-6;
const USE_COST: f32 = 0.01;
pub(super) const END_SLACK: f32 = 0.01;
const SNAP_REACH: f32 = 66.0;
const END_BESIDE: f32 = 0.5;
const END_ABOVE: f32 = 1.0;

#[derive(Clone, Debug)]
pub(super) struct Link {
    ends: [Vec3; 2],
    returns: bool,
    label: Arc<str>,
}

fn class() -> ClassId {
    static ID: LazyLock<ClassId> =
        LazyLock::new(|| database().class_by_name(CLASS).expect("PathfindingLink").id);
    *ID
}

pub(super) fn track(dom: &mut Dom) {
    dom.track_class(class());
}

pub(super) fn capture(dom: &Dom) -> Vec<Link> {
    let Some(workspace) = dom.find_service("Workspace") else {
        return Vec::new();
    };
    let mut found: Vec<Link> = dom
        .each_of(class())
        .filter(|&id| in_workspace_world(dom, workspace, id))
        .filter_map(|id| {
            let end = |name| position(dom, workspace, dom.ref_property(id, name)?);
            Some(Link {
                ends: [end("Attachment0")?, end("Attachment1")?],
                returns: dom.bool_property(id, "IsBidirectional") != Some(false),
                label: dom.string_property(id, "Label").unwrap_or_default().into(),
            })
        })
        .collect();
    found.sort_by(Link::order);
    found
}

fn position(dom: &Dom, workspace: InstanceId, attachment: InstanceId) -> Option<Vec3> {
    let frame = |id| {
        dom.cframe_property(id, "CFrame")
            .unwrap_or(CFrame::IDENTITY)
    };
    let mut at = Vector3(frame(attachment).position);
    let mut parent = dom.parent(attachment)?;
    while !dom.is_a(parent, "BasePart") {
        if !dom.is_a(parent, "Attachment") {
            return None;
        }
        at = frame(parent).point_to_world_space(at);
        parent = dom.parent(parent)?;
    }
    let at = frame(parent).point_to_world_space(at).0;
    (at.is_finite() && in_workspace_world(dom, workspace, parent)).then_some(at)
}

impl Link {
    fn order(&self, other: &Self) -> Ordering {
        let places = |link: &Self| link.ends.map(|end| end.to_array());
        (places(self).into_iter().flatten())
            .zip(places(other).into_iter().flatten())
            .map(|(a, b)| a.total_cmp(&b))
            .find(|order| order.is_ne())
            .unwrap_or_else(|| self.label.cmp(&other.label))
            .then_with(|| self.returns.cmp(&other.returns))
    }

    pub(super) fn ends(&self) -> [Vec3; 2] {
        self.ends
    }

    pub(super) fn label(&self) -> &Arc<str> {
        &self.label
    }
}

struct Crossing {
    link: usize,
    from: Vec3,
    to: Vec3,
    rate: f32,
    toll: f32,
    twin: Option<usize>,
    closed: bool,
    ahead: Vec<Goal>,
}

struct Stop {
    at: Vec3,
    paid: f32,
    facing: Option<Vec3>,
    came: Option<(usize, usize, Route)>,
}

impl Stop {
    fn first(at: Vec3) -> Self {
        Self {
            at,
            paid: 0.0,
            facing: None,
            came: None,
        }
    }

    fn past(crossing: &Crossing, paid: f32, came: (usize, usize, Route)) -> Self {
        Self {
            at: crossing.to,
            paid,
            facing: Some(crossing.from),
            came: Some(came),
        }
    }
}

#[derive(Clone, Copy)]
enum Goal {
    Finish,
    Crossing(usize),
}

struct Candidate {
    total: f32,
    stop: usize,
    goal: Goal,
    leg: Option<(Route, f32)>,
}

struct Router<'a, F> {
    snapshot: &'a NavSnapshot,
    agent: &'a Agent,
    finish: Vec3,
    least: f32,
    crossings: Vec<Crossing>,
    stops: Vec<Stop>,
    open: Vec<Candidate>,
    walk: F,
}

pub(super) fn find_route(
    snapshot: &NavSnapshot,
    start: Vec3,
    finish: Vec3,
    agent: &Agent,
    choose: impl Fn(&[Toll]) -> Option<Vec<usize>>,
    walk: impl Fn(Vec3, Option<Vec3>, Vec3) -> Option<Route>,
) -> Option<Route> {
    let mut crossings = Vec::new();
    for (link, known) in snapshot.links().iter().enumerate() {
        let [from, to] = known.ends;
        let rate = agent.rate(&known.label);
        let toll = from.distance(to) * rate + USE_COST;
        if !toll.is_finite() || !known.ends.iter().all(|&end| stands(snapshot, end)) {
            continue;
        }
        let ways = if known.returns { 2 } else { 1 };
        let index = crossings.len();
        for way in 0..ways {
            let (from, to) = if way == 0 { (from, to) } else { (to, from) };
            crossings.push(Crossing {
                link,
                from,
                to,
                rate,
                toll,
                twin: known.returns.then_some(index + 1 - way),
                closed: false,
                ahead: Vec::new(),
            });
        }
    }
    let first = survey(snapshot, start, finish, agent, &mut crossings);
    let within = onward(&first, &crossings);
    let tolls: Vec<Toll> = within
        .iter()
        .map(|&index| Toll {
            ends: [crossings[index].from, crossings[index].to],
            rate: crossings[index].rate,
        })
        .collect();
    let chosen = choose(&tolls);
    let mut router = Router {
        snapshot,
        agent,
        finish,
        least: (agent.costs.iter())
            .filter(|(area, _)| snapshot.links().iter().all(|link| *link.label != **area))
            .fold(1.0, |least, (_, &cost)| least.min(cost)),
        crossings,
        stops: Vec::new(),
        open: Vec::new(),
        walk,
    };
    if let Some(chosen) = chosen {
        let along: Vec<usize> = chosen.into_iter().map(|at| within[at]).collect();
        if let Some(route) = router.follow(start, &along) {
            return Some(route);
        }
    }
    router.search(start, &first)
}

fn onward(first: &[Goal], crossings: &[Crossing]) -> Vec<usize> {
    let mut found = Vec::new();
    let mut open = first.to_vec();
    while let Some(goal) = open.pop() {
        if let Goal::Crossing(index) = goal
            && !found.contains(&index)
        {
            found.push(index);
            open.extend_from_slice(&crossings[index].ahead);
        }
    }
    found.sort_unstable();
    found
}

fn survey(
    snapshot: &NavSnapshot,
    start: Vec3,
    finish: Vec3,
    agent: &Agent,
    crossings: &mut [Crossing],
) -> Vec<Goal> {
    let mut islands = Islands::read(snapshot, agent.can_jump);
    let beside = |end| islands.under(end, agent.radius + 1.0, agent.height + 1.0);
    let entries: Vec<Vec<usize>> = crossings.iter().map(|each| beside(each.from)).collect();
    let exits: Vec<Vec<usize>> = crossings.iter().map(|each| beside(each.to)).collect();
    let first = islands.under(start, SNAP_REACH, SNAP_REACH);
    let last = islands.under(finish, SNAP_REACH, SNAP_REACH);
    let mut goals = |from: &[usize]| -> Vec<Goal> {
        let reached = islands.reach(from);
        let meets = |patches: &[usize]| patches.iter().any(|&patch| reached[patch]);
        let onward = (0..entries.len()).filter(|&index| meets(&entries[index]));
        (meets(&last).then_some(Goal::Finish).into_iter())
            .chain(onward.map(Goal::Crossing))
            .collect()
    };
    let mut users = vec![Vec::new(); crossings.len()];
    let mut open = Vec::new();
    for (index, exit) in exits.iter().enumerate() {
        let ahead = goals(exit);
        for goal in &ahead {
            match goal {
                Goal::Finish => open.push(index),
                Goal::Crossing(next) => users[*next].push(index),
            }
        }
        crossings[index].ahead = ahead;
    }
    let mut leads = vec![false; crossings.len()];
    while let Some(index) = open.pop() {
        if !std::mem::replace(&mut leads[index], true) {
            open.append(&mut users[index]);
        }
    }
    let is_open = |goal: &Goal| match goal {
        Goal::Finish => true,
        Goal::Crossing(index) => leads[*index],
    };
    for crossing in crossings {
        crossing.ahead.retain(is_open);
    }
    let onward = goals(&first)
        .into_iter()
        .filter(|goal| matches!(goal, Goal::Crossing(_)) && is_open(goal));
    std::iter::once(Goal::Finish).chain(onward).collect()
}

fn stands(snapshot: &NavSnapshot, end: Vec3) -> bool {
    snapshot.parts().iter().any(|part| {
        part.boxed().is_some_and(|(lo, hi)| {
            let low = if part.is_level() { hi.y } else { lo.y };
            (lo.xz() - END_BESIDE).cmple(end.xz()).all()
                && end.xz().cmple(hi.xz() + END_BESIDE).all()
                && low - END_ABOVE <= end.y
                && end.y <= hi.y + END_ABOVE
        })
    })
}

fn near(point: Vec3, end: Vec3, agent: &Agent) -> bool {
    point.xz().distance(end.xz()) <= agent.radius + END_SLACK
        && (point.y - end.y).abs() <= agent.height + END_SLACK
}

impl<F: Fn(Vec3, Option<Vec3>, Vec3) -> Option<Route>> Router<'_, F> {
    fn follow(&mut self, start: Vec3, along: &[usize]) -> Option<Route> {
        self.stops = vec![Stop::first(start)];
        for (stop, &index) in along.iter().enumerate() {
            let leg = self.leg(stop, self.crossings[index].from)?;
            self.connects(stop, Goal::Crossing(index), &leg)
                .then_some(())?;
            self.stops.push(Stop::past(
                &self.crossings[index],
                0.0,
                (stop, self.crossings[index].link, leg),
            ));
        }
        let leg = self.leg(along.len(), self.finish)?;
        self.connects(along.len(), Goal::Finish, &leg)
            .then_some(())?;
        self.assemble(along.len(), leg)
    }

    fn connects(&self, stop: usize, goal: Goal, leg: &Route) -> bool {
        let from = &self.stops[stop];
        let departs = |first: &Vec3| from.came.is_none() || near(*first, from.at, self.agent);
        let arrives = |last: &Vec3| match goal {
            Goal::Finish => true,
            Goal::Crossing(index) => near(*last, self.crossings[index].from, self.agent),
        };
        leg.points.first().is_some_and(departs) && leg.points.last().is_some_and(arrives)
    }

    fn search(mut self, start: Vec3, first: &[Goal]) -> Option<Route> {
        self.stops.clear();
        self.reach(Stop::first(start), first);
        let mut legs = 0;
        while let Some(candidate) = self.cheapest() {
            let Candidate {
                stop, goal, leg, ..
            } = candidate;
            if let Goal::Crossing(index) = goal
                && self.crossings[index].closed
            {
                continue;
            }
            match (leg, goal) {
                (None, _) if legs == MAX_LEGS => {}
                (None, _) => {
                    legs += 1;
                    self.measure(stop, goal);
                }
                (Some((leg, _)), Goal::Finish) => return self.assemble(stop, leg),
                (Some((leg, price)), Goal::Crossing(index)) => {
                    let crossing = &mut self.crossings[index];
                    crossing.closed = true;
                    let ahead = std::mem::take(&mut crossing.ahead);
                    let twin = crossing.twin;
                    let paid = self.stops[stop].paid + price + crossing.toll;
                    let reached = Stop::past(crossing, paid, (stop, crossing.link, leg));
                    if let Some(twin) = twin {
                        self.crossings[twin].closed = true;
                    }
                    self.reach(reached, &ahead);
                }
            }
        }
        None
    }

    fn cheapest(&mut self) -> Option<Candidate> {
        let (at, _) = self
            .open
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| a.total.total_cmp(&b.total))?;
        Some(self.open.remove(at))
    }

    fn ahead(&self, goal: Goal) -> (Vec3, f32) {
        match goal {
            Goal::Finish => (self.finish, 0.0),
            Goal::Crossing(index) => {
                let crossing = &self.crossings[index];
                let rest = crossing.to.distance(self.finish) * self.least;
                let straight = crossing.from.distance(self.finish) * self.least;
                (
                    crossing.from,
                    (crossing.toll + rest).max(straight + USE_COST),
                )
            }
        }
    }

    fn reach(&mut self, stop: Stop, goals: &[Goal]) {
        let index = self.stops.len();
        for &goal in goals {
            if matches!(goal, Goal::Crossing(index) if self.crossings[index].closed) {
                continue;
            }
            let (to, rest) = self.ahead(goal);
            self.open.push(Candidate {
                total: stop.paid + stop.at.distance(to) * self.least + rest,
                stop: index,
                goal,
                leg: None,
            });
        }
        self.stops.push(stop);
    }

    fn measure(&mut self, stop: usize, goal: Goal) {
        let (to, rest) = self.ahead(goal);
        let from = &self.stops[stop];
        let Some(leg) = self.leg(stop, to) else {
            return;
        };
        let (Some(&first), Some(&last)) = (leg.points.first(), leg.points.last()) else {
            return;
        };
        if from.came.is_some() && !near(first, from.at, self.agent) {
            return;
        }
        if let Goal::Crossing(index) = goal
            && !near(last, to, self.agent)
        {
            self.crossings[index].closed = true;
            return;
        }
        let price = self.price(&leg);
        self.open.push(Candidate {
            total: from.paid + price + rest,
            stop,
            goal,
            leg: Some((leg, price)),
        });
    }

    fn leg(&self, stop: usize, to: Vec3) -> Option<Route> {
        let Stop {
            at: from, facing, ..
        } = self.stops[stop];
        if from.xz().distance(to.xz()) <= END_SLACK && near(from, to, self.agent) {
            return self.snapshot.standing(to, self.agent);
        }
        (self.walk)(from, facing, to)
    }

    fn price(&self, leg: &Route) -> f32 {
        let jump = self.agent.jump_rate();
        leg.points
            .windows(2)
            .zip(leg.actions.iter().skip(1))
            .map(|(pair, action)| {
                let length = pair[0].distance(pair[1]);
                if *action == Action::Jump {
                    return length * jump;
                }
                if self.agent.costs.is_empty() {
                    return length;
                }
                let steps = length.ceil().max(1.0);
                (0..steps as u32)
                    .map(|step| {
                        let at = pair[0].lerp(pair[1], (step as f32 + 0.5) / steps);
                        self.snapshot.rate_at(at, self.agent) * length / steps
                    })
                    .sum()
            })
            .sum()
    }

    fn assemble(&mut self, last: usize, leg: Route) -> Option<Route> {
        let mut legs = vec![(None, leg)];
        let mut stop = last;
        while let Some((before, link, leg)) = self.stops[stop].came.take() {
            if let Some((entered, _)) = legs.last_mut() {
                *entered = Some(link);
            }
            legs.push((None, leg));
            stop = before;
        }
        let departs = legs.last().is_some_and(|(_, leg)| leg.points.len() > 1);
        if departs
            && let Some((Some(_), leg)) = legs.first_mut()
            && let [end] = leg.points[..]
        {
            leg.points.push(end);
            leg.supports.extend_from_within(..);
            leg.actions.push(Action::Walk);
        }
        let mut route = Route {
            points: Vec::new(),
            supports: Vec::new(),
            actions: Vec::new(),
            cost: 0.0,
        };
        let from_entry = departs_on_a_link(&legs);
        for (order, (link, mut leg)) in legs.into_iter().rev().enumerate() {
            if order == 1 && from_entry {
                leave_out_the_exit(&mut leg);
            } else if let (Some(link), Some(first)) = (link, leg.actions.first_mut()) {
                *first = Action::Custom(link);
            }
            route.points.append(&mut leg.points);
            route.supports.append(&mut leg.supports);
            route.actions.append(&mut leg.actions);
        }
        route.cost = super::search::path_length(&route.points);
        (route.points.len() <= MAX_WAYPOINTS).then_some(route)
    }
}

fn departs_on_a_link(legs: &[(Option<usize>, Route)]) -> bool {
    legs.len() > 1 && legs.last().is_some_and(|(_, leg)| leg.points.len() == 1)
}

fn leave_out_the_exit(leg: &mut Route) {
    let turns = |at: usize| {
        let points = &leg.points;
        let before = (points[at] - points[0]).normalize_or_zero();
        before.dot((points[at + 1] - points[at]).normalize_or_zero()) < STRAIGHT
    };
    let last = leg.points.len() - 1;
    if last == 0 {
        return;
    }
    let corner = (1..last).find(|&at| turns(at)).unwrap_or(last);
    leg.points.drain(..corner);
    leg.supports.drain(..corner);
    leg.actions.drain(..corner);
}

#[cfg(test)]
mod tests {
    use glam::Vec3;
    use rook_dom::{Dom, InstanceId};
    use rook_physics::Physics;
    use rook_types::{CFrame, Value, Vector3};

    use crate::{Action, Agent, Navigation, search};

    fn create(dom: &mut Dom, class: &str, parent: InstanceId, at: Vec3) -> InstanceId {
        let id = dom.create_by_name(class).unwrap();
        dom.set_property_by_name(id, "CFrame", Value::CFrame(CFrame::from_position(at)))
            .unwrap();
        dom.set_parent(id, Some(parent)).unwrap();
        id
    }

    fn floor(dom: &mut Dom, center: Vec3, size: Vec3) -> InstanceId {
        let workspace = dom.get_service("Workspace").unwrap();
        let id = create(dom, "Part", workspace, center);
        dom.set_property_by_name(id, "Size", Value::Vector3(Vector3(size)))
            .unwrap();
        dom.set_property_by_name(id, "Anchored", Value::Bool(true))
            .unwrap();
        id
    }

    fn link(dom: &mut Dom, ends: [(InstanceId, Vec3); 2]) {
        super::track(dom);
        let workspace = dom.get_service("Workspace").unwrap();
        let link = dom.create_by_name("PathfindingLink").unwrap();
        for ((part, offset), name) in ends.into_iter().zip(["Attachment0", "Attachment1"]) {
            let end = create(dom, "Attachment", part, offset);
            dom.set_property_by_name(link, name, Value::Ref(Some(end.to_ref())))
                .unwrap();
        }
        dom.set_parent(link, Some(workspace)).unwrap();
    }

    fn islands(near: Vec3) -> Dom {
        let mut dom = Dom::new();
        let size = Vec3::new(30.0, 2.0, 24.0);
        let left = floor(&mut dom, Vec3::new(-40.0, -1.0, 0.0), size);
        let right = floor(&mut dom, Vec3::new(40.0, -1.0, 0.0), size);
        let ends = [(left, near), (right, Vec3::new(-10.0, 1.0, 0.5))];
        link(&mut dom, ends);
        dom
    }

    fn agent() -> Agent {
        Agent {
            can_jump: false,
            waypoint_spacing: 8.0,
            ..Agent::default()
        }
    }

    fn crossing(dom: &Dom, finish: f32) -> Option<Vec<(f32, bool)>> {
        let (start, finish) = (Vec3::new(-50.0, 0.0, 0.5), Vec3::new(finish, 0.0, 0.5));
        let route = search::find_path(dom, &mut Physics::new(), start, finish, &agent())?;
        let custom = route.actions.iter().map(|a| matches!(a, Action::Custom(_)));
        Some(route.points.iter().map(|p| p.x).zip(custom).collect())
    }

    #[test]
    fn a_finish_on_a_link_end_follows_the_custom_waypoint_with_a_walk() {
        let found = crossing(&islands(Vec3::new(10.0, 1.0, 0.5)), 30.0);
        let walk = |x| (x, false);
        let expected = vec![
            walk(-50.0),
            walk(-42.0),
            walk(-34.0),
            walk(-30.0),
            (30.0, true),
            walk(30.0),
        ];
        assert_eq!(found, Some(expected));
    }

    fn doorway(base: Vec3, half: f32, edge: Option<f32>, cost: f32) -> bool {
        let mut dom = Dom::new();
        let size = Vec3::new(120.0, 2.0, 120.0);
        let ground = floor(&mut dom, base - Vec3::Y, size);
        if let Some(edge) = edge {
            let center = base + Vec3::new(0.0, 9.0, (edge - 60.0) / 2.0);
            floor(&mut dom, center, Vec3::new(4.0, 20.0, edge + 60.0));
        }
        let ends = [-half, half].map(|x| (ground, Vec3::new(x, 1.0, -20.0)));
        link(&mut dom, ends);
        let agent = Agent {
            costs: [(String::new(), cost)].into(),
            ..agent()
        };
        let [start, finish] = [-20.0, 20.0].map(|x| base + Vec3::new(x, 0.0, -20.0));
        let route = search::find_path(&dom, &mut Physics::new(), start, finish, &agent).unwrap();
        (route.actions.iter()).any(|action| matches!(action, Action::Custom(_)))
    }

    #[test]
    fn a_link_is_left_at_the_cost_studio_leaves_it() {
        let middle = Vec3::new(2400.0, 400.0, 2592.0);
        let aside = Vec3::new(2000.0, 400.0, 2600.0);
        for (base, half, edge, studio) in [
            (middle, 4.0, 28.0, 11.195),
            (middle, 4.0, 32.0, 15.387),
            (middle, 4.0, 36.0, 17.271),
            (middle, 8.0, 28.0, 5.945),
            (middle, 8.0, 36.0, 9.135),
            (aside, 8.0, 20.0, 3.855),
            (aside, 8.0, 24.0, 7.538),
        ] {
            let used = [-0.003, 0.003].map(|off| doorway(base, half, Some(edge), studio + off));
            assert_eq!(used, [true, false], "{base} {half} {edge}");
        }
    }

    #[test]
    fn a_cheap_link_beside_a_clear_walk_is_not_taken() {
        for cost in [0.1, 0.5, 1.0] {
            for half in [4.0, 8.0, 16.0] {
                let used = doorway(Vec3::new(2000.0, 400.0, 2000.0), half, None, cost);
                assert!(!used, "{half} {cost}");
            }
        }
    }

    #[test]
    fn a_costly_link_loses_to_a_walk_far_around_its_wall() {
        let base = Vec3::new(2400.0, 400.0, 2592.0);
        let mut dom = Dom::new();
        let ground = floor(&mut dom, base - Vec3::Y, Vec3::new(120.0, 2.0, 480.0));
        let wall = Vec3::new(4.0, 20.0, 420.0);
        floor(&mut dom, base + Vec3::new(0.0, 9.0, -30.0), wall);
        let ends = [-4.0, 4.0].map(|x| (ground, Vec3::new(x, 1.0, -20.0)));
        link(&mut dom, ends);
        let [start, finish] = [-20.0, 20.0].map(|x| base + Vec3::new(x, 0.0, -20.0));
        for (cost, used) in [(2.0, true), (500.0, false)] {
            let agent = Agent {
                costs: [(String::new(), cost)].into(),
                ..agent()
            };
            let route =
                search::find_path(&dom, &mut Physics::new(), start, finish, &agent).unwrap();
            let custom = |action: &Action| matches!(action, Action::Custom(_));
            assert_eq!(route.actions.iter().any(custom), used, "{cost}");
        }
    }

    #[test]
    fn the_first_turn_after_a_link_faces_away_from_its_entry() {
        let base = Vec3::new(800.0, 500.0, 1200.0);
        let mut dom = Dom::new();
        let left = Vec3::new(30.0, 2.0, 24.0);
        let left = floor(&mut dom, base + Vec3::new(-40.0, -1.0, 0.0), left);
        let right = Vec3::new(30.0, 2.0, 60.0);
        let right = floor(&mut dom, base + Vec3::new(40.0, -1.0, 0.0), right);
        floor(
            &mut dom,
            base + Vec3::new(40.0, 5.0, 8.0),
            Vec3::new(12.0, 10.0, 4.0),
        );
        let ends = [
            (left, Vec3::new(10.0, 1.0, 0.5)),
            (right, Vec3::new(-10.0, 1.0, 0.5)),
        ];
        link(&mut dom, ends);
        let agent = Agent {
            radius_explicit: true,
            waypoint_spacing: f32::INFINITY,
            ..agent()
        };
        let (start, finish) = (Vec3::new(-32.0, 0.0, 0.5), Vec3::new(40.0, 0.0, 24.0));
        let ends = [start, finish].map(|end| base + end);
        let route = search::find_path(&dom, &mut Physics::new(), ends[0], ends[1], &agent).unwrap();
        let turn = route.points[route.points.len() - 2] - base;
        assert!(turn.distance(Vec3::new(33.23, 0.0, 13.82)) < 0.01, "{turn}");
    }

    #[test]
    fn a_path_from_a_link_entry_has_no_custom_waypoint() {
        let dom = islands(Vec3::new(10.0, 1.0, 0.5));
        for finish in [30.0, 50.0] {
            let (start, end) = (Vec3::new(-30.0, 0.0, 0.5), Vec3::new(finish, 0.0, 0.5));
            let route = search::find_path(&dom, &mut Physics::new(), start, end, &agent()).unwrap();
            assert_eq!(route.actions, [Action::Walk, Action::Walk], "{finish}");
            assert_eq!(
                route.points.iter().map(|p| p.x).collect::<Vec<_>>(),
                [-30.0, finish]
            );
        }
    }

    #[test]
    fn a_link_end_off_the_floor_does_not_connect() {
        for (end, connects) in [
            (Vec3::new(10.0, 1.0, 0.5), true),
            (Vec3::new(16.0, 1.0, 0.5), false),
            (Vec3::new(10.0, 3.0, 0.5), false),
            (Vec3::new(10.0, -2.0, 0.5), false),
        ] {
            assert_eq!(crossing(&islands(end), 50.0).is_some(), connects, "{end}");
        }
    }

    #[test]
    fn occlusion_reports_the_link_waypoint_from_an_earlier_start() {
        let mut dom = Dom::new();
        let ground = floor(
            &mut dom,
            Vec3::new(0.0, -1.0, 0.0),
            Vec3::new(100.0, 2.0, 40.0),
        );
        floor(
            &mut dom,
            Vec3::new(0.0, 9.0, -5.0),
            Vec3::new(2.0, 20.0, 30.0),
        );
        let ends = [
            (ground, Vec3::new(-8.0, 1.0, -10.0)),
            (ground, Vec3::new(8.0, 1.0, -10.0)),
        ];
        link(&mut dom, ends);
        let mut navigation = Navigation::default();
        let path = navigation.create(&mut dom, agent()).unwrap();
        let (start, finish) = (Vec3::new(-20.0, 0.0, -10.0), Vec3::new(20.0, 0.0, -10.0));
        navigation
            .compute(path, start, finish, &mut dom, &mut Physics::new(), |_| true)
            .unwrap();
        assert_eq!(navigation.first_blocked(path, 1.0).unwrap(), Some(4));
        assert_eq!(navigation.first_blocked(path, 4.0).unwrap(), None);
    }
}
