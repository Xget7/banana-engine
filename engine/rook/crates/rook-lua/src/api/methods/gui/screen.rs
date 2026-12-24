use mlua::Lua;
use rook_dom::InstanceId;
use rook_types::Vector2;

use super::RawMethod;
use super::ret_instances;
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;
use crate::types::LVector2;

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("GuiService", "GetGuiInset") => get_gui_inset,
        ("GuiService", "GetInsetArea") => get_inset_area,
        ("GuiService", "GetHardwareSafeViewport") => get_hardware_safe_viewport,
        ("GuiService", "Select") => select,
        ("BasePlayerGui" | "LayerCollector", "GetGuiObjectsAtPosition") => {
            get_gui_objects_at_position
        }
        ("PlayerGui", "GetTopbarTransparency") => get_topbar_transparency,
        ("PlayerGui", "SetTopbarTransparency") => set_topbar_transparency,
        _ => return None,
    })
}

/// UIPageLayout's methods, written in Luau over the `std.page_layout`
/// helpers (`luau/page_layout.luau`).
pub(super) fn luau_source(owner: &str, name: &str) -> Option<&'static str> {
    Some(match (owner, name) {
        ("UIPageLayout", "JumpTo") => {
            "local p = (...).page_layout return function(self, ...) p.jumpTo(self, ...) end"
        }
        ("UIPageLayout", "JumpToIndex") => {
            "local p = (...).page_layout return function(self, index) p.jumpToIndex(self, index) end"
        }
        ("UIPageLayout", "Next") => {
            "local p = (...).page_layout return function(self) p.step(self, 1) end"
        }
        ("UIPageLayout", "Previous") => {
            "local p = (...).page_layout return function(self) p.step(self, -1) end"
        }
        _ => return None,
    })
}

/// The top bar's height on this side: a client's has one, a server's
/// doesn't (measured: a server's `ScreenPointToRay` and
/// `ViewportPointToRay` agree; conformance case `physics/queries`).
pub(crate) fn gui_inset(lua: &Lua) -> f32 {
    if with_world(lua, |w| w.is_client) {
        rook_gui::GUI_INSET
    } else {
        0.0
    }
}

/// Measured on a client: (0, 58) and (0, 0), the top bar above
/// ScreenGuis.
fn get_gui_inset(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let top_left = LVector2(Vector2::new(0.0, gui_inset(lua)));
    Outcome::ret(lua, (top_left, LVector2(Vector2::new(0.0, 0.0))))
}

/// The window's size: the current camera's `ViewportSize`.
fn viewport_size(lua: &Lua) -> Vector2 {
    with_world(lua, |w| {
        let dom = &w.dom;
        dom.find_service("Workspace")
            .and_then(|ws| dom.ref_property(ws, "CurrentCamera"))
            .and_then(|c| dom.vector2_property(c, "ViewportSize"))
            .unwrap_or(Vector2::new(0.0, 0.0))
    })
}

/// The part of the screen no hardware covers (notches, rounded corners):
/// all of it on a desktop.
fn get_hardware_safe_viewport(lua: &Lua, _: InstanceId, _: &Args) -> ApiResult<Outcome> {
    Outcome::ret(lua, LVector2(viewport_size(lua)))
}

/// The screen below the top bar, for any `Enum.ScreenInsets` (Inference:
/// the top bar is the only inset a desktop has).
fn get_inset_area(lua: &Lua, _: InstanceId, a: &Args) -> ApiResult<Outcome> {
    a.enum_value(lua, 0, "ScreenInsets")?;
    let size = viewport_size(lua);
    let area = rbx_types::Rect::new(
        rbx_types::Vector2::new(0.0, gui_inset(lua)),
        rbx_types::Vector2::new(size.0.x, size.0.y),
    );
    Outcome::ret(lua, crate::types::LRect(area))
}

/// Select the object [`rook_gui::Gui::first_selectable`] picks under the
/// given parent: `SelectedCoreObject` for Roblox's own code (Inference:
/// the top bar selects its own buttons this way and reads them back
/// there), `SelectedObject` for a game's. With nothing to pick the
/// selection stays (Inference).
fn select(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let Some(parent) = a.object(0)? else {
        return Err(crate::runtime::ctx::ScriptError(
            "GuiService:Select() called with a nil value".into(),
        ));
    };
    super::layouts::refresh(lua, None, false);
    let picked = with_world(lua, |w| {
        w.gui.sync_for(&mut w.dom, parent);
        w.gui.first_selectable(&w.dom, parent)
    });
    if let Some(picked) = picked {
        let name = if crate::api::scripts::caller_is_core(lua) {
            "SelectedCoreObject"
        } else {
            "SelectedObject"
        };
        let object = mlua::Value::UserData(crate::api::instance::push_instance(lua, picked)?);
        crate::api::instance::write_property(lua, this, name, &object)
            .map_err(crate::runtime::ctx::ScriptError)??;
    }
    Outcome::ret(lua, ())
}
/// Measured: 0.5 until a script sets it.
fn get_topbar_transparency(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    if !with_world(lua, |w| w.is_client) {
        return Err(crate::runtime::ctx::ScriptError(
            "PlayerGui:GetTopbarTransparency should only be accessed from a local script.".into(),
        ));
    }
    let t = with_world(lua, |w| w.topbar_transparency.get(&this).copied());
    Outcome::ret(lua, t.unwrap_or(0.5))
}

/// Measured: deprecated but still kept, clamped to 0 to 1, and announced
/// on `TopbarTransparencyChangedSignal`. Rook draws no top bar to apply it to.
fn set_topbar_transparency(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let t = (a.number(0)? as f32).clamp(0.0, 1.0);
    with_world(lua, |w| w.topbar_transparency.insert(this, t));
    let key = SignalKey::event(this, "TopbarTransparencyChangedSignal");
    fire(lua, &key, &[mlua::Value::Number(f64::from(t))]);
    Outcome::ret(lua, ())
}

/// The GUI objects at (x, y) in GUI coordinates, top first (measured: the
/// order they're drawn in, reversed, as of the last frame's layout), under
/// the LayerCollector called or the BasePlayerGui's own LayerCollectors.
/// A server's list is empty.
fn get_gui_objects_at_position(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let at = glam::Vec2::new(a.number(0)? as f32, a.number(1)? as f32);
    let found = with_world(lua, |w| {
        if w.is_client {
            w.gui.objects_at_in(&w.dom, this, at)
        } else {
            Vec::new()
        }
    });
    ret_instances(lua, &found)
}

#[cfg(test)]
mod tests {
    use crate::Runtime;
    use crate::runtime::scheduler::Clock;
    use rook_dom::Dom;
    use rook_types::Value;

    fn run(rt: &Runtime, source: &str) -> Vec<String> {
        rt.run_source("Workspace.Script", source, None).unwrap();
        rt.take_log().into_iter().map(|e| e.message).collect()
    }

    fn server() -> Runtime {
        Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap()
    }

    fn client() -> Runtime {
        let mut dom = Dom::new();
        let players = dom.get_service("Players").unwrap();
        let local = dom.create_by_name("Player").unwrap();
        dom.set_parent(local, Some(players)).unwrap();
        let other = dom.create_by_name("Player").unwrap();
        dom.set_name(other, "Other".to_owned()).unwrap();
        dom.set_parent(other, Some(players)).unwrap();
        let local_gui = dom.create_by_name("PlayerGui").unwrap();
        dom.set_parent(local_gui, Some(local)).unwrap();
        let other_gui = dom.create_by_name("PlayerGui").unwrap();
        dom.set_parent(other_gui, Some(other)).unwrap();
        dom.set_property_by_name(players, "LocalPlayer", Value::Ref(Some(local.to_ref())))
            .unwrap();
        let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.world_mut().is_client = true;
        rt
    }

    #[test]
    fn a_layer_collector_lists_what_it_holds_top_first() {
        let rt = client();
        let out = run(
            &rt,
            r#"
            local starter = game:GetService("StarterGui")
            local first = Instance.new("ScreenGui")
            first.Name = "First"
            first.DisplayOrder = 1
            first.Parent = starter
            local second = Instance.new("ScreenGui")
            second.Name = "Second"
            second.DisplayOrder = 2
            second.Parent = starter
            local function button(parent, name, z, visible)
                local b = Instance.new("TextButton")
                b.Name = name
                b.Position = UDim2.fromOffset(10, 10)
                b.Size = UDim2.fromOffset(100, 50)
                b.ZIndex = z
                if visible ~= nil then b.Visible = visible end
                b.Parent = parent
                return b
            end
            local low = button(first, "low", 1)
            local top = button(first, "top", 3)
            button(first, "hidden", 4, false)
            local over = button(second, "over", 1)
            local off = Instance.new("ScreenGui")
            off.Name = "Off"
            off.Enabled = false
            off.Parent = starter
            button(off, "offButton", 1)
            local _ = low.AbsolutePosition
            local _ = over.AbsolutePosition
            local function names(list)
                local out = {}
                for _, o in list do table.insert(out, o.Name) end
                return table.concat(out, " ")
            end
            print("first", names(first:GetGuiObjectsAtPosition(20, 78)))
            print("second", names(second:GetGuiObjectsAtPosition(20, 78)))
            print("starter", names(starter:GetGuiObjectsAtPosition(20, 20)))
            print("off", names(off:GetGuiObjectsAtPosition(20, 78)))
            print("outside", names(first:GetGuiObjectsAtPosition(500, 500)))
            first.Enabled = false
            print("disabled", names(first:GetGuiObjectsAtPosition(20, 78)))
            "#,
        );
        assert_eq!(
            out,
            [
                "first top low",
                "second over",
                "starter over top low",
                "off ",
                "outside ",
                "disabled top low",
            ]
        );
    }

    #[test]
    fn a_servers_collectors_list_nothing() {
        let rt = server();
        let out = run(
            &rt,
            r#"
            local starter = game:GetService("StarterGui")
            local screen = Instance.new("ScreenGui", starter)
            local frame = Instance.new("Frame", screen)
            frame.Size = UDim2.fromOffset(100, 50)
            local _ = frame.AbsolutePosition
            print(#screen:GetGuiObjectsAtPosition(10, 68), #starter:GetGuiObjectsAtPosition(10, 10))
            "#,
        );
        assert_eq!(out, ["0 0"]);
    }

    #[test]
    fn get_gui_objects_at_position_checks_its_arguments() {
        let rt = server();
        let out = run(
            &rt,
            r#"
            local s = Instance.new("ScreenGui")
            local function check(f)
                local ok, err = pcall(f)
                print(ok, err)
            end
            check(function() s:GetGuiObjectsAtPosition() end)
            check(function() s:GetGuiObjectsAtPosition(1) end)
            check(function() s:GetGuiObjectsAtPosition("x", 1) end)
            check(function() s:GetGuiObjectsAtPosition(1, {}) end)
            local ok, list = pcall(function() return s:GetGuiObjectsAtPosition(1, 1) end)
            print(ok, #list)
            local frame = Instance.new("Frame")
            check(function() return frame:GetGuiObjectsAtPosition(1, 1) end)
            "#,
        );
        assert_eq!(
            out,
            [
                "false Argument 1 missing or nil",
                "false Argument 2 missing or nil",
                "false Unable to cast string to int",
                "false Unable to cast Array to int",
                "true 0",
                "false GetGuiObjectsAtPosition is not a valid member of Frame \"Frame\"",
            ]
        );
    }

    #[test]
    fn a_client_searches_only_the_collector_it_calls() {
        let rt = client();
        let out = run(
            &rt,
            r#"
            local players = game:GetService("Players")
            local gui = players.LocalPlayer:FindFirstChildOfClass("PlayerGui")
            local other = players:FindFirstChild("Other"):FindFirstChildOfClass("PlayerGui")
            local function button(parent)
                local screen = Instance.new("ScreenGui")
                screen.Parent = parent
                local b = Instance.new("TextButton")
                b.Position = UDim2.fromOffset(0, 0)
                b.Size = UDim2.fromOffset(50, 50)
                b.Parent = screen
                local _ = b.AbsolutePosition
                return screen, b
            end
            local screen, b = button(gui)
            local otherScreen, otherButton = button(other)
            print(#gui:GetGuiObjectsAtPosition(10, 10), #screen:GetGuiObjectsAtPosition(10, 68), #other:GetGuiObjectsAtPosition(10, 10), #otherScreen:GetGuiObjectsAtPosition(10, 68))
            print(gui:GetGuiObjectsAtPosition(10, 10)[1] == b, other:GetGuiObjectsAtPosition(10, 10)[1] == otherButton)
            "#,
        );
        assert_eq!(out, ["1 1 1 1", "true true"]);
    }

    #[test]
    fn gui_methods_check_their_arguments_as_studio_does() {
        let calls = r#"
            local gs = game:GetService("GuiService")
            local ts = game:GetService("TextService")
            local box = Instance.new("TextBox")
            local pages = Instance.new("UIPageLayout")
            for _, row in {
                { "area", function() return gs:GetInsetArea() end },
                { "area cast", function() return gs:GetInsetArea(newproxy()) end },
                { "select", function() return gs:Select(newproxy()) end },
                { "release", function() return box:ReleaseFocus("sweep") end },
                { "offset", function() return ts:GetTextSizeOffsetAsync() end },
                { "offset cast", function() return ts:GetTextSizeOffsetAsync(newproxy()) end },
                { "page", function() return pages:JumpTo() end },
                { "index", function() return pages:JumpToIndex() end },
                { "index cast", function() return pages:JumpToIndex(newproxy()) end },
                { "topbar", function() return workspace.PlayerGui:GetTopbarTransparency() end },
            } do
                print(row[1], select(2, pcall(row[2])))
            end
        "#;
        for (is_client, topbar) in [
            (true, "0.5"),
            (
                false,
                "PlayerGui:GetTopbarTransparency should only be accessed from a local script.",
            ),
        ] {
            let mut dom = Dom::new();
            let workspace = dom.get_service("Workspace").unwrap();
            let gui = dom.create_by_name("PlayerGui").unwrap();
            dom.set_parent(gui, Some(workspace)).unwrap();
            let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
            rt.world_mut().is_client = is_client;
            let topbar = format!("topbar {topbar}");
            assert_eq!(
                run(&rt, calls),
                [
                    "area Argument 1 missing or nil",
                    "area cast Unable to cast null to ScreenInsets",
                    "select GuiService:Select() called with a nil value",
                    "release Unable to cast string to bool",
                    "offset Argument 1 missing or nil",
                    "offset cast Unable to cast null to int",
                    "page Argument 1 missing or nil",
                    "index Argument 1 missing or nil",
                    "index cast Unable to cast null to int",
                    topbar.as_str(),
                ]
            );
        }
    }
}
