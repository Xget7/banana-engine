use crate::tests::api::*;

#[test]
fn conform_clamps_scales_and_trims_accessories_on_a_copy() {
    expect(
        r#"
        local service = game:GetService("AvatarEditorService")
        local d = Instance.new("HumanoidDescription")
        d.HeightScale = 5
        d.WidthScale = 0.1
        d.DepthScale = 0.73
        d.HeadScale = 0.5
        d.BodyTypeScale = 2
        d.ProportionScale = -1
        d.HatAccessory = "5,4,3,2,1"
        d.HairAccessory = "10,11,10"
        local c = service:ConformToAvatarRulesAsync(d)
        print(c ~= d, c.Parent, c.ClassName)
        print(string.format("%.2f %.2f %.2f %.2f %.2f %.2f",
            c.HeightScale, c.WidthScale, c.DepthScale, c.HeadScale, c.BodyTypeScale, c.ProportionScale))
        print(d.HeightScale, d.HatAccessory, d.HairAccessory)
        print(c.HatAccessory, c.HairAccessory)
        local deprecated = service:ConformToAvatarRules(d)
        print(string.format("%.2f", deprecated.HeightScale))
        "#,
        0,
        &[
            "true nil HumanoidDescription",
            "1.05 0.70 1.00 0.95 1.00 0.00",
            "5 5,4,3,2,1 10,11",
            "3,2,1 11",
            "1.05",
        ],
    );
}
