use mlua::Lua;
use rook_dom::InstanceId;
use rook_types::Value;

use super::RawMethod;
use crate::api::methods::{mutate, ret_instance};
use crate::runtime::ctx::args::Args;
use crate::runtime::ctx::{ApiResult, Outcome};

pub(crate) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("ChatWindowConfiguration", "DeriveNewMessageProperties") => derive_new_message_properties,
        _ => return None,
    })
}

fn derive_new_message_properties(lua: &Lua, this: InstanceId, _: &Args) -> ApiResult<Outcome> {
    let derived = mutate(lua, |w| {
        let derived = w.dom.create_by_name("ChatWindowMessageProperties")?;
        if let Some(font) = w.dom.font_property(this, "FontFace") {
            w.dom
                .set_property_by_name(derived, "FontFace", Value::Font(font))?;
        }
        if let Some(color) = w.dom.color3_property(this, "TextColor3") {
            w.dom
                .set_property_by_name(derived, "TextColor3", Value::Color3(color))?;
        }
        if let Some(size) = w.dom.number_property(this, "TextSize") {
            w.dom
                .set_property_by_name(derived, "TextSize", Value::Int64(size as i64))?;
        }
        if let Some(color) = w.dom.color3_property(this, "TextStrokeColor3") {
            w.dom
                .set_property_by_name(derived, "TextStrokeColor3", Value::Color3(color))?;
        }
        if let Some(transparency) = w.dom.number_property(this, "TextStrokeTransparency") {
            w.dom.set_property_by_name(
                derived,
                "TextStrokeTransparency",
                Value::Float64(transparency),
            )?;
        }
        Ok(derived)
    })?;
    ret_instance(lua, Some(derived))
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

    fn runtime(client: bool) -> Runtime {
        let mut dom = Dom::new();
        let service = dom.get_service("TextChatService").unwrap();
        let config = dom.create_by_name("ChatWindowConfiguration").unwrap();
        dom.set_parent(config, Some(service)).unwrap();
        let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
        rt.world_mut().is_client = client;
        rt
    }

    #[test]
    fn a_derived_message_properties_copies_the_window_appearance() {
        let rt = runtime(false);
        let out = run(
            &rt,
            r#"
            local chat = game:GetService("TextChatService")
            local config = chat:FindFirstChildOfClass("ChatWindowConfiguration")
            config.FontFace = Font.fromEnum(Enum.Font.SourceSans)
            config.TextColor3 = Color3.fromRGB(10, 20, 30)
            config.TextSize = 24
            config.TextStrokeColor3 = Color3.fromRGB(40, 50, 60)
            config.TextStrokeTransparency = 0.25
            local p = config:DeriveNewMessageProperties()
            print(p.ClassName, p.Name, p.Parent == nil, p:IsA("ChatWindowMessageProperties"), p:IsA("TextChatMessageProperties"), p:IsA("Instance"))
            print(p.FontFace == config.FontFace, p.TextColor3 == config.TextColor3, p.TextSize == config.TextSize, p.TextStrokeColor3 == config.TextStrokeColor3, p.TextStrokeTransparency == config.TextStrokeTransparency)
            print(p.FontFace == Font.fromEnum(Enum.Font.SourceSans), p.TextColor3 == Color3.fromRGB(10, 20, 30), p.TextSize == 24, p.TextStrokeColor3 == Color3.fromRGB(40, 50, 60), p.TextStrokeTransparency == 0.25)
            print(p.PrefixTextProperties == nil, p.PrefixText == "", p.Text == "", p.Translation == "")
            "#,
        );
        assert_eq!(
            out,
            [
                "ChatWindowMessageProperties ChatWindowMessageProperties true true true true",
                "true true true true true",
                "true true true true true",
                "true true true true",
            ]
        );
    }

    #[test]
    fn a_derived_message_properties_is_separate_from_the_window_and_other_derivations() {
        let rt = runtime(false);
        let out = run(
            &rt,
            r#"
            local config = game:GetService("TextChatService"):FindFirstChildOfClass("ChatWindowConfiguration")
            config.TextColor3 = Color3.fromRGB(10, 20, 30)
            local a = config:DeriveNewMessageProperties()
            local b = config:DeriveNewMessageProperties()
            print(a ~= b)
            a.TextColor3 = Color3.fromRGB(1, 2, 3)
            print(config.TextColor3 == Color3.fromRGB(10, 20, 30), b.TextColor3 == Color3.fromRGB(10, 20, 30))
            config.TextColor3 = Color3.fromRGB(40, 50, 60)
            print(a.TextColor3 == Color3.fromRGB(1, 2, 3), b.TextColor3 == Color3.fromRGB(10, 20, 30))
            a.TextSize = 30
            print(config.TextSize, b.TextSize)
            "#,
        );
        assert_eq!(out, ["true", "true true", "true true", "14 14"]);
    }

    #[test]
    fn message_properties_defaults_are_typed() {
        let rt = runtime(false);
        let out = run(
            &rt,
            r#"
            local config = game:GetService("TextChatService"):FindFirstChildOfClass("ChatWindowConfiguration")
            local p = config:DeriveNewMessageProperties()
            print(p.FontFace == Font.fromEnum(Enum.Font.GothamMedium), p.TextColor3 == Color3.new(1, 1, 1), p.TextSize, p.TextStrokeColor3 == Color3.new(0, 0, 0), p.TextStrokeTransparency)
            print(p.PrefixTextProperties == nil, p.PrefixText == "", p.Text == "", p.Translation == "")
            "#,
        );
        assert_eq!(out, ["true true 14 true 0.5", "true true true true"]);
    }

    #[test]
    fn a_value_that_is_no_number_written_to_a_number_is_zero_within_the_propertys_limits() {
        let rt = runtime(false);
        let out = run(
            &rt,
            r#"
            local window = game:GetService("TextChatService"):FindFirstChildOfClass("ChatWindowConfiguration"):DeriveNewMessageProperties()
            local bubble = Instance.new("BubbleChatMessageProperties")
            for _, row in {
                { window, "TextSize" },
                { window, "TextStrokeTransparency" },
                { bubble, "BackgroundTransparency" },
                { bubble, "TextSize" },
            } do
                local object, property = row[1], row[2]
                local after = {}
                for _, value in { newproxy(), {}, "sweep", Vector3.one, print, 9 } do
                    object[property] = 0.5
                    object[property] = value
                    table.insert(after, object[property])
                end
                print(property, table.concat(after, " "))
            end
            "#,
        );
        assert_eq!(
            out,
            [
                "TextSize 1 1 1 1 1 9",
                "TextStrokeTransparency 0 0 0 0 0 1",
                "BackgroundTransparency 0 0 0 0 0 9",
                "TextSize 0 0 0 0 0 9",
            ]
        );
    }

    #[test]
    fn a_client_derives_message_properties_too() {
        let rt = runtime(true);
        let out = run(
            &rt,
            r#"
            local config = game:GetService("TextChatService"):FindFirstChildOfClass("ChatWindowConfiguration")
            config.TextSize = 20
            local p = config:DeriveNewMessageProperties()
            print(p.ClassName, p.TextSize, p:IsA("ChatWindowMessageProperties"))
            "#,
        );
        assert_eq!(out, ["ChatWindowMessageProperties 20 true"]);
    }

    #[test]
    fn derive_checks_its_self_and_the_class_denials() {
        let rt = runtime(false);
        let out = run(
            &rt,
            r#"
            local chat = game:GetService("TextChatService")
            local config = chat:FindFirstChildOfClass("ChatWindowConfiguration")
            local function check(f)
                local ok, err = pcall(f)
                print(ok, err)
            end
            check(function() return config.DeriveNewMessageProperties(workspace) end)
            check(function() return workspace:DeriveNewMessageProperties() end)
            check(function() return chat:DeriveNewMessageProperties() end)
            check(function() return Instance.new("ChatWindowMessageProperties") end)
            check(function() config.AbsolutePosition = Vector2.new(1, 2) end)
            check(function() config.AbsoluteSize = Vector2.new(1, 2) end)
            print(config.AbsolutePosition == Vector2.new(0, 0), config.AbsoluteSize == Vector2.new(0, 0))
            check(function() return config:DeriveNewMessageProperties(1, "x") end)
            "#,
        );
        assert_eq!(
            out,
            [
                "false Expected ':' not '.' calling member function DeriveNewMessageProperties",
                "false DeriveNewMessageProperties is not a valid member of Workspace \"Workspace\"",
                "false DeriveNewMessageProperties is not a valid member of TextChatService \"TextChatService\"",
                "false Unable to create an Instance of type \"ChatWindowMessageProperties\"",
                "false Unable to assign property AbsolutePosition. Property is read only",
                "false Unable to assign property AbsoluteSize. Property is read only",
                "true true",
                "true ChatWindowMessageProperties",
            ]
        );
    }
}
