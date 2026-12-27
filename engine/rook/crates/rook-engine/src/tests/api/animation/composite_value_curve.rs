use crate::tests::api::*;

#[test]
fn composite_value_curve_defaults_without_creating_components() {
    expect(
        r#"
        local c = Instance.new("CompositeValueCurve")
        print("type", c.CurveType)
        print("default", #c:GetComponentCurves(), #c:GetChildren())
        print("default sample", c:GetValueAtTime(0))
        for _, item in Enum.CompositeValueCurveType:GetEnumItems() do
            c.CurveType = item
            print(item.Name, #c:GetComponentCurves(), #c:GetChildren())
        end
        c.CurveType = Enum.CompositeValueCurveType.Vector3
        local first = c:GetComponentCurves()
        local second = c:GetComponentCurves()
        print("repeat", #first, #second, first[1] == second[1])
        c.CurveType = Enum.CompositeValueCurveType.ColorRGB
        c:ResetPropertyToDefault("CurveType")
        print("reset", c.CurveType)
        "#,
        0,
        &[
            "type Enum.CompositeValueCurveType.NumberRange",
            "default 0 0",
            "default sample nil",
            "ColorRGB 0 0",
            "ColorHSV 0 0",
            "NumberRange 0 0",
            "Rect 0 0",
            "UDim 0 0",
            "UDim2 0 0",
            "Vector2 0 0",
            "Vector3 0 0",
            "repeat 0 0 true",
            "reset Enum.CompositeValueCurveType.NumberRange",
        ],
    );
}
