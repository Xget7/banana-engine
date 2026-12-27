use crate::tests::*;

#[test]
fn query_descendants_matches_filters_combinators_and_pseudos() {
    expect(
        r##"
        local root = Instance.new("Folder", workspace)
        root.Name = "QueryRoot"
        local model = Instance.new("Model", root)
        model.Name = "M"
        local a = Instance.new("Part", model)
        a.Name = "Dup"
        a.Anchored = true
        a.Position = Vector3.new(0, 0, 0)
        a:SetAttribute("FuelCapacity", 75)
        local b = Instance.new("Part", model)
        b.Name = "Dup"
        b.Anchored = true
        b.CanCollide = false
        b.Position = Vector3.new(5, 0, 0)
        b:SetAttribute("OnFire", true)
        local inner = Instance.new("Model", model)
        inner.Name = "Inner"
        local c = Instance.new("Part", inner)
        c.Name = "Deep"
        c.Anchored = true
        c.Material = Enum.Material.Glass
        c.Position = Vector3.new(50, 0, 0)
        local frame = Instance.new("Frame", root)
        frame.Name = "Hud"
        frame.Rotation = 30
        frame:AddTag("UI")
        local label = Instance.new("TextLabel", frame)
        label.Name = "Title"
        label.Text = "Hi"
        label:AddTag("UI")
        local function names(list)
            local out = {}
            for i, inst in ipairs(list) do
                out[i] = inst.Name
            end
            return table.concat(out, ",")
        end
        local function check(name, actual, expected)
            print(name, actual == expected, actual)
        end
        check("name", names(root:QueryDescendants("#Dup")), "Dup,Dup")
        check("self", names(root:QueryDescendants("Folder")), "")
        check("basepart", names(root:QueryDescendants("BasePart")), "Dup,Dup,Deep")
        check("gui", names(root:QueryDescendants("GuiObject")), "Hud,Title")
        check("tag", names(root:QueryDescendants(".UI")), "Hud,Title")
        check("compound", names(root:QueryDescendants("TextLabel.UI")), "Title")
        check("prop-false", names(root:QueryDescendants("[CanCollide = false]")), "Dup")
        check("prop-true", names(root:QueryDescendants("Part[Anchored = true]")), "Dup,Dup,Deep")
        check("prop-str", names(root:QueryDescendants("[Text = Hi]")), "Title")
        check("prop-quoted", names(root:QueryDescendants('[Text = "Hi"]')), "Title")
        check("prop-enum", names(root:QueryDescendants("[Material = Glass]")), "Deep")
        check("prop-class", names(root:QueryDescendants("[ClassName = Part]")), "Dup,Dup,Deep")
        check("attr-exists", names(root:QueryDescendants("[$FuelCapacity]")), "Dup")
        check("attr-value", names(root:QueryDescendants("[$FuelCapacity = 75]")), "Dup")
        check("attr-gt", names(root:QueryDescendants("[$FuelCapacity > 70]")), "Dup")
        check("attr-onfire", names(root:QueryDescendants("[$OnFire = true]")), "Dup")
        check("attr-absent", names(root:QueryDescendants("[$Missing]")), "")
        check("num-ge", names(root:QueryDescendants("Frame[Rotation >= 30]")), "Hud")
        check("num-gt", names(root:QueryDescendants("Frame[Rotation > 30]")), "")
        check("child", names(root:QueryDescendants("Model#M > Part")), "Dup,Dup")
        check("descendant", names(root:QueryDescendants("Model#M >> Part")), "Dup,Dup,Deep")
        check("leading-child", names(root:QueryDescendants("> Model")), "M")
        check("leading-desc", names(root:QueryDescendants(">> Frame")), "Hud")
        local overlap = root:QueryDescendants("Part#Dup, #Dup")
        assert(#overlap == 4 and overlap[1] == a and overlap[2] == b)
        assert(overlap[3] == a and overlap[4] == b)
        check("list-repeat", names(root:QueryDescendants("#Deep, #Deep")), "Deep,Deep")
        check("list-nested", names(root:QueryDescendants("Part:not(#Dup, #Dup)")), "Deep")
        check("list-order", names(root:QueryDescendants("TextLabel, Frame")), "Title,Hud")
        -- The first combinator is an implicit >> below the receiver.
        check("scope", names(root:QueryDescendants("Folder >> Model >> Part")), "")
        check("multi-desc", names(root:QueryDescendants("Model >> Model >> Part")), "Deep")
        check("nested", names(root:QueryDescendants("Model > Model > Part:not(Model#M > Part)")), "Deep")
        check("not-list", names(root:QueryDescendants("Part:not([$OnFire])")), "Dup,Deep")
        check("has-desc", names(root:QueryDescendants("Model:has(Part#Deep)")), "M,Inner")
        check("has-child", names(root:QueryDescendants("Model:has(> Part#Dup)")), "M")
        check("has-not", names(root:QueryDescendants("Frame:has(> :not(Texture))")), "Hud")

        local field = Instance.new("Folder", workspace)
        local p1 = Instance.new("Part", field)
        p1.Name = "P1"
        p1.Anchored = true
        p1.Position = Vector3.new(0, 0, 0)
        local p2 = Instance.new("Part", field)
        p2.Name = "P2"
        p2.Anchored = true
        p2.Position = Vector3.new(4, 0, 0)
        local p3 = Instance.new("Part", field)
        p3.Name = "P3"
        p3.Anchored = true
        p3.Position = Vector3.new(20, 0, 0)
        check("radius", names(field:QueryDescendants("Part:in-radius(5, #P1)")), "P1,P2")

        local function invalid(selector)
            local ok, err = pcall(function()
                return root:QueryDescendants(selector)
            end)
            return not ok and string.find(tostring(err), "Invalid selector", 1, true) ~= nil
        end
        print(
            "invalid",
            invalid(""),
            invalid("Part >"),
            invalid("Part:bogus"),
            invalid(":not("),
            invalid("Part[CanCollide]"),
            invalid(":in-radius(-1, Part)"),
            invalid("Part[CanCollide = ]")
        )

        for _, selector in { "Part[", "[", "Part[]", "Part[ = 1]", "Part[Name", "Part[Name =", "Part[$", "Part[$]" } do
            print("bracket", selector, pcall(root.QueryDescendants, root, selector))
        end

        local restricted = Instance.new("Folder", workspace)
        Instance.new("Part", restricted).Name = "Probe"
        print(
            "restricted",
            #restricted:QueryDescendants("[RobloxLocked = false]"),
            #restricted:QueryDescendants("Part[RobloxLocked = false]")
        )

        local first = root:QueryDescendants("Part")
        local second = root:QueryDescendants("Part")
        print("repeat", #first, #second, first ~= second, first[1] == a, first[2] == b)
        a.Name = "Changed"
        c:AddTag("X")
        check("changed", names(root:QueryDescendants("#Dup")), "Dup")
        check("retagged", names(root:QueryDescendants(".X")), "Deep")
        "##,
        0,
        &[
            "name true Dup,Dup",
            "self true ",
            "basepart true Dup,Dup,Deep",
            "gui true Hud,Title",
            "tag true Hud,Title",
            "compound true Title",
            "prop-false true Dup",
            "prop-true true Dup,Dup,Deep",
            "prop-str true Title",
            "prop-quoted true Title",
            "prop-enum true Deep",
            "prop-class true Dup,Dup,Deep",
            "attr-exists true Dup",
            "attr-value true Dup",
            "attr-gt true Dup",
            "attr-onfire true Dup",
            "attr-absent true ",
            "num-ge true Hud",
            "num-gt true ",
            "child true Dup,Dup",
            "descendant true Dup,Dup,Deep",
            "leading-child true M",
            "leading-desc true Hud",
            "list-repeat true Deep,Deep",
            "list-nested true Deep",
            "list-order true Title,Hud",
            "scope true ",
            "multi-desc true Deep",
            "nested true Deep",
            "not-list true Dup,Deep",
            "has-desc true M,Inner",
            "has-child true M",
            "has-not true Hud",
            "radius true P1,P2",
            "invalid true true true true true true true",
            "bracket Part[ false Expected identifier for a property name",
            "bracket [ false Expected identifier for a property name",
            "bracket Part[] false Expected identifier for a property name",
            "bracket Part[ = 1] false Expected identifier for a property name",
            "bracket Part[Name false comparison operator expected after property name",
            "bracket Part[Name = false Expected a property value",
            "bracket Part[$ false Expected identifier for an attribute name",
            "bracket Part[$] false Expected identifier for an attribute name",
            "restricted 0 0",
            "repeat 3 3 true true true",
            "changed true Dup",
            "retagged true Deep",
        ],
    );
}

#[test]
fn instance_queries_validate_members_and_selectors() {
    expect(
        r##"
        local f = Instance.new("Frame")
        for _, method in {"GetStyled", "IsPropertyModified", "GetStyledPropertyChangedSignal", "QueryDescendants"} do
            Instance.new("Folder", f).Name = method
            assert(type(f[method]) == "function")
            assert(not pcall(f[method], f, {}))
            assert(not pcall(f[method], f))
            if method ~= "QueryDescendants" then
                assert(not pcall(f[method], f, "Destroy"))
                assert(not pcall(f[method], f, "RobloxLocked"))
            end
        end
        assert(not pcall(f.GetStyled, f, "Name", "::Folder"))
        local a = Instance.new("Folder", f)
        a.Name = 'Apple, "juice"]'
        a:SetAttribute("Active", false)
        assert(f:QueryDescendants('[Name = "Apple, \\"juice\\"]"][$Active]')[1] == a)
        assert(#f:QueryDescendants('[$Active = "false"]') == 0)
        assert(#f:QueryDescendants("[$Active = false]") == 1)
        for _, invalid in {"Folder,", "Folder]", "Folder:has(Part,)", "Folder#X#Y", "Folder > > Part"} do
            assert(not pcall(f.QueryDescendants, f, invalid), invalid)
        end
        assert(#f:QueryDescendants("Folder") == 5)
        print("ok")
        "##,
        0,
        &["ok"],
    );
}
