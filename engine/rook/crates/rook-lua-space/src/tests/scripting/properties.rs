use crate::tests::*;

#[test]
fn a_part_reports_its_physical_extents_mass_and_resize_limits() {
    expect(
        r#"
        local part = Instance.new("Part")
        part.Size = Vector3.new(2, 4, 6)
        part.CFrame = CFrame.new(1, 2, 3) * CFrame.Angles(0, math.pi / 2, 0)
        part.Material = Enum.Material.Slate
        print(part.ExtentsSize, part.ExtentsCFrame == part.CFrame)
        print(part.Mass == part:GetMass(), part.CenterOfMass)
        print(part.ResizeIncrement, part.ResizeableFaces)
        print(part.CurrentPhysicalProperties == PhysicalProperties.new(Enum.Material.Slate))
        part.CustomPhysicalProperties = PhysicalProperties.new(2, 0.5, 0.25, 3, 4)
        print(part.CurrentPhysicalProperties == part.CustomPhysicalProperties)
        print(string.format("%.2f", part.SpecificGravity))
        local truss = Instance.new("TrussPart")
        truss.Size = Vector3.new(2, 10, 2)
        print(truss.ResizeIncrement, truss.ResizeableFaces)
        print(pcall(function() part.ExtentsSize = Vector3.one end))
        "#,
        0,
        &[
            "2, 4, 6 true",
            "true 0, 0, 0",
            "1 Right, Top, Back, Left, Bottom, Front",
            "true",
            "true",
            "2.70",
            "2 Top, Bottom",
            "false Unable to assign property ExtentsSize. Property is read only",
        ],
    );
}

#[test]
fn a_capsule_part_keeps_its_shape_and_counts_as_a_block() {
    expect(
        r#"
        local part = Instance.new("Part")
        part.Shape = Enum.PartType.Capsule
        part.Size = Vector3.new(8, 4, 4)
        part.Anchored = true
        part.Parent = workspace
        local hit = workspace:Raycast(Vector3.new(3.6, 30, 1.8), Vector3.new(0, -60, 0))
        print(part.Shape.Name, part.Size, math.floor(part:GetMass() * 10 + 0.5) / 10, hit.Position.Y)
        "#,
        0,
        &["Capsule 8, 4, 4 89.6 2"],
    );
}
