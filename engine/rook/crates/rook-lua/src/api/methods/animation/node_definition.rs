//! AnimationNodeDefinition's ordered input pins. The list lives in the
//! hidden, non-scriptable `InputPinData` BinaryString so it travels with
//! the instance; Studio's encoding of that property is unknown, so Rook
//! writes its own (see docs/behavior/animation/animation-node-definition.md).

use mlua::{Lua, Value as LuaValue};
use rbx_types::BinaryString;
use rook_dom::{Dom, DomError, InstanceId};
use rook_reflection::PropertyId;
use rook_types::Value;

use super::RawMethod;
use crate::api::methods::mutate;
use crate::runtime::ctx::args::{Args, format_number, type_name};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::runtime::signal::SignalKey;
use crate::runtime::threads::fire;

const PINS_PROPERTY: &str = "InputPinData";
const MAGIC: &[u8; 4] = b"RNP1";
const COUNT_BYTES: usize = 8;
const LENGTH_BYTES: usize = 4;

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    if owner != "AnimationNodeDefinition" {
        return None;
    }
    Some(match name {
        "AddInputPin" => add_input_pin,
        "GetOrderedInputPinNames" => get_ordered_input_pin_names,
        "RemoveInputPin" => remove_input_pin,
        "SetOrderedInputPinNames" => set_ordered_input_pin_names,
        _ => return None,
    })
}

fn read_pins(dom: &Dom, id: InstanceId) -> Vec<String> {
    let Some(bytes) = dom.binary_property(id, PINS_PROPERTY) else {
        return Vec::new();
    };
    let Some(rest) = bytes.strip_prefix(MAGIC) else {
        return Vec::new();
    };
    let Some((count, mut rest)) = rest.split_first_chunk::<COUNT_BYTES>() else {
        return Vec::new();
    };
    let count = u64::from_le_bytes(*count);
    let Ok(count) = usize::try_from(count) else {
        return Vec::new();
    };
    let mut pins = Vec::with_capacity(count.min(rest.len() / LENGTH_BYTES));
    for _ in 0..count {
        let Some((len, after)) = rest.split_first_chunk::<LENGTH_BYTES>() else {
            return Vec::new();
        };
        let len = u32::from_le_bytes(*len) as usize;
        if after.len() < len {
            return Vec::new();
        }
        let (name, after) = after.split_at(len);
        let Ok(name) = std::str::from_utf8(name) else {
            return Vec::new();
        };
        pins.push(name.to_owned());
        rest = after;
    }
    if !rest.is_empty() {
        return Vec::new();
    }
    pins
}

fn write_pins(dom: &mut Dom, id: InstanceId, pins: &[String]) -> Result<(), DomError> {
    let size = pins
        .iter()
        .map(|pin| pin.len() + LENGTH_BYTES)
        .sum::<usize>();
    let mut bytes = Vec::with_capacity(MAGIC.len() + COUNT_BYTES + size);
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&(pins.len() as u64).to_le_bytes());
    for pin in pins {
        bytes.extend_from_slice(&(pin.len() as u32).to_le_bytes());
        bytes.extend_from_slice(pin.as_bytes());
    }
    dom.set_property_by_name(
        id,
        PINS_PROPERTY,
        Value::BinaryString(BinaryString::from(bytes)),
    )
}

pub(crate) fn set_node_type(dom: &mut Dom, id: InstanceId, node_type: u32) -> Result<(), DomError> {
    let before = dom.enum_property(id, "NodeType");
    let kept = dom.enum_item_property(id, "NodeType") == Some("InvalidNode")
        && !read_pins(dom, id).is_empty();
    dom.set_property_by_name(id, "NodeType", Value::Enum(node_type))?;
    if before == Some(node_type) || kept {
        return Ok(());
    }
    write_pins(dom, id, &default_pins(dom, id))
}

fn default_pins(dom: &Dom, id: InstanceId) -> Vec<String> {
    let names: &[&str] = match dom.enum_item_property(id, "NodeType") {
        Some("AddNode") => &["Base", "Additive"],
        Some("OverNode") => &["Base", "Over"],
        Some("GraphOutput" | "MaskNode" | "SpeedNode") => &["Pose"],
        Some("SubtractNode") => &["A", "B"],
        Some("OneShotNode") => &["Base", "OneShot"],
        Some("CompositeNode") => &["Base"],
        _ => &[],
    };
    names.iter().map(|&name| name.to_owned()).collect()
}

pub(crate) fn resets_pins(dom: &Dom, id: InstanceId, property: PropertyId) -> bool {
    dom.class_name(id) == "AnimationNodeDefinition"
        && dom.database().property(property).name == "NodeType"
        && read_pins(dom, id) == default_pins(dom, id)
}

pub(crate) fn holds_pins(dom: &Dom, id: InstanceId, property: PropertyId) -> bool {
    dom.class_name(id) == "AnimationNodeDefinition"
        && dom.database().property(property).name == PINS_PROPERTY
}

fn pin_arg(a: &Args, i: usize) -> ApiResult<String> {
    a.string(i)
}

fn fire_pins_changed(lua: &Lua, id: InstanceId) {
    fire(lua, &SignalKey::event(id, "InputPinsChanged"), &[]);
}

fn add_input_pin(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let pin = pin_arg(a, 0)?;
    mutate(lua, |w| {
        let mut pins = read_pins(&w.dom, this);
        pins.push(pin);
        write_pins(&mut w.dom, this, &pins)
    })?;
    fire_pins_changed(lua, this);
    Outcome::ret(lua, ())
}

fn get_ordered_input_pin_names(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let pins = with_world(lua, |w| read_pins(&w.dom, this));
    let list = lua.create_table_with_capacity(pins.len(), 0)?;
    for (index, pin) in pins.into_iter().enumerate() {
        list.raw_set(index + 1, pin)?;
    }
    Outcome::ret(lua, list)
}

fn remove_input_pin(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let pin = pin_arg(a, 0)?;
    mutate(lua, |w| {
        let mut pins = read_pins(&w.dom, this);
        let Some(index) = pins.iter().position(|name| name == &pin) else {
            return Ok(());
        };
        pins.remove(index);
        write_pins(&mut w.dom, this, &pins)
    })?;
    fire_pins_changed(lua, this);
    Outcome::ret(lua, ())
}

fn set_ordered_input_pin_names(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let LuaValue::Table(list) = a.get(0) else {
        return Err(a.wrong(0, "Array"));
    };
    let mut pins = Vec::new();
    for value in list.clone().sequence_values::<LuaValue>() {
        let pin = match value? {
            LuaValue::String(s) => s.to_string_lossy(),
            LuaValue::Integer(n) => n.to_string(),
            LuaValue::Number(n) => format_number(n),
            LuaValue::Table(t) if t.is_empty() => return Outcome::ret(lua, ()),
            other => {
                return Err(ScriptError(format!(
                    "invalid argument #1 to 'SetOrderedInputPinNames' (string expected, got {})",
                    type_name(&other)
                )));
            }
        };
        pins.push(pin);
    }
    mutate(lua, |w| write_pins(&mut w.dom, this, &pins))?;
    fire_pins_changed(lua, this);
    Outcome::ret(lua, ())
}

#[cfg(test)]
mod tests {
    use rook_dom::Dom;

    use crate::Runtime;
    use crate::runtime::scheduler::Clock;
    use crate::runtime::world::MessageType;

    fn run(source: &str) -> Vec<String> {
        let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        let workspace = rt.world().dom.find_service("Workspace").unwrap();
        let script = rt.world_mut().dom.create_by_name("Script").unwrap();
        rt.world_mut()
            .dom
            .set_name(script, "Script".into())
            .unwrap();
        rt.world_mut()
            .dom
            .set_parent(script, Some(workspace))
            .unwrap();
        rt.run_source("Workspace.Script", source, Some(script))
            .unwrap();
        rt.take_log()
            .into_iter()
            .map(|entry| match entry.kind {
                MessageType::Error => format!("ERR {}", entry.message),
                MessageType::Warning => format!("WARN {}", entry.message),
                _ => entry.message,
            })
            .collect()
    }

    #[test]
    fn pins_keep_order_duplicates_and_return_copies() {
        let out = run(r#"
            local node = Instance.new("AnimationNodeDefinition")
            print("class", node.ClassName)
            print("empty", #node:GetOrderedInputPinNames())
            node:AddInputPin("Walk")
            node:AddInputPin("Run")
            node:AddInputPin("Walk")
            local names = node:GetOrderedInputPinNames()
            print("added", table.concat(names, ","))
            names[1] = "Changed"
            print("copy", table.concat(node:GetOrderedInputPinNames(), ","))
            node:RemoveInputPin("Walk")
            print("first removed", table.concat(node:GetOrderedInputPinNames(), ","))
            node:RemoveInputPin("Missing")
            print("missing removed", table.concat(node:GetOrderedInputPinNames(), ","))
            node:SetOrderedInputPinNames({"B", "A", "B"})
            print("set", table.concat(node:GetOrderedInputPinNames(), ","))
            node:SetOrderedInputPinNames({})
            print("cleared", #node:GetOrderedInputPinNames())
            "#);
        assert_eq!(
            out,
            [
                "class AnimationNodeDefinition",
                "empty 0",
                "added Walk,Run,Walk",
                "copy Walk,Run,Walk",
                "first removed Run,Walk",
                "missing removed Run,Walk",
                "set B,A,B",
                "cleared 0",
            ]
        );
    }

    #[test]
    fn pins_changed_fires_for_every_pin_call() {
        let out = run(r#"
            local node = Instance.new("AnimationNodeDefinition")
            local events = 0
            local connection = node.InputPinsChanged:Connect(function()
                events += 1
            end)
            node:AddInputPin("A")
            node:AddInputPin("A")
            node:RemoveInputPin("Missing")
            node:RemoveInputPin("A")
            node:SetOrderedInputPinNames({"X", "Y"})
            node:SetOrderedInputPinNames({"X", "Y"})
            node:SetOrderedInputPinNames({})
            connection:Disconnect()
            node:AddInputPin("Z")
            print("events", events)
            print("after disconnect", table.concat(node:GetOrderedInputPinNames(), ","))
            "#);
        assert_eq!(out, ["events 7", "after disconnect Z"]);
    }

    #[test]
    fn a_list_holding_a_table_changes_nothing_and_fires_nothing() {
        let out = run(r#"
            local node = Instance.new("AnimationNodeDefinition")
            local events = 0
            node.InputPinsChanged:Connect(function() events += 1 end)
            node:SetOrderedInputPinNames({"A", {}})
            print(events, #node:GetOrderedInputPinNames())
            "#);
        assert_eq!(out, ["0 0"]);
    }

    #[test]
    fn changing_the_node_type_clears_the_pins() {
        let out = run(r#"
            local node = Instance.new("AnimationNodeDefinition")
            node:SetOrderedInputPinNames({"One"})
            node.NodeType = Enum.AnimationNodeType.ClipNode
            print("clip", table.concat(node:GetOrderedInputPinNames(), ","))
            node.NodeType = node.NodeType
            print("same", table.concat(node:GetOrderedInputPinNames(), ","))
            node.NodeType = Enum.AnimationNodeType.SequenceNode
            print("changed", node.NodeType.Name, #node:GetOrderedInputPinNames())
            node:AddInputPin("After")
            print("after", table.concat(node:GetOrderedInputPinNames(), ","))
            "#);
        assert_eq!(
            out,
            [
                "clip One",
                "same One",
                "changed SequenceNode 0",
                "after After",
            ]
        );
    }

    #[test]
    fn a_node_type_that_clears_the_pins_reports_it_once_after_the_property() {
        let out = run(r#"
            local node = Instance.new("AnimationNodeDefinition")
            node:AddInputPin("One")
            local events = {}
            local function report(name)
                table.insert(events, name .. ":" .. node.NodeType.Name .. ":" .. #node:GetOrderedInputPinNames())
            end
            node.InputPinsChanged:Connect(function() report("pins") end)
            node.Changed:Connect(function(name)
                if name == "NodeType" then report(name) end
            end)
            node:GetPropertyChangedSignal("NodeType"):Connect(function() report("signal") end)
            local function set(name)
                events = {}
                node.NodeType = Enum.AnimationNodeType[name]
                print(name, table.concat(events, " "))
            end
            set("ClipNode")
            set("ClipNode")
            set("SequenceNode")
            set("SequenceNode")
            set("SelectNode")
            "#);
        assert_eq!(
            out,
            [
                "ClipNode NodeType:ClipNode:1 signal:ClipNode:1",
                "ClipNode ",
                "SequenceNode pins:SequenceNode:0 NodeType:SequenceNode:0 signal:SequenceNode:0",
                "SequenceNode ",
                "SelectNode pins:SelectNode:0 NodeType:SelectNode:0 signal:SelectNode:0",
            ]
        );
    }

    #[test]
    fn a_node_type_brings_its_own_pins_except_over_pins_set_before_any_type() {
        let out = run(r#"
            local function pins(node)
                return "[" .. table.concat(node:GetOrderedInputPinNames(), " ") .. "]"
            end
            for _, name in { "AddNode", "SubtractNode", "SpeedNode", "ClipNode" } do
                local node = Instance.new("AnimationNodeDefinition")
                node:SetOrderedInputPinNames({ "One", "Two" })
                node.NodeType = Enum.AnimationNodeType[name]
                local kept = pins(node)
                node.NodeType = Enum.AnimationNodeType.OverNode
                node:SetOrderedInputPinNames({ "One", "Two" })
                node.NodeType = Enum.AnimationNodeType[name]
                local after = pins(node)
                local fresh = Instance.new("AnimationNodeDefinition")
                fresh.NodeType = Enum.AnimationNodeType[name]
                print(name, kept, after, pins(fresh))
            end
            "#);
        assert_eq!(
            out,
            [
                "AddNode [One Two] [Base Additive] [Base Additive]",
                "SubtractNode [One Two] [A B] [A B]",
                "SpeedNode [One Two] [Pose] [Pose]",
                "ClipNode [One Two] [] []",
            ]
        );
    }

    #[test]
    fn pins_are_per_instance_and_follow_the_instance_lifecycle() {
        let out = run(r#"
            local a = Instance.new("AnimationNodeDefinition")
            local b = Instance.new("AnimationNodeDefinition")
            a:AddInputPin("A")
            print("independent", #a:GetOrderedInputPinNames(), #b:GetOrderedInputPinNames())
            local copy = a:Clone()
            print("clone", table.concat(copy:GetOrderedInputPinNames(), ","))
            a:SetOrderedInputPinNames({"A", "B"})
            print(
                "after change",
                table.concat(a:GetOrderedInputPinNames(), ","),
                table.concat(copy:GetOrderedInputPinNames(), ",")
            )
            a:Destroy()
            print(
                "destroyed handle",
                table.concat(a:GetOrderedInputPinNames(), ","),
                table.concat(copy:GetOrderedInputPinNames(), ",")
            )
            local fresh = Instance.new("AnimationNodeDefinition")
            print("fresh", #fresh:GetOrderedInputPinNames())
            "#);
        assert_eq!(
            out,
            [
                "independent 1 0",
                "clone A",
                "after change A,B A",
                "destroyed handle A,B A",
                "fresh 0",
            ]
        );
    }

    #[test]
    fn access_keeps_the_pinned_restrictions() {
        let out = run(r#"
            local node = Instance.new("AnimationNodeDefinition")
            local function read(name)
                local ok, value = pcall(function() return node[name] end)
                return ok, value
            end
            local function write(name, value)
                local ok, err = pcall(function() node[name] = value end)
                return ok, err
            end
            print("nodeid read", read("NodeId"))
            print("nodeid write", write("NodeId", "x"))
            print("inputpindata read", read("InputPinData"))
            print("inputpindata write", write("InputPinData", "x"))
            print("nodetype", typeof(node.NodeType))
            print(
                "methods",
                type(node.AddInputPin),
                type(node.GetOrderedInputPinNames),
                type(node.RemoveInputPin),
                type(node.SetOrderedInputPinNames)
            )
            print("event", type(node.InputPinsChanged))
            "#);
        assert_eq!(
            out,
            [
                "nodeid read false The current thread cannot read 'NodeId' (lacking capability RobloxScript)",
                "nodeid write false The current thread cannot write 'NodeId' (lacking capability RobloxScript)",
                "inputpindata read false InputPinData is not a valid member of AnimationNodeDefinition \"Instance\"",
                "inputpindata write false InputPinData is not a valid member of AnimationNodeDefinition \"Instance\"",
                "nodetype EnumItem",
                "methods function function function function",
                "event userdata",
            ]
        );
    }

    #[test]
    fn arguments_and_callers_follow_the_declaration() {
        let out = run(r#"
            local node = Instance.new("AnimationNodeDefinition")
            local function call(f)
                local ok, err = pcall(f)
                return ok, err
            end
            print("missing add", call(function() node:AddInputPin() end))
            print("bad add", call(function() node:AddInputPin({}) end))
            print("missing remove", call(function() node:RemoveInputPin() end))
            print("bad set", call(function() node:SetOrderedInputPinNames("x") end))
            print("bad set nil", call(function() node:SetOrderedInputPinNames(nil) end))
            print("bad set dictionary", call(function() node:SetOrderedInputPinNames({ A = 1 }) end))
            node:SetOrderedInputPinNames({"kept"})
            local events = 0
            node.InputPinsChanged:Connect(function() events += 1 end)
            print("table element", call(function() node:SetOrderedInputPinNames({"ok", {}}) end))
            print("unchanged", events, table.concat(node:GetOrderedInputPinNames(), ","))
            print("numbers", call(function() node:SetOrderedInputPinNames({1, 2.5}) end))
            print("ordered", table.concat(node:GetOrderedInputPinNames(), ","))
            print("wrong caller", call(function() node.AddInputPin(workspace, "x") end))
            "#);
        assert_eq!(
            out,
            [
                "missing add false Argument 1 missing or nil",
                "bad add true nil",
                "missing remove false Argument 1 missing or nil",
                "bad set false Unable to cast string to Array",
                "bad set nil false Argument 1 missing or nil",
                "bad set dictionary false Unable to cast Dictionary to Array",
                "table element true nil",
                "unchanged 0 kept",
                "numbers true nil",
                "ordered 1,2.5",
                "wrong caller false Expected ':' not '.' calling member function AddInputPin",
            ]
        );
    }
}
