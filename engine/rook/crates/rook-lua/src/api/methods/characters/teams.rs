//! Teams' balancing method (creator-docs Teams:RebalanceTeams).

use mlua::Lua;
use rook_dom::InstanceId;

use super::spawning;
use crate::api::methods::mutate;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome};

/// `Teams:RebalanceTeams()`: deprecated and documented as not working
/// correctly in Studio, but its stated operation is to even the number of
/// people on each team. Rook does that deterministically among the Team
/// children of Teams: only players already on one of those teams move,
/// neutral players stay neutral, and the most recently parented player of
/// the largest team moves to the first smallest team until counts differ
/// by at most one. No argument errors are possible; extra arguments are
/// ignored like other parameterless Roblox methods (Inference).
pub(super) fn rebalance(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    mutate(lua, |w| {
        let dom = &mut w.dom;
        let teams: Vec<InstanceId> = dom
            .children(this)
            .iter()
            .copied()
            .filter(|&t| dom.is_a(t, "Team"))
            .collect();
        if teams.len() < 2 {
            // One team already holds everyone it can; no team has nothing
            // to balance.
            return Ok(());
        }
        let players: Vec<InstanceId> = dom
            .find_service("Players")
            .map(|ps| {
                dom.children(ps)
                    .iter()
                    .copied()
                    .filter(|&p| dom.is_a(p, "Player"))
                    .collect()
            })
            .unwrap_or_default();
        let mut counts: Vec<usize> = teams
            .iter()
            .map(|&team| {
                players
                    .iter()
                    .filter(|&&p| dom.ref_property(p, "Team") == Some(team))
                    .count()
            })
            .collect();
        loop {
            let mut largest = 0;
            let mut smallest = 0;
            for i in 1..teams.len() {
                if counts[i] > counts[largest] {
                    largest = i;
                }
                if counts[i] < counts[smallest] {
                    smallest = i;
                }
            }
            if counts[largest] <= counts[smallest] + 1 {
                break;
            }
            let Some(player) = players
                .iter()
                .rev()
                .copied()
                .find(|&p| dom.ref_property(p, "Team") == Some(teams[largest]))
            else {
                break;
            };
            spawning::join_team(dom, player, Some(teams[smallest]))?;
            counts[largest] -= 1;
            counts[smallest] += 1;
        }
        Ok(())
    })?;
    Outcome::ret(lua, ())
}
