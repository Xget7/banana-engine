use crate::tests::*;

#[test]
fn reflection_service_queries_classes() {
    expect(
        r#"
        local service = game:GetService("ReflectionService")
        print(service.ClassName, service.Name)
        local part = service:GetClass("Part")
        print(part.Name, part.Superclass, typeof(part.Serialized), part.Display.Category)
        print(part.Permits ~= nil, #part.Subclasses > 0)
        print(service:GetClass("NoSuchClass"))
        print(service:GetClass("Part", { IsA = "Instance" }).Name)
        print(service:GetClass("Part", { IsA = "Workspace" }))
        print(service:GetClass("Part", { ExcludeDisplay = true }).Display)
        local workspaceClass = service:GetClass("Workspace")
        print(workspaceClass.Permits.GetService ~= nil, workspaceClass.Permits.New)
        "#,
        0,
        &[
            "ReflectionService ReflectionService",
            "Part FormFactorPart boolean General",
            "true true",
            "nil",
            "Part",
            "nil",
            "nil",
            "true nil",
        ],
    );
}

#[test]
fn reflection_service_lists_classes_with_isa_filter() {
    expect(
        r#"
        local service = game:GetService("ReflectionService")
        local classes = service:GetClasses({ IsA = "BasePart" })
        local names = {}
        for _, c in classes do names[c.Name] = true end
        print(#classes > 0, names.Part == true, names.Workspace == nil)
        print(#service:GetClasses({ IsA = "NoSuchClass" }))
        "#,
        0,
        &["true true true", "0"],
    );
}

#[test]
fn reflection_service_lists_events() {
    expect(
        r#"
        local service = game:GetService("ReflectionService")
        local childAdded
        for _, e in service:GetEventsOfClass("Instance") do
            if e.Name == "ChildAdded" then childAdded = e end
        end
        print(childAdded.Owner, #childAdded.Parameters, childAdded.Parameters[1].Name)
        print(childAdded.Parameters[1].Type.Name, childAdded.Parameters[1].Type, typeof(childAdded.Permits))
        local inherited = false
        for _, e in service:GetEventsOfClass("Part", { ExcludeInherited = true }) do
            if e.Name == "ChildAdded" then inherited = true end
        end
        print(inherited)
        print(service:GetEventsOfClass("NoSuchClass"))
        "#,
        0,
        &["Instance 1 child", "nil Instance table", "false", "nil"],
    );
}

#[test]
fn reflection_service_lists_methods() {
    expect(
        r#"
        local service = game:GetService("ReflectionService")
        local find
        for _, m in service:GetMethodsOfClass("Instance") do
            if m.Name == "FindFirstChild" then find = m end
        end
        print(find.Owner, find.ReturnType.Name, find.ReturnType.Category, find.ReleaseState, find.CanYield)
        print(find.Parameters[1].Name, find.Parameters[1].Type.Name)
        print(find.ReturnType, find.Parameters[1].Type)
        local wait
        for _, m in service:GetMethodsOfClass("Instance") do
            if m.Name == "WaitForChild" then wait = m end
        end
        print(wait.CanYield)
        local inherited = false
        for _, m in service:GetMethodsOfClass("Part", { ExcludeInherited = true }) do
            if m.Name == "FindFirstChild" then inherited = true end
        end
        print(inherited)
        print(service:GetMethodsOfClass("NoSuchClass"))
        "#,
        0,
        &[
            "Instance nil nil Stable nil",
            "name nil",
            "Instance string",
            "true",
            "false",
            "nil",
        ],
    );
}

#[test]
fn reflection_service_lists_properties() {
    expect(
        r#"
        local service = game:GetService("ReflectionService")
        local anchored
        for _, p in service:GetPropertiesOfClass("Part") do
            if p.Name == "Anchored" then anchored = p end
        end
        print(anchored.Owner, anchored.Type.Name, anchored.Type, anchored.Serialized)
        local inherited = false
        for _, p in service:GetPropertiesOfClass("Part", { ExcludeInherited = true }) do
            if p.Name == "Anchored" then inherited = true end
        end
        print(inherited)
        local locked = false
        for _, p in service:GetPropertiesOfClass("Instance") do
            if p.Name == "RobloxLocked" then locked = true end
        end
        print(locked)
        print(service:GetPropertiesOfClass("NoSuchClass"))
        "#,
        0,
        &["BasePart nil bool true", "false", "false", "nil"],
    );
}

#[test]
fn reflection_service_restricted_methods_are_denied() {
    expect(
        r#"
        local service = game:GetService("ReflectionService")
        local ok, err = pcall(function() service:GetPropertyNames("Part") end)
        print(ok, string.find(err, "lacking capability RobloxScript", 1, true) ~= nil)
        local ok2, err2 = pcall(function() service:GetStyledPropertyNames("Part") end)
        print(ok2, string.find(err2, "lacking capability RobloxScript", 1, true) ~= nil)
        local hidden = false
        for _, m in service:GetMethodsOfClass("ReflectionService") do
            if m.Name == "GetPropertyNames" or m.Name == "GetStyledPropertyNames" then hidden = true end
        end
        print(hidden)
        "#,
        0,
        &["false true", "false true", "false"],
    );
}

#[test]
fn reflection_service_results_are_isolated() {
    expect(
        r#"
        local service = game:GetService("ReflectionService")
        local first = service:GetClass("Part")
        local second = service:GetClass("Part")
        first.Name = "changed"
        first.Subclasses[1] = "changed"
        print(second.Name ~= "changed", second.Subclasses[1] ~= "changed")
        local list = service:GetClasses({ IsA = "BasePart" })
        list[1].Name = "changed"
        local again = service:GetClasses({ IsA = "BasePart" })
        print(again[1].Name ~= "changed")
        "#,
        0,
        &["true true", "true"],
    );
}

#[test]
fn reflection_service_validates_arguments() {
    expect(
        r#"
        local service = game:GetService("ReflectionService")
        print(select(2, pcall(function() service:GetClass() end)))
        print(select(2, pcall(function() service:GetEventsOfClass() end)))
        print(select(2, pcall(function() service:GetMethodsOfClass(nil) end)))
        print(select(2, pcall(function() service:GetPropertiesOfClass() end)))
        print(select(2, pcall(function() service:GetClass("Part", 5) end)))
        print(select(2, pcall(function() service:GetClass("Part", { IsA = 5 }) end)))
        print(select(2, pcall(function() service:GetClasses({ IsA = true }) end)))
        print(select(2, pcall(function() service:GetPropertiesOfClass("Part", { ExcludeInherited = 5 }) end)))
        "#,
        0,
        &[
            "Argument 2 missing or nil",
            "Argument 2 missing or nil",
            "Argument 2 missing or nil",
            "Argument 2 missing or nil",
            "Unable to cast double to Dictionary",
            "ReflectionClassFilter's IsA field is expected to be type string",
            "ReflectionClassFilter's IsA field is expected to be type string",
            "Unable to cast double to bool",
        ],
    );
}
