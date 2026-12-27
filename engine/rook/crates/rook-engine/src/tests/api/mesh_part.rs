use crate::tests::api::*;
use rook_dom::Dom;
use rook_lua::runtime::scheduler::Clock;

fn lines(rt: &Runtime) -> Vec<String> {
    rt.take_log().into_iter().map(|e| e.message).collect()
}

#[test]
fn mesh_part_fidelity_writes_require_capability() {
    let rt = new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local mp = Instance.new("MeshPart")
        local function try(label, f)
            local ok, err = pcall(f)
            print(label, ok, err)
        end
        try("render", function() mp.RenderFidelity = Enum.RenderFidelity.Precise end)
        try("collision", function() mp.CollisionFidelity = Enum.CollisionFidelity.PreciseConvexDecomposition end)
        try("fluid", function() mp.FluidFidelity = Enum.FluidFidelity.UsePreciseGeometry end)
        try("render reset", function() mp:ResetPropertyToDefault("RenderFidelity") end)
        try("collision reset", function() mp:ResetPropertyToDefault("CollisionFidelity") end)
        try("fluid reset", function() mp:ResetPropertyToDefault("FluidFidelity") end)
        print("kept", mp.RenderFidelity, mp.CollisionFidelity, mp.FluidFidelity,
            mp:IsPropertyModified("RenderFidelity"), mp:IsPropertyModified("CollisionFidelity"),
            mp:IsPropertyModified("FluidFidelity"))
        "#,
        None,
    )
    .unwrap();
    assert_eq!(
        lines(&rt),
        [
            "render false The current thread cannot write 'RenderFidelity' (lacking capability PluginOrOpenCloud)",
            "collision false The current thread cannot write 'CollisionFidelity' (lacking capability PluginOrOpenCloud)",
            "fluid false The current thread cannot write 'FluidFidelity' (lacking capability PluginOrOpenCloud)",
            "render reset false The current thread cannot write 'RenderFidelity' (lacking capability PluginOrOpenCloud)",
            "collision reset false The current thread cannot write 'CollisionFidelity' (lacking capability PluginOrOpenCloud)",
            "fluid reset false The current thread cannot write 'FluidFidelity' (lacking capability PluginOrOpenCloud)",
            "kept Enum.RenderFidelity.Automatic Enum.CollisionFidelity.Box Enum.FluidFidelity.Automatic false false false",
        ]
    );
}

#[test]
fn mesh_part_fidelity_writes_work_for_command_bar() {
    let rt = new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source_in(
        "CommandBar",
        "CommandBar",
        r#"
        local src = Instance.new("MeshPart")
        local dst = Instance.new("MeshPart")
        src.RenderFidelity = Enum.RenderFidelity.Precise
        src.CollisionFidelity = Enum.CollisionFidelity.PreciseConvexDecomposition
        src.FluidFidelity = Enum.FluidFidelity.UsePreciseGeometry
        print("written", src.RenderFidelity, src.FluidFidelity,
            src:IsPropertyModified("CollisionFidelity"))
        dst:ApplyMesh(src)
        print("copied", dst.RenderFidelity, dst.FluidFidelity,
            dst:IsPropertyModified("CollisionFidelity"))
        src:ResetPropertyToDefault("RenderFidelity")
        src:ResetPropertyToDefault("FluidFidelity")
        print("reset", src.RenderFidelity, src.FluidFidelity)
        "#,
    )
    .unwrap();
    assert_eq!(
        lines(&rt),
        [
            "written Enum.RenderFidelity.Precise Enum.FluidFidelity.UsePreciseGeometry true",
            "copied Enum.RenderFidelity.Precise Enum.FluidFidelity.UsePreciseGeometry true",
            "reset Enum.RenderFidelity.Automatic Enum.FluidFidelity.Automatic",
        ]
    );
}
