use mlua::Lua;
use rook_dom::InstanceId;
use rook_lua::api::methods::web::json;

use crate::api::methods::RawMethod;
use crate::api::methods::offline::{Side, require_side};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};

use crate::Runtime;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StudioTestRequest {
    AddPlayers(u8),
    LeaveTest,
    EndTest(String),
}

struct Session {
    args: String,
    requests: Vec<StudioTestRequest>,
}

pub trait StudioTestRuntime {
    fn begin_studio_test(&self, args: &str) -> Result<(), String>;
    fn studio_test_args(&self) -> Option<String>;
    fn take_studio_test_requests(&self) -> Vec<StudioTestRequest>;
}

impl StudioTestRuntime for Runtime {
    fn begin_studio_test(&self, args: &str) -> Result<(), String> {
        json::read(self.lua(), args.as_bytes())
            .map_err(|e| format!("test arguments {args:?}: {}", e.0))?;
        self.lua().set_app_data(Session {
            args: args.to_owned(),
            requests: Vec::new(),
        });
        Ok(())
    }

    fn studio_test_args(&self) -> Option<String> {
        self.lua().app_data_ref::<Session>().map(|s| s.args.clone())
    }

    fn take_studio_test_requests(&self) -> Vec<StudioTestRequest> {
        (self.lua().app_data_mut::<Session>())
            .map_or_else(Vec::new, |mut s| std::mem::take(&mut s.requests))
    }
}

fn running(lua: &Lua) -> bool {
    lua.app_data_ref::<Session>().is_some()
}

fn request(lua: &Lua, wanted: StudioTestRequest) -> ApiResult<Outcome> {
    if let Some(mut session) = lua.app_data_mut::<Session>() {
        session.requests.push(wanted);
    }
    Outcome::ret(lua, ())
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    if owner != "StudioTestService" {
        return None;
    }
    Some(match name {
        "AddPlayers" => add_players,
        "CanLeaveTest" => can_leave_test,
        "EndTest" => end_test,
        "GetTestArgs" => get_test_args,
        "LeaveTest" => leave_test,
        _ => return None,
    })
}

fn no_session(lua: &Lua, side: Side, member: &str, session: &str) -> ApiResult<Outcome> {
    require_side(lua, side, member)?;
    Err(ScriptError(format!(
        "{member} needs {session}, and Rook runs none"
    )))
}

fn get_test_args(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let args = lua.app_data_ref::<Session>().map(|s| s.args.clone());
    match args {
        Some(args) => Outcome::ret(lua, json::read(lua, args.as_bytes())?),
        None => Outcome::ret(lua, mlua::Value::Nil),
    }
}

fn add_players(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let count = a.number(0)?;
    if running(lua) {
        require_side(lua, Side::Server, "StudioTestService:AddPlayers")?;
        if count.fract() != 0.0 || !(1.0..=8.0).contains(&count) {
            return Err(ScriptError(
                "number of players should be integer between 1 and 8".into(),
            ));
        }
        return request(lua, StudioTestRequest::AddPlayers(count as u8));
    }
    no_session(
        lua,
        Side::Server,
        "StudioTestService:AddPlayers",
        "an active multiplayer test",
    )
}

fn end_test(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    if a.is_empty() {
        return Err(a.missing(0));
    }
    if running(lua) {
        require_side(lua, Side::Server, "StudioTestService:EndTest")?;
        let value = json::encoded(lua, a)?;
        return request(lua, StudioTestRequest::EndTest(value));
    }
    no_session(
        lua,
        Side::Server,
        "StudioTestService:EndTest",
        "a running Studio test session",
    )
}

const LEAVE_OUTSIDE_CLIENT: &str = "CanLeaveTest/LeaveTest: can only be called from the client DataModel of a running Studio test session";

fn client_only(lua: &Lua) -> ApiResult<()> {
    if with_world(lua, |w| w.is_client) {
        return Ok(());
    }
    Err(ScriptError(LEAVE_OUTSIDE_CLIENT.into()))
}

fn can_leave_test(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    client_only(lua)?;
    Outcome::ret(lua, running(lua))
}

fn leave_test(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    client_only(lua)?;
    if running(lua) {
        return request(lua, StudioTestRequest::LeaveTest);
    }
    no_session(
        lua,
        Side::Client,
        "StudioTestService:LeaveTest",
        "an active multiplayer test",
    )
}
