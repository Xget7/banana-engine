use mlua::{Lua, Value as LuaValue};
use rook_dom::InstanceId;
use rook_types::Value;

use super::RawMethod;
use crate::api::methods::mutate;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;
use crate::runtime::world::World;

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("VideoFrame", "Play") => play,
        ("VideoFrame", "Pause") => pause,
        _ => return None,
    })
}

fn playing(w: &World, id: InstanceId) -> bool {
    w.dom.bool_property(id, "Playing") == Some(true)
}

fn video_id(w: &World, id: InstanceId) -> String {
    w.dom
        .content_property(id, "VideoContent")
        .unwrap_or_default()
}

fn set_playing(
    lua: &Lua,
    this: InstanceId,
    event: &'static str,
    value: bool,
) -> ApiResult<Outcome> {
    if with_world(lua, |w| playing(w, this)) == value {
        return Outcome::ret(lua, ());
    }
    let id = with_world(lua, |w| video_id(w, this));
    if !id.is_empty() {
        fire(
            lua,
            &SignalKey::event(this, event),
            &[LuaValue::String(lua.create_string(&id)?)],
        );
    }
    mutate(lua, |w| {
        w.dom
            .set_property_by_name(this, "Playing", Value::Bool(value))
    })?;
    Outcome::ret(lua, ())
}

fn play(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    set_playing(lua, this, "Played", true)
}

fn pause(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    set_playing(lua, this, "Paused", false)
}

#[cfg(test)]
mod tests {
    use crate::Runtime;
    use crate::runtime::scheduler::Clock;
    use rook_dom::Dom;

    fn run(rt: &Runtime, source: &str) -> Vec<String> {
        rt.run_source("Workspace.Script", source, None).unwrap();
        rt.take_log().into_iter().map(|e| e.message).collect()
    }

    fn runtime() -> Runtime {
        Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap()
    }

    #[test]
    fn an_empty_frame_toggles_playing_without_media() {
        let rt = runtime();
        let out = run(
            &rt,
            r#"
            local f = Instance.new("VideoFrame")
            local function state()
                return tostring(f.Playing).."/"..tostring(f.IsLoaded).."/"..tostring(f.TimePosition).."/"..tostring(f.TimeLength)
            end
            print("initial", state())
            for _, m in {"Play", "Play", "Pause", "Pause"} do
                local ok, v = pcall(function() f[m](f) return state() end)
                print(m, ok, v)
            end
            print("direct", pcall(function() f.Playing = true return state() end))
            print("stop", pcall(function() f:Pause() return state() end))
            print("resolution", f.Resolution)
            "#,
        );
        assert_eq!(
            out,
            [
                "initial false/false/0/0",
                "Play true true/false/0/0",
                "Play true true/false/0/0",
                "Pause true false/false/0/0",
                "Pause true false/false/0/0",
                "direct true true/false/0/0",
                "stop true false/false/0/0",
                "resolution 0, 0",
            ]
        );
    }

    #[test]
    fn play_and_pause_fire_once_per_change_with_the_video_id() {
        let rt = runtime();
        let out = run(
            &rt,
            r#"
            local f = Instance.new("VideoFrame")
            f.Video = "rbxassetid://123"
            local events = {}
            f.Played:Connect(function(video) table.insert(events, "played:"..video) end)
            f.Paused:Connect(function(video) table.insert(events, "paused:"..video) end)
            f:Play()
            f:Play()
            print(table.concat(events, "|"))
            f:Pause()
            f:Pause()
            print(table.concat(events, "|"))
            f:Play()
            print(table.concat(events, "|"))
            "#,
        );
        assert_eq!(
            out,
            [
                "played:rbxassetid://123",
                "played:rbxassetid://123|paused:rbxassetid://123",
                "played:rbxassetid://123|paused:rbxassetid://123|played:rbxassetid://123",
            ]
        );
    }

    #[test]
    fn a_source_that_never_loads_keeps_its_offline_state() {
        let rt = runtime();
        let out = run(
            &rt,
            r#"
            local f = Instance.new("VideoFrame")
            f.Video = "rbxassetid://0"
            f.TimePosition = 2.5
            f:Play()
            print(f.Playing, f.IsLoaded, f.TimePosition, f.TimeLength, f.Resolution)
            f:Pause()
            print(f.Playing, f.IsLoaded, f.TimePosition, f.TimeLength, f.Resolution)
            f:Play()
            print(f.Playing, f.IsLoaded, f.TimePosition)
            "#,
        );
        assert_eq!(
            out,
            [
                "true false 2.5 0 0, 0",
                "false false 2.5 0 0, 0",
                "true false 2.5",
            ]
        );
    }

    #[test]
    fn a_frame_with_no_video_toggles_playing_and_fires_nothing() {
        let rt = runtime();
        let out = run(
            &rt,
            r#"
            local f = Instance.new("VideoFrame")
            local played, paused = 0, 0
            f.Played:Connect(function() played += 1 end)
            f.Paused:Connect(function() paused += 1 end)
            f:Play()
            print(f.Playing, played, paused)
            f:Pause()
            print(f.Playing, played, paused)
            f.Video = "rbxassetid://123"
            f:Play()
            print(f.Playing, played, paused)
            f.Video = ""
            f:Pause()
            print(f.Playing, played, paused)
            "#,
        );
        assert_eq!(out, ["true 0 0", "false 0 0", "true 1 0", "false 1 0"]);
    }

    #[test]
    fn frames_and_their_events_are_isolated() {
        let rt = runtime();
        let out = run(
            &rt,
            r#"
            local a = Instance.new("VideoFrame")
            local b = Instance.new("VideoFrame")
            a.Video = "rbxassetid://1"
            b.Video = "rbxassetid://2"
            local events = {}
            a.Played:Connect(function() table.insert(events, "a") end)
            b.Played:Connect(function() table.insert(events, "b") end)
            a:Play()
            print(a.Playing, b.Playing, table.concat(events, ","))
            b:Play()
            print(a.Playing, b.Playing, table.concat(events, ","))
            a:Pause()
            print(a.Playing, b.Playing, table.concat(events, ","))
            "#,
        );
        assert_eq!(out, ["true false a", "true true a,b", "false true a,b"]);
    }

    #[test]
    fn play_and_pause_check_the_caller_and_ignore_extra_arguments() {
        let rt = runtime();
        let out = run(
            &rt,
            r#"
            local f = Instance.new("VideoFrame")
            local function check(g)
                local ok, err = pcall(g)
                print(ok, err)
            end
            check(function() return workspace:Play() end)
            check(function() return f.Play() end)
            check(function() f:Play(1, "x") return f.Playing end)
            check(function() f:Pause(nil) return f.Playing end)
            check(function() return f:Play() end)
            "#,
        );
        assert_eq!(
            out,
            [
                "false Play is not a valid member of Workspace \"Workspace\"",
                "false Expected ':' not '.' calling member function Play",
                "true true",
                "true false",
                "true nil",
            ]
        );
    }

    #[test]
    fn volume_is_kept_within_zero_to_ten() {
        let rt = runtime();
        let out = run(
            &rt,
            r#"
            local f = Instance.new("VideoFrame")
            local changed = {}
            f.Changed:Connect(function(name)
                if name == "Volume" then table.insert(changed, tostring(f.Volume)) end
            end)
            f.Volume = 5
            changed = {}
            local function put(v)
                local ok = pcall(function() f.Volume = v end)
                print(tostring(v), ok, f.Volume)
            end
            for _, v in {-100, -1, -0.01, 0, 3, 5, 10, 11, 100, 10000, "2", false, "invalid"} do
                put(v)
            end
            print("changed", table.concat(changed, ","))
            local p = Instance.new("VideoPlayer")
            p.Volume = 4
            print("player", p.Volume)
            "#,
        );
        assert_eq!(
            out,
            [
                "-100 true 0",
                "-1 true 0",
                "-0.01 true 0",
                "0 true 0",
                "3 true 3",
                "5 true 5",
                "10 true 10",
                "11 true 10",
                "100 true 10",
                "10000 true 10",
                "2 true 2",
                "false true 0",
                "invalid true 0",
                "changed 0,3,5,10,2,0",
                "player 3",
            ]
        );
    }
}
