use crate::runtime::scheduler::Clock;
use crate::tests::*;
use glam::Vec3;
use rook_content::decode::mesh::Mesh;
use rook_content::decode::mesh::union::physics;
use rook_dom::Dom;
use rook_types::{CFrame, SavedCollision};

/// The published Luau replacement's grid: a centered jittered lattice over
/// the part's box, one site per cell, and `SiteSpacing` fixing the cell size.
#[test]
fn generate_fragment_sites_grids_the_part_box() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local part = Instance.new("Part")
        part.Size = Vector3.new(10, 10, 10)
        part.CFrame = CFrame.new(0, 0, 0)
        local sites = gs:GenerateFragmentSites(part)
        print(#sites)
        local vectors, near = true, true
        for _, site in ipairs(sites) do
            if typeof(site) ~= "Vector3" then vectors = false end
            if math.abs(site.X) > 6 or math.abs(site.Y) > 6 or math.abs(site.Z) > 6 then near = false end
        end
        print(vectors, near)
        print(#gs:GenerateFragmentSites(part, {SiteSpacing = 2}))
        "#,
        0,
        &["8", "true true", "125"],
    );
}

/// A localized grid returns the sites outside the radius as one inner array
/// first, then every site inside it, and the whole grid still has its count.
#[test]
fn generate_fragment_sites_localizes_around_origin() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local part = Instance.new("Part")
        part.Size = Vector3.new(10, 10, 10)
        part.CFrame = CFrame.new(5, 20, -3)
        local sites = gs:GenerateFragmentSites(part, {Origin = Vector3.new(5, 20, -3), Radius = 3, SiteSpacing = 1})
        print(typeof(sites[1]), #sites > 1)
        local total = #sites[1]
        local inside, outside = true, true
        for _, site in ipairs(sites[1]) do
            if typeof(site) ~= "Vector3" or (site - Vector3.new(5, 20, -3)).Magnitude < 3 then outside = false end
        end
        for i = 2, #sites do
            local site = sites[i]
            if typeof(site) ~= "Vector3" or (site - Vector3.new(5, 20, -3)).Magnitude >= 3 then inside = false end
            total += 1
        end
        print(inside, outside, total)
        "#,
        0,
        &["table true", "true true 729"],
    );
}

/// Origin and Radius come together; one alone warns and returns no sites.
#[test]
fn generate_fragment_sites_needs_both_origin_and_radius() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local part = Instance.new("Part")
        print(#gs:GenerateFragmentSites(part, {Origin = Vector3.new(0, 0, 0)}))
        print(#gs:GenerateFragmentSites(part, {Radius = 2}))
        "#,
        0,
        &[
            "WARN Either both origin and radius should be provided, or neither.",
            "0",
            "WARN Either both origin and radius should be provided, or neither.",
            "0",
        ],
    );
}

/// Wrong receivers, option types and unusable spacings fail instead of
/// returning a plausible-looking grid.
#[test]
fn generate_fragment_sites_rejects_bad_input() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local part = Instance.new("Part")
        local function err(f)
            local ok, message = pcall(f)
            print(ok, message)
        end
        err(function() return gs:GenerateFragmentSites() end)
        err(function() return gs:GenerateFragmentSites(Instance.new("Folder")) end)
        err(function() return gs:GenerateFragmentSites(part, "x") end)
        err(function() return gs:GenerateFragmentSites(part, {SiteSpacing = 0}) end)
        err(function() return gs:GenerateFragmentSites(part, {SiteSpacing = "x"}) end)
        err(function() return gs:GenerateFragmentSites(part, {Origin = 1, Radius = 1}) end)
        err(function() return gs:GenerateFragmentSites(part, {Origin = Vector3.new(0, 0, 0), Radius = 0}) end)
        "#,
        0,
        &[
            "false Argument 1 missing or nil",
            "false Parameter 1 must be BasePart in GenerateFragmentSites.",
            "false Unable to cast string to Dictionary",
            "false SiteSpacing must be a positive number",
            "false Unable to cast string to double",
            "false Unable to cast double to Vector3",
            "false Radius must be a positive number",
        ],
    );
}

#[test]
fn union_async_and_substitute_geometry_match_studio_fixture() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local a, b = Instance.new("Part"), Instance.new("Part")
        a.Anchored, b.Anchored = true, true
        a.Size, b.Size = Vector3.new(4, 4, 4), Vector3.new(4, 4, 4)
        a.Position, b.Position = Vector3.new(0, 90, 0), Vector3.new(2, 90, 0)
        local list = gs:UnionAsync(a, {b}, {SplitApart = false})
        local union = list[1]
        print(#list, union.ClassName, union:IsA("PartOperation"),
            union.Size, union.MeshSize, union.TriangleCount > 0)
        local c = Instance.new("Part")
        c.Size = Vector3.new(9, 3, 3)
        c.Position = a.Position
        local d = gs:UnionAsync(a, {c}, {SplitApart = false})[1]
        local before = union.Size
        union:SubstituteGeometry(d)
        print(union.Size ~= before, (union.Size - d.Size).Magnitude < 0.05,
            union.Size, union.MeshSize)
        local ok, message = pcall(function() union:SubstituteGeometry("invalid") end)
        print(ok, message)
        "#,
        0,
        &[
            "1 UnionOperation true 6, 4, 4 6, 4, 4 true",
            "true true 9, 4, 4 9, 4, 4",
            "false Unable to cast value to Object",
        ],
    );
}

#[test]
fn boolean_operations_take_an_empty_mesh_part_as_its_box() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local part = Instance.new("Part")
        part.Size, part.Color = Vector3.new(4, 4, 4), Color3.new(1, 0, 0)
        part.Material, part.CastShadow = Enum.Material.Metal, false
        local empty = Instance.new("MeshPart")
        empty.Size = Vector3.new(6, 2, 2)
        local function run(name, main, other)
            local ok, made = pcall(gs[name], gs, main, {other}, {SplitApart = false})
            if not ok then return print(made) end
            local r = made[1]
            if not r then return print(0) end
            print(r.ClassName, r.Size, r.CFrame == main.CFrame, r.Color == Color3.new(1, 1, 1), r.Material.Name, r.CastShadow)
        end
        for _, name in {"UnionAsync", "IntersectAsync", "SubtractAsync"} do
            run(name, part, empty)
        end
        run("SubtractAsync", empty, part)
        for _, name in {"UnionAsync", "IntersectAsync", "SubtractAsync"} do
            run(name, empty)
        end
        empty.CFrame = CFrame.new(10, 0, 0)
        run("IntersectAsync", part, empty)
        local mesh = game:GetService("AssetService"):CreateEditableMesh()
        local a, b = mesh:AddVertex(Vector3.new(0, 0, 0)), mesh:AddVertex(Vector3.new(1, 0, 0))
        local c = mesh:AddVertex(Vector3.new(0, 1, 0))
        mesh:AddTriangle(a, b, c)
        local loaded = game:GetService("AssetService"):CreateMeshPartAsync(Content.fromObject(mesh))
        run("UnionAsync", part, loaded)
        run("UnionAsync", loaded)
        mesh:Destroy()
        run("UnionAsync", part, loaded)
        empty:Destroy()
        run("UnionAsync", part, empty)
        "#,
        0,
        &[
            "MeshPart 6, 4, 4 true true Metal true",
            "MeshPart 4, 2, 2 true true Metal true",
            "MeshPart 4, 4, 4 true true Metal true",
            "MeshPart 6, 2, 2 true true Plastic true",
            "MeshPart 6, 2, 2 true true Plastic true",
            "MeshPart 6, 2, 2 true true Plastic true",
            "MeshPart 6, 2, 2 true true Plastic true",
            "0",
            "GeometryService:UnionAsync does not support MeshPart geometry offline yet",
            "GeometryService:UnionAsync does not support MeshPart geometry offline yet",
            "GeometryService:UnionAsync does not support MeshPart geometry offline yet",
            "MeshPart 15, 4, 4 true true Metal true",
        ],
    );
}

#[test]
fn boolean_operations_keep_the_faces_of_a_generated_mesh() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local function block(position, size)
            local part = Instance.new("Part")
            part.Size, part.Position = size or Vector3.new(4, 4, 4), position or Vector3.zero
            return part
        end
        local function sweep(part)
            return gs:SweepPartAsync(part, {CFrame.new(), CFrame.new(2, 0, 0)})
        end
        local function run(name, main, others)
            local ok, made = pcall(gs[name], gs, main, others, {SplitApart = false})
            print(if not ok then made elseif made[1] then `{made[1].ClassName} {made[1].Size}` else 0)
        end
        local box = sweep(block())
        for _, name in {"UnionAsync", "IntersectAsync", "SubtractAsync"} do
            box.CFrame = CFrame.identity
            run(name, box, {block(Vector3.new(1, 0, 0))})
            box.CFrame = CFrame.new(1, 0, 0)
            run(name, block(), {box})
        end
        local wedge = Instance.new("WedgePart")
        wedge.Size = Vector3.new(4, 4, 4)
        local ramp = sweep(wedge)
        local small = Vector3.new(0.5, 0.5, 0.5)
        run("IntersectAsync", block(Vector3.new(1, 1.2, -1.2), small), {ramp})
        run("IntersectAsync", block(Vector3.new(1, -1.2, 1.2), small), {ramp})
        run("UnionAsync", box, {})
        ramp.Size *= 2
        run("IntersectAsync", block(Vector3.new(2, 2.4, -2.4), small), {ramp})
        run("IntersectAsync", block(Vector3.new(2, -2.4, 2.4), small), {ramp})
        local far = Instance.new("MeshPart")
        far.Position = Vector3.new(100, 0, 0)
        local slot = gs:SubtractAsync(block(nil, Vector3.new(6, 4, 4)), {block(Vector3.new(0, 1, 0), Vector3.new(2, 3, 6)), far}, {SplitApart = false})[1]
        run("IntersectAsync", block(Vector3.new(0, 1, 0), small), {slot})
        run("IntersectAsync", slot, {block(Vector3.new(2, 1, 0), small)})
        local ok, message = pcall(sweep, box)
        print(message)
        "#,
        0,
        &[
            "MeshPart 6, 4, 4",
            "MeshPart 7, 4, 4",
            "MeshPart 4, 4, 4",
            "MeshPart 3, 4, 4",
            "MeshPart 6, 4, 4",
            "MeshPart 1, 4, 4",
            "0",
            "MeshPart 0.5, 0.5, 0.5",
            "MeshPart 6, 4, 4",
            "0",
            "MeshPart 0.5, 0.5, 0.5",
            "0",
            "MeshPart 0.5, 0.5, 0.5",
            "GeometryService:SweepPartAsync does not support MeshPart geometry offline yet",
        ],
    );
}

#[test]
fn union_async_takes_a_cylinder_or_ball_alone_or_around_a_part() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local gs = game:GetService("GeometryService")
        local function cylinder()
            local part = Instance.new("Part")
            part.Shape = Enum.PartType.Cylinder
            part.Size = Vector3.new(2, 4, 12)
            return part
        end
        local function plug()
            local part = Instance.new("Part")
            part.Size = Vector3.new(0.2, 0.2, 0.2)
            return part
        end
        local function report(union)
            local volume = union:GetMass() / union.CurrentPhysicalProperties.Density
            print(union.ClassName, union.Size, union.TriangleCount, string.format("%.6f", volume / 32))
        end
        report(gs:UnionAsync(cylinder(), {})[1])
        report(gs:UnionAsync(cylinder(), {plug()})[1])
        local main, other = cylinder(), plug()
        main.Parent = workspace
        other.Parent = workspace
        report(main:UnionAsync({other}))
        local ball = Instance.new("Part")
        ball.Shape = Enum.PartType.Ball
        ball.Size = Vector3.new(4, 4, 4)
        ball.CFrame = CFrame.Angles(0, math.rad(90), 0)
        local turned = gs:UnionAsync(ball, {plug()})[1]
        report(turned)
        print(turned.CFrame == ball.CFrame)
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    let cylinder = "UnionOperation 2, 4, 4 92 0.775461";
    let ball = "UnionOperation 4, 4, 4 432 1.014570";
    assert_eq!(out, [cylinder, cylinder, cylinder, ball, "true"]);
}

#[test]
fn a_cylinder_union_collides_by_its_surface_only_at_precise_fidelity() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local gs = game:GetService("GeometryService")
        for _, fidelity in { "Default", "PreciseConvexDecomposition" } do
            local cylinder = Instance.new("Part")
            cylinder.Shape = Enum.PartType.Cylinder
            cylinder.Size = Vector3.new(2, 40, 40)
            local plug = Instance.new("Part")
            plug.Size = Vector3.new(0.2, 0.2, 0.2)
            local union = gs:UnionAsync(cylinder, {plug}, {
                CollisionFidelity = Enum.CollisionFidelity[fidelity],
                SplitApart = false,
            })[1]
            union.Anchored = true
            union.Parent = workspace
            local params = RaycastParams.new()
            params.FilterType = Enum.RaycastFilterType.Include
            params.FilterDescendantsInstances = { union }
            local function radius(degrees)
                local turn = math.rad(degrees)
                local out = Vector3.new(0, math.cos(turn), math.sin(turn))
                local hit = workspace:Raycast(out * 40, -out * 40, params)
                return string.format("%.3f", hit.Position.Magnitude)
            end
            print(fidelity, radius(7.5), radius(9.2175))
            union:Destroy()
        end
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "Default 19.829 19.838",
            "PreciseConvexDecomposition 19.751 19.742",
        ]
    );
}

#[test]
fn union_async_builds_real_nonconvex_geometry() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local gs = game:GetService("GeometryService")
        local a = Instance.new("Part")
        a.Anchored = true
        a.Size = Vector3.new(4, 4, 4)
        local b = Instance.new("Part")
        b.Anchored = true
        b.Size = Vector3.new(4, 4, 4)
        b.Position = Vector3.new(2, 2, 2)
        local parts = gs:UnionAsync(a, {b}, {SplitApart = false})
        local union = parts[1]
        union.Name = "Result"
        union.Anchored = true
        union.Parent = workspace
        local function hit(y, z)
            return workspace:Raycast(Vector3.new(10, y, z), Vector3.new(-20, 0, 0)) ~= nil
        end
        print(#parts, hit(1, 1), hit(3, 3), hit(3, -1), hit(-1, 3))
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, ["1 true true false false"]);
    let dom = &rt.world().dom;
    let workspace = dom.find_service("Workspace").unwrap();
    let result = dom
        .find_first_child(workspace, "Result", false)
        .expect("result parented");
    let mesh = Mesh::decode(&dom.binary_property(result, "MeshData").unwrap()).unwrap();
    let (lo, hi) = mesh.bounds();
    assert!((lo[0] + 2.0).abs() < 1e-3 && (hi[0] - 4.0).abs() < 1e-3);
    assert!((lo[1] + 2.0).abs() < 1e-3 && (hi[1] - 4.0).abs() < 1e-3);
    assert!((lo[2] + 2.0).abs() < 1e-3 && (hi[2] - 4.0).abs() < 1e-3);
    let mut volume = 0.0_f64;
    for tri in mesh.indices.as_chunks::<3>().0 {
        let p = |i: u32| mesh.positions[i as usize].map(f64::from);
        let (a, b, c) = (p(tri[0]), p(tri[1]), p(tri[2]));
        volume += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0]);
    }
    volume = volume.abs() / 6.0;
    assert!((volume - 120.0).abs() < 1e-2, "{volume}");
    let blob = dom.binary_property(result, "PhysicalConfigData").unwrap();
    let SavedCollision::Hulls { hulls, mass } = physics::decode(&blob).unwrap() else {
        panic!("expected hulls");
    };
    assert_eq!(hulls.len(), 2);
    assert!((mass.volume - 120.0).abs() < 1e-2, "{mass:?}");
    assert!((dom.vector3_property(result, "Size").unwrap() - Vec3::splat(6.0)).length() < 1e-3);
}

#[test]
fn union_async_splits_disconnected_parts_by_default() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local a, b = Instance.new("Part"), Instance.new("Part")
        a.Size, b.Size = Vector3.new(2, 2, 2), Vector3.new(2, 2, 2)
        b.Position = Vector3.new(10, 0, 0)
        local parts = gs:UnionAsync(a, {b})
        print(#parts, parts[1].ClassName, parts[1].Size, parts[2].Size)
        local merged = gs:UnionAsync(a, {b}, {SplitApart = false})
        print(#merged, merged[1].Size)
        "#,
        0,
        &["2 UnionOperation 2, 2, 2 2, 2, 2", "1 12, 2, 2"],
    );
}

#[test]
fn union_async_rejects_unsupported_geometry_and_bad_input() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local part = Instance.new("Part")
        local function err(f)
            local ok, message = pcall(f)
            print(ok, message)
        end
        err(function() return gs:UnionAsync() end)
        err(function() return gs:UnionAsync(Instance.new("Folder"), {}) end)
        err(function() return gs:UnionAsync(part) end)
        err(function() gs:UnionAsync(part, {}) end)
        err(function() return gs:UnionAsync(part, "x") end)
        err(function() return gs:UnionAsync(part, {part}, "x") end)
        err(function() return gs:UnionAsync(part, {part}, {SplitApart = "x"}) end)
        err(function()
            return gs:UnionAsync(part, {part}, {Unknown = 1})
        end)
        local operation = Instance.new("UnionOperation")
        err(function() return gs:UnionAsync(part, {operation}) end)
        "#,
        0,
        &[
            "false Argument 1 missing or nil",
            "false CSG: One of the primitives was of unknown type (error -4)",
            "false Argument 2 missing or nil",
            "true nil",
            "false Unable to cast string to Array",
            "false Unable to cast string to Dictionary",
            "false Unable to cast string to bool",
            "false Key 'Unknown' is not a valid member of CSGOptions",
            "false GeometryService:UnionAsync does not support UnionOperation geometry offline yet",
        ],
    );
}

fn mesh_volume(mesh: &Mesh) -> f64 {
    let mut volume = 0.0_f64;
    for tri in mesh.indices.as_chunks::<3>().0 {
        let p = |i: u32| mesh.positions[i as usize].map(f64::from);
        let (a, b, c) = (p(tri[0]), p(tri[1]), p(tri[2]));
        volume += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0]);
    }
    volume.abs() / 6.0
}

fn mesh_first_hit(mesh: &Mesh, origin: [f64; 3], dir: [f64; 3]) -> Option<f64> {
    let o = glam::DVec3::from_array(origin);
    let d = glam::DVec3::from_array(dir);
    let mut best: Option<f64> = None;
    for tri in mesh.indices.as_chunks::<3>().0 {
        let p = |i: u32| {
            let p = mesh.positions[i as usize];
            glam::DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2]))
        };
        let (a, b, c) = (p(tri[0]), p(tri[1]), p(tri[2]));
        let e1 = b - a;
        let e2 = c - a;
        let pv = d.cross(e2);
        let det = e1.dot(pv);
        if det.abs() < 1e-12 {
            continue;
        }
        let inv = 1.0 / det;
        let tv = o - a;
        let u = tv.dot(pv) * inv;
        if !(-1e-9..=1.0 + 1e-9).contains(&u) {
            continue;
        }
        let qv = tv.cross(e1);
        let v = d.dot(qv) * inv;
        if v < -1e-9 || u + v > 1.0 + 1e-9 {
            continue;
        }
        let t = e2.dot(qv) * inv;
        if t > 1e-7 {
            best = Some(best.map_or(t, |b| b.min(t)));
        }
    }
    best
}

fn editable_mesh(dom: &Dom, id: rook_dom::InstanceId) -> &rook_dom::EditableMesh {
    let uri = dom
        .content_property(id, "MeshContent")
        .expect("MeshContent uri");
    let key = rook_dom::generated_content_id(&uri).expect("generated MeshContent");
    dom.generated_mesh(key).expect("generated mesh held")
}

fn editable_mesh_volume(mesh: &rook_dom::EditableMesh) -> f64 {
    let mut volume = 0.0_f64;
    for tri in mesh.triangles() {
        let to = |p: Vec3| p.as_dvec3();
        let (a, b, c) = (
            to(tri.positions[0]),
            to(tri.positions[1]),
            to(tri.positions[2]),
        );
        volume += a.x * (b.y * c.z - b.z * c.y) - a.y * (b.x * c.z - b.z * c.x)
            + a.z * (b.x * c.y - b.y * c.x);
    }
    (volume / 6.0).abs()
}

fn editable_mesh_bounds(mesh: &rook_dom::EditableMesh) -> (Vec3, Vec3) {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for tri in mesh.triangles() {
        for point in tri.positions {
            min = min.min(point);
            max = max.max(point);
        }
    }
    (min, max)
}

fn hull_volume(hull: &rook_types::Hull) -> f64 {
    let mut volume = 0.0_f64;
    for tri in hull.indices.as_chunks::<3>().0 {
        let p = |i: u32| hull.positions[i as usize].map(f64::from);
        let (a, b, c) = (p(tri[0]), p(tri[1]), p(tri[2]));
        volume += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0]))
            / 6.0;
    }
    volume.abs()
}

#[test]
fn intersect_and_subtract_async_are_implemented() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local a, b = Instance.new("Part"), Instance.new("Part")
        a.Size, b.Size = Vector3.new(4, 4, 4), Vector3.new(2, 2, 2)
        b.Position = Vector3.new(1, 1, 1)
        local hit = gs:IntersectAsync(a, {b})
        print(#hit, hit[1].ClassName, hit[1].Size, hit[1].MeshSize,
            hit[1].TriangleCount > 0, hit[1].Name)
        local cut = gs:SubtractAsync(a, {b})
        print(#cut, cut[1].ClassName, cut[1].Size, cut[1].MeshSize,
            cut[1].TriangleCount > 0, cut[1].Name)
        "#,
        0,
        &[
            "1 IntersectOperation 2, 2, 2 2, 2, 2 true Intersection",
            "1 UnionOperation 4, 4, 4 4, 4, 4 true Union",
        ],
    );
}

#[test]
fn intersect_async_builds_real_overlap_mesh_and_collision() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local gs = game:GetService("GeometryService")
        local a, b = Instance.new("Part"), Instance.new("Part")
        a.Anchored, b.Anchored = true, true
        a.Size, b.Size = Vector3.new(4, 4, 4), Vector3.new(4, 4, 4)
        b.Position = Vector3.new(2, 0, 0)
        local parts = gs:IntersectAsync(a, {b}, {SplitApart = false})
        local result = parts[1]
        result.Name = "Hit"
        result.Anchored = true
        result.Parent = workspace
        local function hit(x)
            return workspace:Raycast(Vector3.new(x, 10, 0), Vector3.new(0, -20, 0)) ~= nil
        end
        print(#parts, result.ClassName, hit(1), hit(-1), hit(3))
        print(a.Size == Vector3.new(4, 4, 4), a.Position == Vector3.new(0, 0, 0),
            b.Position == Vector3.new(2, 0, 0))
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        ["1 IntersectOperation true false false", "true true true"]
    );
    let dom = &rt.world().dom;
    let workspace = dom.find_service("Workspace").unwrap();
    let result = dom.find_first_child(workspace, "Hit", false).unwrap();
    let mesh = Mesh::decode(&dom.binary_property(result, "MeshData").unwrap()).unwrap();
    let (lo, hi) = mesh.bounds();
    assert!(
        (lo[0] - 0.0).abs() < 1e-3 && (hi[0] - 2.0).abs() < 1e-3,
        "{lo:?} {hi:?}"
    );
    assert!((lo[1] + 2.0).abs() < 1e-3 && (hi[1] - 2.0).abs() < 1e-3);
    assert!((lo[2] + 2.0).abs() < 1e-3 && (hi[2] - 2.0).abs() < 1e-3);
    assert!((mesh_volume(&mesh) - 32.0).abs() < 1e-2);
    assert!(
        (mesh_first_hit(&mesh, [10.0, 0.0, 0.0], [-1.0, 0.0, 0.0]).unwrap() - 8.0).abs() < 1e-3
    );
    assert!(
        (mesh_first_hit(&mesh, [-10.0, 0.0, 0.0], [1.0, 0.0, 0.0]).unwrap() - 10.0).abs() < 1e-3
    );
    let triangles = dom.number_property(result, "TriangleCount").unwrap() as usize;
    assert_eq!(triangles, mesh.indices.len() / 3);
    let blob = dom.binary_property(result, "PhysicalConfigData").unwrap();
    let SavedCollision::Hulls { hulls, mass } = physics::decode(&blob).unwrap() else {
        panic!("expected hulls");
    };
    assert!((mass.volume - 32.0).abs() < 1e-2, "{mass:?}");
    let sum: f64 = hulls.iter().map(hull_volume).sum();
    assert!((sum - 32.0).abs() < 1e-2, "{sum}");
    for hull in &hulls {
        for p in &hull.positions {
            assert!(p[0] >= -1e-4 && p[0] <= 2.0 + 1e-4, "{p:?}");
            assert!(
                p[1].abs() <= 2.0 + 1e-4 && p[2].abs() <= 2.0 + 1e-4,
                "{p:?}"
            );
        }
    }
    assert_eq!(
        dom.vector3_property(result, "Size"),
        Some(Vec3::new(2.0, 4.0, 4.0))
    );
    assert_eq!(
        dom.cframe_property(result, "CFrame"),
        Some(rook_types::CFrame::IDENTITY)
    );
}

#[test]
fn subtract_async_builds_real_cut_mesh_and_collision() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local gs = game:GetService("GeometryService")
        local a, b = Instance.new("Part"), Instance.new("Part")
        a.Anchored, b.Anchored = true, true
        a.Size, b.Size = Vector3.new(4, 4, 4), Vector3.new(2, 2, 2)
        b.Position = Vector3.new(1, 1, 1)
        local parts = gs:SubtractAsync(a, {b}, {SplitApart = false})
        local result = parts[1]
        result.Name = "Cut"
        result.Anchored = true
        result.Parent = workspace
        local function near(r, axis, value)
            if not r then return false end
            local got = axis == "X" and r.Position.X or axis == "Y" and r.Position.Y or r.Position.Z
            return math.abs(got - value) < 0.01
        end
        local east = workspace:Raycast(Vector3.new(10, 1, 1), Vector3.new(-20, 0, 0))
        local low = workspace:Raycast(Vector3.new(10, -1, 1), Vector3.new(-20, 0, 0))
        local west = workspace:Raycast(Vector3.new(-10, 1, 1), Vector3.new(20, 0, 0))
        local top = workspace:Raycast(Vector3.new(1, 1, 10), Vector3.new(0, 0, -20))
        print(#parts, result.ClassName, result.Size, near(east, "X", 0),
            near(low, "X", 2), near(west, "X", -2), near(top, "Z", 0))
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, ["1 UnionOperation 4, 4, 4 true true true true"]);
    let dom = &rt.world().dom;
    let workspace = dom.find_service("Workspace").unwrap();
    let result = dom.find_first_child(workspace, "Cut", false).unwrap();
    let mesh = Mesh::decode(&dom.binary_property(result, "MeshData").unwrap()).unwrap();
    let (lo, hi) = mesh.bounds();
    assert!(
        (lo[0] + 2.0).abs() < 1e-3 && (hi[0] - 2.0).abs() < 1e-3,
        "{lo:?} {hi:?}"
    );
    assert!((lo[1] + 2.0).abs() < 1e-3 && (hi[1] - 2.0).abs() < 1e-3);
    assert!((lo[2] + 2.0).abs() < 1e-3 && (hi[2] - 2.0).abs() < 1e-3);
    assert!((mesh_volume(&mesh) - 56.0).abs() < 1e-2);
    assert!(
        (mesh_first_hit(&mesh, [10.0, 1.0, 1.0], [-1.0, 0.0, 0.0]).unwrap() - 10.0).abs() < 1e-3
    );
    assert!(
        (mesh_first_hit(&mesh, [10.0, -1.0, 1.0], [-1.0, 0.0, 0.0]).unwrap() - 8.0).abs() < 1e-3
    );
    assert!(
        (mesh_first_hit(&mesh, [1.0, 1.0, 10.0], [0.0, 0.0, -1.0]).unwrap() - 10.0).abs() < 1e-3
    );
    let triangles = dom.number_property(result, "TriangleCount").unwrap() as usize;
    assert_eq!(triangles, mesh.indices.len() / 3);
    let blob = dom.binary_property(result, "PhysicalConfigData").unwrap();
    let SavedCollision::Hulls { hulls, mass } = physics::decode(&blob).unwrap() else {
        panic!("expected hulls");
    };
    assert!((mass.volume - 56.0).abs() < 1e-2, "{mass:?}");
    assert!(hulls.len() >= 2);
    let sum: f64 = hulls.iter().map(hull_volume).sum();
    assert!((sum - 56.0).abs() < 1e-2, "{sum}");
    for hull in &hulls {
        let mut lo = glam::DVec3::splat(f64::INFINITY);
        let mut hi = glam::DVec3::splat(f64::NEG_INFINITY);
        for p in &hull.positions {
            let p = glam::DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
            lo = lo.min(p);
            hi = hi.max(p);
        }
        let contains_corner =
            lo.x < 1.0 && hi.x > 1.0 && lo.y < 1.0 && hi.y > 1.0 && lo.z < 1.0 && hi.z > 1.0;
        assert!(!contains_corner, "{lo} {hi}");
    }
    assert_eq!(dom.vector3_property(result, "Size"), Some(Vec3::splat(4.0)));
    assert_eq!(
        dom.cframe_property(result, "CFrame"),
        Some(rook_types::CFrame::IDENTITY)
    );
}

#[test]
fn intersect_and_subtract_handle_disjoint_containment_and_empty_results() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local function cube(size, position)
            local part = Instance.new("Part")
            part.Size = Vector3.new(size, size, size)
            part.Position = position
            return part
        end
        local main = cube(4, Vector3.new(0, 0, 0))
        local small = cube(2, Vector3.new(0, 0, 0))
        local far = cube(2, Vector3.new(10, 0, 0))
        print("disjoint hit", #gs:IntersectAsync(main, {far}))
        local uncut = gs:SubtractAsync(main, {far})
        print("disjoint cut", #uncut, uncut[1].Size, uncut[1].TriangleCount > 0)
        local outerHit = gs:IntersectAsync(main, {small})
        local innerHit = gs:IntersectAsync(small, {main})
        local hollow = gs:SubtractAsync(main, {small})
        print("contained hit", #outerHit, outerHit[1].Size,
            #innerHit, innerHit[1].Size)
        print("hollow", #hollow, hollow[1].Size)
        print("removed", #gs:SubtractAsync(small, {main}))
        print("same cut", #gs:SubtractAsync(main, {main}))
        "#,
        0,
        &[
            "disjoint hit 0",
            "disjoint cut 1 4, 4, 4 true",
            "contained hit 1 2, 2, 2 1 2, 2, 2",
            "hollow 1 4, 4, 4",
            "removed 0",
            "same cut 0",
        ],
    );
}

#[test]
fn subtract_async_enclosed_cavity_has_real_mesh_and_concave_collision() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local gs = game:GetService("GeometryService")
        local a, b = Instance.new("Part"), Instance.new("Part")
        a.Anchored, b.Anchored = true, true
        a.Size, b.Size = Vector3.new(4, 4, 4), Vector3.new(2, 2, 2)
        local result = gs:SubtractAsync(a, {b}, {SplitApart = false})[1]
        result.Name = "Hollow"
        result.Anchored = true
        result.Parent = workspace
        local inside = workspace:Raycast(Vector3.new(0, 0, 0), Vector3.new(10, 0, 0))
        local outside = workspace:Raycast(Vector3.new(10, 0, 0), Vector3.new(-10, 0, 0))
        print(inside ~= nil, inside ~= nil and math.abs(inside.Position.X - 1) < 0.01,
            outside ~= nil, outside ~= nil and math.abs(outside.Position.X - 2) < 0.01)
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, ["true true true true"]);
    let dom = &rt.world().dom;
    let workspace = dom.find_service("Workspace").unwrap();
    let result = dom.find_first_child(workspace, "Hollow", false).unwrap();
    let mesh = Mesh::decode(&dom.binary_property(result, "MeshData").unwrap()).unwrap();
    assert!((mesh_volume(&mesh) - 56.0).abs() < 1e-2);
    assert!((mesh_first_hit(&mesh, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]).unwrap() - 1.0).abs() < 1e-3);
    assert!(
        (mesh_first_hit(&mesh, [10.0, 0.0, 0.0], [-1.0, 0.0, 0.0]).unwrap() - 8.0).abs() < 1e-3
    );
    let blob = dom.binary_property(result, "PhysicalConfigData").unwrap();
    let SavedCollision::Hulls { hulls, mass } = physics::decode(&blob).unwrap() else {
        panic!("expected hulls");
    };
    assert_eq!(hulls.len(), 6);
    assert!((mass.volume - 56.0).abs() < 1e-2, "{mass:?}");
    let sum: f64 = hulls.iter().map(hull_volume).sum();
    assert!((sum - 56.0).abs() < 1e-2, "{sum}");
}

#[test]
fn intersect_and_subtract_keep_main_coordinate_space_and_transforms() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local gs = game:GetService("GeometryService")
        local main, cutter = Instance.new("Part"), Instance.new("Part")
        main.Anchored, cutter.Anchored = true, true
        main.Size, cutter.Size = Vector3.new(4, 4, 4), Vector3.new(2, 2, 2)
        main.CFrame = CFrame.new(10, 20, 30) * CFrame.Angles(0, math.pi / 2, 0)
        cutter.CFrame = main.CFrame * CFrame.new(1, 0, 0)
        local hit = gs:IntersectAsync(main, {cutter})[1]
        hit.Name = "HitRot"
        hit.Anchored = true
        hit.Parent = workspace
        local cut = gs:SubtractAsync(main, {cutter})[1]
        cut.Name = "CutRot"
        cut.Anchored = true
        cut.Parent = workspace
        print(hit.ClassName, hit.Size, hit.CFrame == main.CFrame,
            cut.ClassName, cut.Size, cut.CFrame == main.CFrame)
        local params = RaycastParams.new()
        params.FilterType = Enum.RaycastFilterType.Include
        params.FilterDescendantsInstances = {cut}
        local origin = main.CFrame * Vector3.new(10, 0, 0)
        local direction = main.CFrame:VectorToWorldSpace(Vector3.new(-20, 0, 0))
        local r = workspace:Raycast(origin, direction, params)
        print(r ~= nil, r ~= nil and
            (r.Position - (main.CFrame * Vector3.new(0, 0, 0))).Magnitude < 0.02)
        params.FilterDescendantsInstances = {hit}
        local rHit = workspace:Raycast(origin, direction, params)
        print(rHit ~= nil, rHit ~= nil and
            (rHit.Position - (main.CFrame * Vector3.new(2, 0, 0))).Magnitude < 0.02)
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "IntersectOperation 2, 2, 2 true UnionOperation 4, 4, 4 true",
            "true true",
            "true true",
        ]
    );
    let dom = &rt.world().dom;
    let workspace = dom.find_service("Workspace").unwrap();
    let hit = dom.find_first_child(workspace, "HitRot", false).unwrap();
    let cut = dom.find_first_child(workspace, "CutRot", false).unwrap();
    let cframe = dom.cframe_property(hit, "CFrame").unwrap();
    assert_eq!(dom.cframe_property(cut, "CFrame"), Some(cframe));
    assert_eq!(dom.vector3_property(hit, "Size"), Some(Vec3::splat(2.0)));
    assert_eq!(dom.vector3_property(cut, "Size"), Some(Vec3::splat(4.0)));

    let hit_mesh = Mesh::decode(&dom.binary_property(hit, "MeshData").unwrap()).unwrap();
    let (lo, hi) = hit_mesh.bounds();
    assert!(
        (lo[0] - 0.0).abs() < 1e-3 && (hi[0] - 2.0).abs() < 1e-3,
        "{lo:?} {hi:?}"
    );
    assert!((lo[1] + 1.0).abs() < 1e-3 && (hi[1] - 1.0).abs() < 1e-3);
    assert!((lo[2] + 1.0).abs() < 1e-3 && (hi[2] - 1.0).abs() < 1e-3);
    assert!((mesh_volume(&hit_mesh) - 8.0).abs() < 1e-2);
    let SavedCollision::Hulls { mass, .. } =
        physics::decode(&dom.binary_property(hit, "PhysicalConfigData").unwrap()).unwrap()
    else {
        panic!("expected hulls");
    };
    assert!((mass.volume - 8.0).abs() < 1e-2, "{mass:?}");

    let cut_mesh = Mesh::decode(&dom.binary_property(cut, "MeshData").unwrap()).unwrap();
    assert!((mesh_volume(&cut_mesh) - 56.0).abs() < 1e-2);
    assert!(
        (mesh_first_hit(&cut_mesh, [10.0, 0.0, 0.0], [-1.0, 0.0, 0.0]).unwrap() - 10.0).abs()
            < 1e-3
    );
    let SavedCollision::Hulls { hulls, mass } =
        physics::decode(&dom.binary_property(cut, "PhysicalConfigData").unwrap()).unwrap()
    else {
        panic!("expected hulls");
    };
    assert!((mass.volume - 56.0).abs() < 1e-2, "{mass:?}");
    let sum: f64 = hulls.iter().map(hull_volume).sum();
    assert!((sum - 56.0).abs() < 1e-2, "{sum}");
}

#[test]
fn subtract_async_splits_disconnected_bodies_by_default() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local gs = game:GetService("GeometryService")
        local main, slab = Instance.new("Part"), Instance.new("Part")
        main.Anchored, slab.Anchored = true, true
        main.Size, slab.Size = Vector3.new(4, 4, 4), Vector3.new(1, 6, 6)
        local parts = gs:SubtractAsync(main, {slab})
        local sizes = true
        for i, part in ipairs(parts) do
            part.Anchored = true
            part.Parent = workspace
            part.Name = "Half" .. i
            if math.abs(part.Size.X - 1.5) > 0.01 or
                math.abs(part.Size.Y - 4) > 0.01 or
                math.abs(part.Size.Z - 4) > 0.01 then sizes = false end
        end
        local merged = gs:SubtractAsync(main, {slab}, {SplitApart = false})
        merged[1].Anchored = true
        merged[1].Parent = workspace
        merged[1].Name = "Merged"
        local gap = workspace:Raycast(Vector3.new(0, 10, 0), Vector3.new(0, -20, 0))
        local side = workspace:Raycast(Vector3.new(1, 10, 0), Vector3.new(0, -20, 0))
        print(#parts, parts[1].ClassName, parts[2].ClassName, sizes,
            #merged, merged[1].Size, gap == nil, side ~= nil)
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        ["2 UnionOperation UnionOperation true 1 4, 4, 4 true true"]
    );
    let dom = &rt.world().dom;
    let workspace = dom.find_service("Workspace").unwrap();
    for name in ["Half1", "Half2"] {
        let part = dom.find_first_child(workspace, name, false).unwrap();
        let mesh = Mesh::decode(&dom.binary_property(part, "MeshData").unwrap()).unwrap();
        assert!((mesh_volume(&mesh) - 24.0).abs() < 1e-2);
        let SavedCollision::Hulls { hulls, mass } =
            physics::decode(&dom.binary_property(part, "PhysicalConfigData").unwrap()).unwrap()
        else {
            panic!("expected hulls");
        };
        assert_eq!(hulls.len(), 1);
        assert!((mass.volume - 24.0).abs() < 1e-2, "{mass:?}");
    }
    let merged = dom.find_first_child(workspace, "Merged", false).unwrap();
    let mesh = Mesh::decode(&dom.binary_property(merged, "MeshData").unwrap()).unwrap();
    assert!((mesh_volume(&mesh) - 48.0).abs() < 1e-2);
    let SavedCollision::Hulls { hulls, mass } =
        physics::decode(&dom.binary_property(merged, "PhysicalConfigData").unwrap()).unwrap()
    else {
        panic!("expected hulls");
    };
    assert_eq!(hulls.len(), 2);
    assert!((mass.volume - 48.0).abs() < 1e-2, "{mass:?}");
    let sum: f64 = hulls.iter().map(hull_volume).sum();
    assert!((sum - 48.0).abs() < 1e-2, "{sum}");
}

#[test]
fn intersect_and_subtract_async_combine_multiple_parts() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local gs = game:GetService("GeometryService")
        local main = Instance.new("Part")
        main.Size = Vector3.new(4, 4, 4)
        main.Anchored = true
        local right, up = Instance.new("Part"), Instance.new("Part")
        right.Size, up.Size = Vector3.new(4, 4, 4), Vector3.new(4, 4, 4)
        right.Position, up.Position = Vector3.new(1, 0, 0), Vector3.new(0, 1, 0)
        local hits = gs:IntersectAsync(main, {right, up})
        local hit = hits[1]
        hit.Name = "MultiHit"
        hit.Anchored = true
        hit.Parent = workspace
        local left, rightCut = Instance.new("Part"), Instance.new("Part")
        left.Size, rightCut.Size = Vector3.new(2, 2, 2), Vector3.new(2, 2, 2)
        left.Position, rightCut.Position = Vector3.new(-2, 0, 0), Vector3.new(2, 0, 0)
        local cuts = gs:SubtractAsync(main, {left, rightCut})
        local cut = cuts[1]
        cut.Name = "MultiCut"
        cut.Anchored = true
        cut.Parent = workspace
        local touching = Instance.new("Part")
        touching.Size = Vector3.new(4, 4, 4)
        touching.Position = Vector3.new(4, 0, 0)
        print(#hits, hit.Size, #cuts, cut.Size, #gs:IntersectAsync(main, {touching}))
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, ["1 4, 4, 4 1 4, 4, 4 0"]);
    let dom = &rt.world().dom;
    let workspace = dom.find_service("Workspace").unwrap();
    for (name, expected) in [("MultiHit", 60.0), ("MultiCut", 56.0)] {
        let result = dom.find_first_child(workspace, name, false).unwrap();
        let mesh = Mesh::decode(&dom.binary_property(result, "MeshData").unwrap()).unwrap();
        assert!((mesh_volume(&mesh) - expected).abs() < 1e-2, "{name}");
        let SavedCollision::Hulls { hulls, mass } =
            physics::decode(&dom.binary_property(result, "PhysicalConfigData").unwrap()).unwrap()
        else {
            panic!("expected hulls");
        };
        assert!(
            (f64::from(mass.volume) - expected).abs() < 1e-2,
            "{name} {mass:?}"
        );
        let sum: f64 = hulls.iter().map(hull_volume).sum();
        assert!((sum - expected).abs() < 1e-2, "{name} {sum}");
    }
}

#[test]
fn intersect_and_subtract_reject_unsupported_geometry_and_bad_input() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local part = Instance.new("Part")
        local function check(name, verb)
            local function err(f)
                local ok, message = pcall(f)
                print(ok, message)
            end
            err(function() return gs[name](gs) end)
            err(function() return gs[name](gs, Instance.new("Folder"), {}) end)
            err(function() return gs[name](gs, part) end)
            err(function() gs[name](gs, part, {}) end)
            err(function() return gs[name](gs, part, "x") end)
            err(function() return gs[name](gs, part, {Instance.new("Folder")}) end)
            err(function() return gs[name](gs, part, {part}, "x") end)
            err(function() return gs[name](gs, part, {part}, {SplitApart = "x"}) end)
            local ball = Instance.new("Part")
            ball.Shape = Enum.PartType.Ball
            err(function() return gs[name](gs, part, {ball}) end)
            local cylinder = Instance.new("Part")
            cylinder.Shape = Enum.PartType.Cylinder
            err(function() return gs[name](gs, part, {cylinder}) end)
            err(function() return gs[name](gs, part, {part}, {Unknown = 1}) end)
            local operation = Instance.new("UnionOperation")
            err(function() return gs[name](gs, part, {operation}) end)
        end
        check("IntersectAsync", "intersect")
        check("SubtractAsync", "subtract")
        "#,
        0,
        &[
            "false Argument 1 missing or nil",
            "false CSG: One of the primitives was of unknown type (error -4)",
            "false Argument 2 missing or nil",
            "true nil",
            "false Unable to cast string to Array",
            "false CSG: One of the primitives was of unknown type (error -4)",
            "false Unable to cast string to Dictionary",
            "false Unable to cast string to bool",
            "false GeometryService:IntersectAsync does not support curved Ball geometry offline yet",
            "false GeometryService:IntersectAsync does not support curved Cylinder geometry offline yet",
            "false Key 'Unknown' is not a valid member of CSGOptions",
            "false GeometryService:IntersectAsync does not support UnionOperation geometry offline yet",
            "false Argument 1 missing or nil",
            "false CSG: One of the primitives was of unknown type (error -4)",
            "false Argument 2 missing or nil",
            "true nil",
            "false Unable to cast string to Array",
            "false CSG: One of the primitives was of unknown type (error -4)",
            "false Unable to cast string to Dictionary",
            "false Unable to cast string to bool",
            "false GeometryService:SubtractAsync does not support curved Ball geometry offline yet",
            "false GeometryService:SubtractAsync does not support curved Cylinder geometry offline yet",
            "false Key 'Unknown' is not a valid member of CSGOptions",
            "false GeometryService:SubtractAsync does not support UnionOperation geometry offline yet",
        ],
    );
}

#[test]
fn calculate_constraints_preserves_attachments_by_surface_topology() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local main = Instance.new("Part")
        main.Size = Vector3.new(4, 4, 4)
        main.Anchored = true
        main.Parent = workspace
        local cutter = Instance.new("Part")
        cutter.Size = Vector3.new(2, 2, 2)
        cutter.Position = Vector3.new(1, 1, 1)
        local results = gs:SubtractAsync(main, {cutter}, {SplitApart = false})
        local result = results[1]
        local kept = Instance.new("Attachment", main)
        kept.Name = "Kept"
        kept.CFrame = CFrame.new(-2, 0, 0)
        local gone = Instance.new("Attachment", main)
        gone.Name = "Gone"
        gone.CFrame = CFrame.new(2, 1, 1)
        local loose = Instance.new("Attachment", main)
        loose.Name = "Loose"
        loose.CFrame = CFrame.new(0, 0, -2)
        local other = Instance.new("Part")
        other.Size = Vector3.new(1, 1, 1)
        other.Position = Vector3.new(10, 0, 0)
        other.Parent = workspace
        local otherAtt = Instance.new("Attachment", other)
        local hinge = Instance.new("HingeConstraint")
        hinge.Attachment0 = kept
        hinge.Attachment1 = otherAtt
        hinge.Parent = main
        local rod = Instance.new("RodConstraint")
        rod.Attachment0 = otherAtt
        rod.Attachment1 = gone
        rod.Parent = main
        local before = #main:GetChildren()
        local rows = gs:CalculateConstraintsToPreserve(main, results, {tolerance = 0.1})
        print(#rows)
        for _, row in ipairs(rows) do
            local cname = row.Constraint and row.Constraint.ClassName or "nil"
            local ap = row.AttachmentParent and "result" or "nil"
            local cp = row.ConstraintParent and "result" or "nil"
            if ap == "result" then assert(row.AttachmentParent == result) end
            if cp == "result" then assert(row.ConstraintParent == result) end
            print("general", row.Attachment.Name, cname, ap, cp)
        end
        local defaultRows = gs:CalculateConstraintsToPreserve(main, results, {tolerance = 0.1})
        print("default", #defaultRows)
        local all = gs:CalculateConstraintsToPreserve(main, results, {tolerance = 0.1, dropAttachmentsWithoutConstraints = false})
        local foundLoose = false
        for _, row in ipairs(all) do
            if row.Attachment == loose then
                foundLoose = true
                print("loose", row.Constraint == nil, row.AttachmentParent == result, row.ConstraintParent == nil)
            end
        end
        print("kept-loose", foundLoose, #all)
        print("unchanged", #main:GetChildren() == before, kept.Parent == main, hinge.Parent == main,
            main.Size == Vector3.new(4, 4, 4), #other:GetChildren() == 1)
        "#,
        0,
        &[
            "2",
            "general Kept HingeConstraint result result",
            "general Gone RodConstraint nil nil",
            "default 2",
            "loose true true true",
            "kept-loose true 3",
            "unchanged true true true true true",
        ],
    );
}

#[test]
fn calculate_constraints_matches_detached_studio_capture() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local main = Instance.new("Part")
        main.Size = Vector3.new(4, 4, 4)
        main.Anchored = true
        local cutter = Instance.new("Part")
        cutter.Size = Vector3.new(2, 2, 2)
        cutter.Position = Vector3.new(1, 1, 1)
        local results = gs:SubtractAsync(main, {cutter}, {SplitApart = false})
        local result = results[1]
        local kept = Instance.new("Attachment", main)
        kept.Name = "Kept"
        kept.CFrame = CFrame.new(-2, 0, 0)
        local gone = Instance.new("Attachment", main)
        gone.Name = "Gone"
        gone.CFrame = CFrame.new(2, 1, 1)
        local inner = Instance.new("Attachment", main)
        inner.Name = "Inner"
        inner.CFrame = CFrame.new(-1, 0, 0)
        local loose = Instance.new("Attachment", main)
        loose.Name = "Loose"
        loose.CFrame = CFrame.new(0, 0, -2)
        local other = Instance.new("Part")
        other.Position = Vector3.new(10, 0, 0)
        local otherAtt = Instance.new("Attachment", other)
        local hinge = Instance.new("HingeConstraint")
        hinge.Attachment0 = kept
        hinge.Attachment1 = otherAtt
        hinge.Parent = workspace
        local rod = Instance.new("RodConstraint")
        rod.Attachment0 = otherAtt
        rod.Attachment1 = gone
        rod.Parent = main
        local spring = Instance.new("SpringConstraint")
        spring.Attachment0 = inner
        spring.Attachment1 = otherAtt
        spring.Parent = main
        local function rows(options, omit)
            local ok, list
            if omit then
                ok, list = pcall(function() return gs:CalculateConstraintsToPreserve(main, results) end)
            else
                ok, list = pcall(function() return gs:CalculateConstraintsToPreserve(main, results, options) end)
            end
            assert(ok)
            local parts = {}
            for _, row in ipairs(list) do
                local name = row.Attachment and row.Attachment.Name or "?"
                local cname = row.Constraint and row.Constraint.ClassName or "nil"
                local ap = row.AttachmentParent == nil and "nil" or (row.AttachmentParent == result and "result" or "other")
                local cp = row.ConstraintParent == nil and "nil" or (row.ConstraintParent == result and "result" or "other")
                table.insert(parts, name .. ":" .. cname .. ":" .. ap .. ":" .. cp)
            end
            return #list .. " " .. table.concat(parts, "|")
        end
        print("omitted", rows(nil, true))
        print("loose", rows({tolerance = 0.1, dropAttachmentsWithoutConstraints = false}, false))
        "#,
        0,
        &[
            "omitted 1 Kept:HingeConstraint:result:nil",
            "loose 4 Kept:HingeConstraint:result:nil|Gone:nil:nil:nil|Inner:nil:result:nil|Loose:nil:result:nil",
        ],
    );
}

#[test]
fn calculate_constraints_uses_surface_distance_change_and_explicit_tolerance() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local main = Instance.new("Part")
        main.Size = Vector3.new(4, 4, 4)
        main.Parent = workspace
        local cutter = Instance.new("Part")
        cutter.Size = Vector3.new(2, 2, 2)
        cutter.Position = Vector3.new(1, 1, 1)
        local results = gs:SubtractAsync(main, {cutter}, {SplitApart = false})
        local result = results[1]
        local inner = Instance.new("Attachment", main)
        inner.Name = "Inner"
        inner.CFrame = CFrame.new(-1, 0, 0)
        local gone = Instance.new("Attachment", main)
        gone.Name = "Gone"
        gone.CFrame = CFrame.new(2, 1, 1)
        local other = Instance.new("Part")
        other.Parent = workspace
        local otherAtt = Instance.new("Attachment", other)
        for _, att in ipairs({inner, gone}) do
            local c = Instance.new("RodConstraint")
            c.Attachment0 = att
            c.Attachment1 = otherAtt
            c.Parent = main
        end
        local function parents(options)
            local out = {}
            for _, row in ipairs(gs:CalculateConstraintsToPreserve(main, results, options)) do
                out[row.Attachment.Name] = row.AttachmentParent == nil and "nil" or (row.AttachmentParent == result and "result" or "other")
            end
            return tostring(out.Inner) .. "," .. tostring(out.Gone)
        end
        print("default", parents(nil))
        print("small", parents({tolerance = 0.1}))
        print("large", parents({tolerance = 3}))
        print("none", parents({tolerance = 0}))
        "#,
        0,
        &[
            "default result,nil",
            "small result,nil",
            "large result,result",
            "none result,nil",
        ],
    );
}

#[test]
fn calculate_constraints_handles_weld_and_no_collision_references() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local main = Instance.new("Part")
        main.Size = Vector3.new(4, 4, 4)
        main.Anchored = true
        local neighbor = Instance.new("Part")
        neighbor.Size = Vector3.new(4, 4, 4)
        neighbor.Anchored = true
        neighbor.Position = Vector3.new(4, 0, 0)
        local weld = Instance.new("WeldConstraint")
        weld.Part0 = main
        weld.Part1 = neighbor
        weld.Parent = main
        local ncc = Instance.new("NoCollisionConstraint")
        ncc.Part0 = main
        ncc.Part1 = neighbor
        ncc.Parent = main
        local cutter = Instance.new("Part")
        cutter.Size = Vector3.new(2, 2, 2)
        cutter.Position = Vector3.new(-1, -1, 1)
        local results = gs:SubtractAsync(main, {cutter}, {SplitApart = false})
        local result = results[1]
        local detached = gs:CalculateConstraintsToPreserve(main, results)
        print("detached", #detached)
        main.Parent = workspace
        neighbor.Parent = workspace
        local rows = gs:CalculateConstraintsToPreserve(main, results)
        print("rows", #rows)
        for _, row in ipairs(rows) do
            if row.WeldConstraint then
                print("weld", row.WeldConstraint == weld, row.WeldConstraintParent == result,
                    row.WeldConstraintPart0 == result, row.WeldConstraintPart1 == neighbor)
            elseif row.NoCollisionConstraint then
                print("nocc", row.NoCollisionConstraint == ncc, row.NoCollisionParent == result,
                    row.NoCollisionPart0 == result, row.NoCollisionPart1 == neighbor)
            end
        end
        local cut = Instance.new("Part")
        cut.Size = Vector3.new(4, 4, 4)
        cut.Position = Vector3.new(2, 0, 0)
        local separated = gs:SubtractAsync(main, {cut}, {SplitApart = false})
        local sepResult = separated[1]
        local function weldRows(options)
            local found, noccFound = 0, 0
            for _, row in ipairs(gs:CalculateConstraintsToPreserve(main, separated, options)) do
                if row.WeldConstraint then
                    if row.WeldConstraintParent == sepResult and row.WeldConstraintPart0 == sepResult and row.WeldConstraintPart1 == neighbor then
                        found = found + 1
                    end
                end
                if row.NoCollisionConstraint then noccFound = noccFound + 1 end
            end
            return found, noccFound
        end
        print("touching-default", weldRows(nil))
        print("none", weldRows({weldConstraintPreserve = Enum.WeldConstraintPreserve.None}))
        print("all", weldRows({weldConstraintPreserve = Enum.WeldConstraintPreserve.All}))
        print("unchanged", weld.Part0 == main, weld.Part1 == neighbor, weld.Parent == main,
            ncc.Part0 == main, ncc.Part1 == neighbor, ncc.Parent == main)
        "#,
        0,
        &[
            "detached 0",
            "rows 2",
            "weld true true true true",
            "nocc true true true true",
            "touching-default 0 1",
            "none 0 1",
            "all 1 1",
            "unchanged true true true true true true",
        ],
    );
}

#[test]
fn calculate_constraints_selects_split_piece_by_topology() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local main = Instance.new("Part")
        main.Size = Vector3.new(4, 4, 4)
        main.Anchored = true
        main.Parent = workspace
        local cutter = Instance.new("Part")
        cutter.Size = Vector3.new(1, 6, 6)
        local left = Instance.new("Attachment", main)
        left.Name = "Left"
        left.CFrame = CFrame.new(-2, 0, 0)
        local right = Instance.new("Attachment", main)
        right.Name = "Right"
        right.CFrame = CFrame.new(2, 0, 0)
        local other = Instance.new("Part")
        local otherAtt = Instance.new("Attachment", other)
        local h = Instance.new("HingeConstraint")
        h.Attachment0 = left
        h.Attachment1 = otherAtt
        h.Parent = main
        local r = Instance.new("RodConstraint")
        r.Attachment0 = right
        r.Attachment1 = otherAtt
        r.Parent = main
        local results = gs:SubtractAsync(main, {cutter})
        local rows = gs:CalculateConstraintsToPreserve(main, results, {tolerance = 0})
        print(#results, #rows)
        local leftParent, rightParent
        for _, row in ipairs(rows) do
            if row.Attachment == left then leftParent = row.AttachmentParent end
            if row.Attachment == right then rightParent = row.AttachmentParent end
        end
        local function member(id) return id == results[1] or id == results[2] end
        print(member(leftParent), member(rightParent), leftParent ~= rightParent)
        "#,
        0,
        &["2 2", "true true true"],
    );
}

#[test]
fn calculate_constraints_supports_part_operation_source_geometry() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local a, b = Instance.new("Part"), Instance.new("Part")
        a.Size, b.Size = Vector3.new(4, 4, 4), Vector3.new(4, 4, 4)
        b.Position = Vector3.new(2, 0, 0)
        local operation = gs:UnionAsync(a, {b}, {SplitApart = false})[1]
        local replacement = gs:UnionAsync(a, {b}, {SplitApart = false})[1]
        operation.Parent = workspace
        local att = Instance.new("Attachment", operation)
        att.CFrame = CFrame.new(-2, 0, 0)
        local other = Instance.new("Part")
        local otherAtt = Instance.new("Attachment", other)
        local hinge = Instance.new("HingeConstraint")
        hinge.Attachment0 = att
        hinge.Attachment1 = otherAtt
        hinge.Parent = operation
        local rows = gs:CalculateConstraintsToPreserve(operation, {replacement}, {tolerance = 0})
        print(#rows, rows[1].Attachment == att, rows[1].Constraint == hinge,
            rows[1].AttachmentParent == replacement, rows[1].ConstraintParent == replacement)
        "#,
        0,
        &["1 true true true true"],
    );
}

#[test]
fn calculate_constraints_rejects_bad_input_without_scene_changes() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local part = Instance.new("Part")
        local result = gs:UnionAsync(part, {part}, {SplitApart = false})[1]
        local att = Instance.new("Attachment", part)
        att.CFrame = CFrame.new(-2, 0, 0)
        local other = Instance.new("Part")
        local otherAtt = Instance.new("Attachment", other)
        local hinge = Instance.new("HingeConstraint")
        hinge.Attachment0 = att
        hinge.Attachment1 = otherAtt
        hinge.Parent = part
        local before = #part:GetChildren()
        local initialSize = part.Size
        local function probe(name, f)
            local ok, value = pcall(f)
            if ok and type(value) == "table" then
                print(name, ok, #value)
            else
                print(name, ok, value)
            end
        end
        probe("missing-source", function() return gs:CalculateConstraintsToPreserve() end)
        probe("nil-source", function() return gs:CalculateConstraintsToPreserve(nil, {}) end)
        probe("wrong-source", function() return gs:CalculateConstraintsToPreserve(Instance.new("Folder"), {}) end)
        probe("string-source", function() return gs:CalculateConstraintsToPreserve("x", {}) end)
        probe("missing-dest", function() return gs:CalculateConstraintsToPreserve(part) end)
        probe("nil-dest", function() return gs:CalculateConstraintsToPreserve(part, nil) end)
        probe("wrong-dest", function() return gs:CalculateConstraintsToPreserve(part, "x") end)
        probe("bad-dest-item", function() return gs:CalculateConstraintsToPreserve(part, {1}) end)
        probe("non-part-dest", function() return gs:CalculateConstraintsToPreserve(part, {Instance.new("Folder")}) end)
        probe("mesh-dest", function() return gs:CalculateConstraintsToPreserve(part, {Instance.new("MeshPart")}) end)
        probe("bad-options", function() return gs:CalculateConstraintsToPreserve(part, {result}, "x") end)
        probe("bad-tol-type", function() return gs:CalculateConstraintsToPreserve(part, {result}, {tolerance = "x"}) end)
        probe("negative-tol", function() return gs:CalculateConstraintsToPreserve(part, {result}, {tolerance = -1}) end)
        probe("nan-tol", function() return gs:CalculateConstraintsToPreserve(part, {result}, {tolerance = 0 / 0}) end)
        probe("inf-tol", function() return gs:CalculateConstraintsToPreserve(part, {result}, {tolerance = 1 / 0}) end)
        probe("bad-weld", function() return gs:CalculateConstraintsToPreserve(part, {result}, {weldConstraintPreserve = "x"}) end)
        probe("bad-weld-enum", function() return gs:CalculateConstraintsToPreserve(part, {result}, {weldConstraintPreserve = Enum.CollisionFidelity.Default}) end)
        probe("bad-drop", function() return gs:CalculateConstraintsToPreserve(part, {result}, {dropAttachmentsWithoutConstraints = "x"}) end)
        local ball = Instance.new("Part")
        ball.Shape = Enum.PartType.Ball
        probe("ball-source", function() return gs:CalculateConstraintsToPreserve(ball, {result}) end)
        local operation = Instance.new("UnionOperation")
        probe("empty-operation", function() return gs:CalculateConstraintsToPreserve(operation, {result}) end)
        probe("empty-operation-dest", function() return gs:CalculateConstraintsToPreserve(part, {operation}) end)
        print("unchanged", #part:GetChildren() == before, att.Parent == part, hinge.Parent == part,
            result.Parent == nil, part.Size == initialSize)
        "#,
        0,
        &[
            "missing-source false Argument 1 missing or nil",
            "nil-source false CalculateConstraintsToPreserve: source cannot be nil",
            "wrong-source false CalculateConstraintsToPreserve Error: source input must be a BasePart",
            "string-source false Unable to cast value to Object",
            "missing-dest false Argument 2 missing or nil",
            "nil-dest false Argument 2 missing or nil",
            "wrong-dest false Unable to cast string to Array",
            "bad-dest-item false Unable to cast value to Object",
            "non-part-dest false CalculateConstraintsToPreserve Error: parts in destination input must be a BasePart",
            "mesh-dest true 0",
            "bad-options false Unable to cast string to Dictionary",
            "bad-tol-type false argument for Key 'tolerance' needs to be a float",
            "negative-tol true 0",
            "nan-tol true 0",
            "inf-tol true 0",
            "bad-weld false argument for Key 'weldConstraintPreserve' needs to be a Enum.WeldConstraintPreserve",
            "bad-weld-enum false argument for Key 'weldConstraintPreserve' needs to be a Enum.WeldConstraintPreserve",
            "bad-drop false argument for Key 'dropAttachmentsWithoutConstraints' needs to be a boolean",
            "ball-source true 0",
            "empty-operation true 0",
            "empty-operation-dest true 0",
            "unchanged true true true true true",
        ],
    );
}

#[test]
fn calculate_constraints_returns_dropped_parents_for_empty_destination() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local main = Instance.new("Part")
        main.Size = Vector3.new(4, 4, 4)
        main.Parent = workspace
        local neighbor = Instance.new("Part")
        neighbor.Position = Vector3.new(10, 0, 0)
        neighbor.Parent = workspace
        local att = Instance.new("Attachment", main)
        att.CFrame = CFrame.new(-2, 0, 0)
        local other = Instance.new("Part")
        local otherAtt = Instance.new("Attachment", other)
        local hinge = Instance.new("HingeConstraint")
        hinge.Attachment0 = att
        hinge.Attachment1 = otherAtt
        hinge.Parent = main
        local weld = Instance.new("WeldConstraint")
        weld.Part0 = main
        weld.Part1 = neighbor
        weld.Parent = main
        local ncc = Instance.new("NoCollisionConstraint")
        ncc.Part0 = main
        ncc.Part1 = neighbor
        ncc.Parent = main
        local cutter = Instance.new("Part")
        cutter.Size = Vector3.new(10, 10, 10)
        local results = gs:SubtractAsync(main, {cutter})
        local rows = gs:CalculateConstraintsToPreserve(main, results, {weldConstraintPreserve = Enum.WeldConstraintPreserve.All})
        print(#results, #rows)
        for _, row in ipairs(rows) do
            if row.Attachment then
                print("att", row.Attachment == att, row.Constraint == hinge, row.AttachmentParent == nil, row.ConstraintParent == nil)
            elseif row.WeldConstraint then
                print("weld", row.WeldConstraint == weld, row.WeldConstraintParent == nil, row.WeldConstraintPart0 == main, row.WeldConstraintPart1 == neighbor)
            elseif row.NoCollisionConstraint then
                print("nocc", row.NoCollisionConstraint == ncc, row.NoCollisionParent == nil, row.NoCollisionPart0 == main, row.NoCollisionPart1 == neighbor)
            end
        end
        "#,
        0,
        &[
            "0 3",
            "att true true true true",
            "weld true true true true",
            "nocc true true true true",
        ],
    );
}

#[test]
fn sweep_part_async_builds_real_geometry() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local gs = game:GetService("GeometryService")
        local part = Instance.new("Part")
        part.Size = Vector3.new(2, 2, 2)
        part.Anchored = true
        local swept = gs:SweepPartAsync(part, {CFrame.new(0, 0, 0), CFrame.new(2, 0, 0)})
        print(swept.ClassName, swept:IsA("BasePart"), swept.Parent == nil,
            swept.CFrame == CFrame.new(0, 0, 0), swept.Size, swept.MeshSize,
            swept.CollisionFidelity == Enum.CollisionFidelity.Default,
            swept.RenderFidelity == Enum.RenderFidelity.Automatic,
            swept.FluidFidelity == Enum.FluidFidelity.Automatic)
        swept.Name = "Swept"
        swept.Anchored = true
        swept.Parent = workspace
        local hit = workspace:Raycast(Vector3.new(0, 10, 0), Vector3.new(0, -20, 0))
        local far = workspace:Raycast(Vector3.new(4, 10, 0), Vector3.new(0, -20, 0))
        local before = workspace:Raycast(Vector3.new(-2, 10, 0), Vector3.new(0, -20, 0))
        print(hit ~= nil and math.abs(hit.Position.Y - 1) < 0.01,
            far == nil, before == nil, hit ~= nil and hit.Instance == swept)
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "MeshPart true true true 4, 2, 2 4, 2, 2 true true true",
            "true true true true",
        ]
    );
    let dom = &rt.world().dom;
    let workspace = dom.find_service("Workspace").unwrap();
    let swept = dom.find_first_child(workspace, "Swept", false).unwrap();
    assert_eq!(dom.cframe_property(swept, "CFrame"), Some(CFrame::IDENTITY));
    assert_eq!(
        dom.vector3_property(swept, "Size"),
        Some(Vec3::new(4.0, 2.0, 2.0))
    );
    assert_eq!(
        dom.vector3_property(swept, "InitialSize"),
        Some(Vec3::new(4.0, 2.0, 2.0))
    );
    let mesh = editable_mesh(dom, swept);
    assert!((editable_mesh_volume(mesh) - 16.0).abs() < 1e-2);
    let (lo, hi) = editable_mesh_bounds(mesh);
    assert!((lo - Vec3::new(-1.0, -1.0, -1.0)).length() < 1e-3, "{lo:?}");
    assert!((hi - Vec3::new(3.0, 1.0, 1.0)).length() < 1e-3, "{hi:?}");
    let blob = dom.binary_property(swept, "PhysicalConfigData").unwrap();
    assert_eq!(physics::fidelity(&blob), Ok(0));
    let SavedCollision::Hulls { hulls, mass } = physics::decode(&blob).unwrap() else {
        panic!("expected hulls");
    };
    assert_eq!(hulls.len(), 1);
    assert!((f64::from(mass.volume) - 16.0).abs() < 1e-2, "{mass:?}");
    let sum: f64 = hulls.iter().map(hull_volume).sum();
    assert!((sum - 16.0).abs() < 1e-2, "{sum}");
}

#[test]
fn sweep_part_async_unions_adjacent_hulls_along_a_path() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local gs = game:GetService("GeometryService")
        local part = Instance.new("Part")
        part.Size = Vector3.new(2, 2, 2)
        local swept = gs:SweepPartAsync(part, {
            CFrame.new(0, 0, 0),
            CFrame.new(2, 0, 0),
            CFrame.new(2, 2, 0),
        })
        print(swept.ClassName, swept.Size)
        swept.Name = "Path"
        swept.Anchored = true
        swept.Parent = workspace
        local inside = workspace:Raycast(Vector3.new(0, 10, 0), Vector3.new(0, -20, 0))
        local arm = workspace:Raycast(Vector3.new(2.5, 10, 0), Vector3.new(0, -20, 0))
        local corner = workspace:Raycast(Vector3.new(0, 2, 10), Vector3.new(0, 0, -20))
        print(inside ~= nil, arm ~= nil, corner == nil)
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, ["MeshPart 4, 4, 2", "true true true"]);
    let dom = &rt.world().dom;
    let workspace = dom.find_service("Workspace").unwrap();
    let swept = dom.find_first_child(workspace, "Path", false).unwrap();
    assert_eq!(
        dom.vector3_property(swept, "Size"),
        Some(Vec3::new(4.0, 4.0, 2.0))
    );
    let mesh = editable_mesh(dom, swept);
    assert!((editable_mesh_volume(mesh) - 24.0).abs() < 1e-2);
    let (lo, hi) = editable_mesh_bounds(mesh);
    assert!((lo - Vec3::new(-1.0, -1.0, -1.0)).length() < 1e-3, "{lo:?}");
    assert!((hi - Vec3::new(3.0, 3.0, 1.0)).length() < 1e-3, "{hi:?}");
    let blob = dom.binary_property(swept, "PhysicalConfigData").unwrap();
    let SavedCollision::Hulls { hulls, mass } = physics::decode(&blob).unwrap() else {
        panic!("expected hulls");
    };
    assert_eq!(hulls.len(), 2);
    assert!((f64::from(mass.volume) - 24.0).abs() < 1e-2, "{mass:?}");
    for hull in &hulls {
        assert!(
            (hull_volume(hull) - 16.0).abs() < 1e-2,
            "{}",
            hull_volume(hull)
        );
    }
}

#[test]
fn sweep_part_async_handles_wedge_and_corner_wedge_single_frames() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local gs = game:GetService("GeometryService")
        local wedge = Instance.new("WedgePart")
        wedge.Size = Vector3.new(2, 2, 2)
        local sweptWedge = gs:SweepPartAsync(wedge, {CFrame.new(0, 0, 0)})
        sweptWedge.Name = "WedgeSweep"
        sweptWedge.Anchored = true
        sweptWedge.Parent = workspace
        local corner = Instance.new("CornerWedgePart")
        corner.Size = Vector3.new(2, 2, 2)
        local sweptCorner = gs:SweepPartAsync(corner, {CFrame.new(5, 0, 0)})
        sweptCorner.Name = "CornerSweep"
        sweptCorner.Anchored = true
        sweptCorner.Parent = workspace
        print(sweptWedge.ClassName, sweptWedge.Size, sweptCorner.ClassName, sweptCorner.Size)
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(out, ["MeshPart 2, 2, 2 MeshPart 2, 2, 2"]);
    let dom = &rt.world().dom;
    let workspace = dom.find_service("Workspace").unwrap();
    let wedge = dom
        .find_first_child(workspace, "WedgeSweep", false)
        .unwrap();
    let corner = dom
        .find_first_child(workspace, "CornerSweep", false)
        .unwrap();
    let wedge_mesh = editable_mesh(dom, wedge);
    assert!((editable_mesh_volume(wedge_mesh) - 4.0).abs() < 1e-2);
    let corner_mesh = editable_mesh(dom, corner);
    assert!((editable_mesh_volume(corner_mesh) - 8.0 / 3.0).abs() < 1e-2);
    let (lo, hi) = editable_mesh_bounds(corner_mesh);
    assert!((lo - Vec3::new(4.0, -1.0, -1.0)).length() < 1e-3, "{lo:?}");
    assert!((hi - Vec3::new(6.0, 1.0, 1.0)).length() < 1e-3, "{hi:?}");
    let wedge_blob = dom.binary_property(wedge, "PhysicalConfigData").unwrap();
    let SavedCollision::Hulls { mass, .. } = physics::decode(&wedge_blob).unwrap() else {
        panic!("expected hulls");
    };
    assert!((f64::from(mass.volume) - 4.0).abs() < 1e-2, "{mass:?}");
    let corner_blob = dom.binary_property(corner, "PhysicalConfigData").unwrap();
    let SavedCollision::Hulls { mass, .. } = physics::decode(&corner_blob).unwrap() else {
        panic!("expected hulls");
    };
    assert!(
        (f64::from(mass.volume) - 8.0 / 3.0).abs() < 1e-2,
        "{mass:?}"
    );
}

#[test]
fn sweep_part_async_keeps_world_space_and_input_unchanged() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local gs = game:GetService("GeometryService")
        local part = Instance.new("Part")
        part.Size = Vector3.new(2, 2, 2)
        part.CFrame = CFrame.new(10, 20, 30) * CFrame.Angles(0, math.pi / 2, 0)
        local original = part.CFrame
        local swept = gs:SweepPartAsync(part, {
            original * CFrame.new(-1, 0, 0),
            original * CFrame.new(1, 0, 0),
        })
        print(swept.ClassName, swept.Parent == nil, swept.CFrame == original,
            swept.Position == part.Position, swept.Size)
        swept.Name = "RotSweep"
        swept.Anchored = true
        swept.Parent = workspace
        local params = RaycastParams.new()
        params.FilterType = Enum.RaycastFilterType.Include
        params.FilterDescendantsInstances = {swept}
        local function ray(localX)
            local origin = original * Vector3.new(localX, 10, 0)
            local direction = original:VectorToWorldSpace(Vector3.new(0, -20, 0))
            return workspace:Raycast(origin, direction, params)
        end
        local center = ray(0)
        local inside = ray(1.5)
        local outside = ray(2.5)
        local localHit = center and original:PointToObjectSpace(center.Position) or Vector3.new(99, 99, 99)
        print(center ~= nil and math.abs(localHit.Y - 1) < 0.01, inside ~= nil, outside == nil)
        print(part.Size == Vector3.new(2, 2, 2), part.Shape == Enum.PartType.Block,
            part.Parent == nil, part.CFrame == original)
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "MeshPart true true true 4, 2, 2",
            "true true true",
            "true true true true",
        ]
    );
    let dom = &rt.world().dom;
    let workspace = dom.find_service("Workspace").unwrap();
    let swept = dom.find_first_child(workspace, "RotSweep", false).unwrap();
    let mesh = editable_mesh(dom, swept);
    assert!((editable_mesh_volume(mesh) - 16.0).abs() < 1e-2);
    let (lo, hi) = editable_mesh_bounds(mesh);
    assert!((lo - Vec3::new(-2.0, -1.0, -1.0)).length() < 1e-3, "{lo:?}");
    assert!((hi - Vec3::new(2.0, 1.0, 1.0)).length() < 1e-3, "{hi:?}");
    let blob = dom.binary_property(swept, "PhysicalConfigData").unwrap();
    let SavedCollision::Hulls { mass, .. } = physics::decode(&blob).unwrap() else {
        panic!("expected hulls");
    };
    assert!((f64::from(mass.volume) - 16.0).abs() < 1e-2, "{mass:?}");
}

#[test]
fn sweep_part_async_repeats_deterministically_and_with_identical_frames() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local gs = game:GetService("GeometryService")
        local part = Instance.new("Part")
        part.Size = Vector3.new(2, 2, 2)
        local frames = {CFrame.new(0, 0, 0), CFrame.new(2, 0, 0)}
        local first = gs:SweepPartAsync(part, frames)
        local second = gs:SweepPartAsync(part, frames)
        print(first.ClassName, second.ClassName, first ~= second,
            first.Parent == nil, second.Parent == nil,
            first.Size == second.Size, first.CFrame == second.CFrame)
        first.Name = "First"
        second.Name = "Second"
        first.Anchored = true
        second.Anchored = true
        first.Parent = workspace
        second.Parent = workspace
        local same = gs:SweepPartAsync(part, {CFrame.new(0, 0, 0), CFrame.new(0, 0, 0)})
        same.Name = "Same"
        same.Anchored = true
        same.Parent = workspace
        print(same.ClassName, same.Size, part.Parent == nil, part.Size == Vector3.new(2, 2, 2))
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "MeshPart MeshPart true true true true true",
            "MeshPart 2, 2, 2 true true",
        ]
    );
    let dom = &rt.world().dom;
    let workspace = dom.find_service("Workspace").unwrap();
    let first = dom.find_first_child(workspace, "First", false).unwrap();
    let second = dom.find_first_child(workspace, "Second", false).unwrap();
    let same = dom.find_first_child(workspace, "Same", false).unwrap();
    assert_eq!(
        dom.binary_property(first, "PhysicalConfigData"),
        dom.binary_property(second, "PhysicalConfigData")
    );
    assert_eq!(
        editable_mesh(dom, first).triangles(),
        editable_mesh(dom, second).triangles()
    );
    assert!((editable_mesh_volume(editable_mesh(dom, first)) - 16.0).abs() < 1e-2);
    assert!((editable_mesh_volume(editable_mesh(dom, same)) - 8.0).abs() < 1e-2);
    let (lo, hi) = editable_mesh_bounds(editable_mesh(dom, same));
    assert!((lo - Vec3::new(-1.0, -1.0, -1.0)).length() < 1e-3, "{lo:?}");
    assert!((hi - Vec3::new(1.0, 1.0, 1.0)).length() < 1e-3, "{hi:?}");
    let blob = dom.binary_property(same, "PhysicalConfigData").unwrap();
    let SavedCollision::Hulls { hulls, mass } = physics::decode(&blob).unwrap() else {
        panic!("expected hulls");
    };
    assert_eq!(hulls.len(), 1);
    assert!((f64::from(mass.volume) - 8.0).abs() < 1e-2, "{mass:?}");
}

#[test]
fn sweep_part_async_stores_fidelity_options() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local part = Instance.new("Part")
        local swept = gs:SweepPartAsync(part, {CFrame.new(0, 0, 0)}, {
            CollisionFidelity = Enum.CollisionFidelity.Default,
            RenderFidelity = Enum.RenderFidelity.Precise,
            FluidFidelity = Enum.FluidFidelity.UsePreciseGeometry,
        })
        print(swept.ClassName,
            swept.CollisionFidelity == Enum.CollisionFidelity.Default,
            swept.RenderFidelity == Enum.RenderFidelity.Precise,
            swept.FluidFidelity == Enum.FluidFidelity.UsePreciseGeometry)
        "#,
        0,
        &["MeshPart true true true"],
    );
}

#[test]
fn sweep_part_async_rejects_bad_input_and_unsupported_geometry() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local part = Instance.new("Part")
        part.Size = Vector3.new(2, 2, 2)
        part.Parent = workspace
        local before = #workspace:GetChildren()
        local function err(name, f)
            local ok, message = pcall(f)
            print(name, ok, message)
        end
        err("missing-part", function() return gs:SweepPartAsync() end)
        err("nil-part", function() return gs:SweepPartAsync(nil, {}) end)
        err("string-part", function() return gs:SweepPartAsync("x", {}) end)
        err("folder-part", function() return gs:SweepPartAsync(Instance.new("Folder"), {}) end)
        err("missing-cframes", function() return gs:SweepPartAsync(part) end)
        err("string-cframes", function() return gs:SweepPartAsync(part, "x") end)
        err("empty-cframes", function() return gs:SweepPartAsync(part, {}) end)
        err("string-item", function() return gs:SweepPartAsync(part, {CFrame.new(), "x"}) end)
        err("number-item", function() return gs:SweepPartAsync(part, {1}) end)
        err("nan-cframe", function() return gs:SweepPartAsync(part, {CFrame.new(0 / 0, 0, 0)}) end)
        err("string-options", function() return gs:SweepPartAsync(part, {CFrame.new()}, "x") end)
        err("box-fidelity", function()
            gs:SweepPartAsync(part, {CFrame.new()}, {CollisionFidelity = Enum.CollisionFidelity.Box})
            return nil
        end)
        err("bad-render", function()
            return gs:SweepPartAsync(part, {CFrame.new()}, {RenderFidelity = "x"})
        end)
        err("bad-fluid", function()
            return gs:SweepPartAsync(part, {CFrame.new()}, {FluidFidelity = "x"})
        end)
        err("mesh-part", function() return gs:SweepPartAsync(Instance.new("MeshPart"), {CFrame.new()}) end)
        err("part-operation", function()
            return gs:SweepPartAsync(Instance.new("UnionOperation"), {CFrame.new()})
        end)
        local ball = Instance.new("Part")
        ball.Shape = Enum.PartType.Ball
        err("ball", function() return gs:SweepPartAsync(ball, {CFrame.new()}) end)
        local cylinder = Instance.new("Part")
        cylinder.Shape = Enum.PartType.Cylinder
        err("cylinder", function() return gs:SweepPartAsync(cylinder, {CFrame.new()}) end)
        local dead = Instance.new("Part")
        dead:Destroy()
        err("destroyed-part", function() return gs:SweepPartAsync(dead, {CFrame.new()}) end)
        local zero = Instance.new("Part")
        zero.Size = Vector3.new(0, 0, 0)
        err("zero-size", function() return gs:SweepPartAsync(zero, {CFrame.new()}) end)
        print("unchanged", #workspace:GetChildren() == before,
            part.Size == Vector3.new(2, 2, 2), part.Parent == workspace)
        "#,
        0,
        &[
            "missing-part false Argument 1 missing or nil",
            "nil-part false Argument 1 missing or nil",
            "string-part false Unable to cast value to Object",
            "folder-part false Parameter 1 must be BasePart in SweepPartAsync.",
            "missing-cframes false Argument 2 missing or nil",
            "string-cframes false Unable to cast string to Array",
            "empty-cframes false GeometryService:SweepPartAsync requires at least one CFrame",
            "string-item false Unable to cast string to CoordinateFrame",
            "number-item false Unable to cast double to CoordinateFrame",
            "nan-cframe false GeometryService:SweepPartAsync requires finite CFrames",
            "string-options false Unable to cast string to Dictionary",
            "box-fidelity true nil",
            "bad-render false Invalid value \"x\" for enum RenderFidelity",
            "bad-fluid false Invalid value \"x\" for enum FluidFidelity",
            "mesh-part false GeometryService:SweepPartAsync does not support MeshPart geometry offline yet",
            "part-operation false GeometryService:SweepPartAsync does not support UnionOperation geometry offline yet",
            "ball false GeometryService:SweepPartAsync does not support curved Ball geometry offline yet",
            "cylinder false GeometryService:SweepPartAsync does not support curved Cylinder geometry offline yet",
            "destroyed-part true MeshPart",
            "zero-size false GeometryService:SweepPartAsync produced no measurable convex hull volume",
            "unchanged true true true",
        ],
    );
}

#[test]
fn split_apart_async_is_not_released() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local a = Instance.new("Part")
        local pair = gs:UnionAsync(a, {a:Clone()}, {SplitApart = false})[1]
        print(pcall(gs.SplitApartAsync, gs, {pair}))
        print(pcall(gs.SplitApartAsync, gs, {}))
        print(pcall(gs.SplitApartAsync, gs, {pair}, {UseOffCenterCoordinates = false}))
        print(pcall(gs.SplitApartAsync, gs))
        "#,
        0,
        &[
            "false GeometryService:SplitApartAsync: This API is not yet released!",
            "false GeometryService:SplitApartAsync: This API is not yet released!",
            "false GeometryService:SplitApartAsync: This API is not yet released!",
            "false Argument 1 missing or nil",
        ],
    );
}

#[test]
fn results_keep_the_main_parts_frame_and_look() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local main = Instance.new("Part")
        main.Size = Vector3.new(4, 2, 2)
        main.Position = Vector3.new(0, 10, 0)
        main.Anchored, main.CanCollide, main.Transparency = true, false, 0.25
        main.Material, main.Color = Enum.Material.Metal, Color3.new(1, 0, 0)
        main:SetAttribute("Kept", 1)
        Instance.new("Attachment", main)
        local other = Instance.new("Part")
        other.Size = Vector3.new(2, 4, 2)
        other.Position = Vector3.new(3, 10, 0)
        local out = gs:UnionAsync(main, {other}, {
            CollisionFidelity = Enum.CollisionFidelity.Box,
            RenderFidelity = Enum.RenderFidelity.Precise,
        })[1]
        print(out.Size, out.Position, out.ExtentsCFrame.Position)
        print(out.Anchored, out.CanCollide, out.Transparency, out.Material, out.Color == main.Color)
        print(out.CollisionFidelity, out.RenderFidelity, #out:GetChildren(), out:GetAttribute("Kept"))
        for _, name in {"UnionAsync", "IntersectAsync", "SubtractAsync"} do
            local alone = gs[name](gs, main, {})
            print(#alone, alone[1].ClassName, alone[1].Name, alone[1].Size)
        end
        main.Parent = workspace
        main.Position = Vector3.new(0, 10, 0)
        local old = main:SubtractAsync({other})
        print(old.Size, old.Position, old.ExtentsCFrame.Position)
        "#,
        0,
        &[
            "6, 4, 2 0, 10, 0 1, 10, 0",
            "true false 0.25 Enum.Material.Metal true",
            "Enum.CollisionFidelity.Hull Enum.RenderFidelity.Precise 0 nil",
            "1 UnionOperation Union 4, 2, 2",
            "1 UnionOperation Union 4, 2, 2",
            "1 UnionOperation Union 4, 2, 2",
            "4, 2, 2 0, 10, 0 0, 10, 0",
        ],
    );
}

#[test]
fn base_part_methods_recentre_their_result() {
    expect(
        r#"
        local main = Instance.new("Part")
        main.Size = Vector3.new(4, 2, 2)
        main.Parent = workspace
        main.Position = Vector3.new(0, 10, 0)
        local other = Instance.new("Part")
        other.Size = Vector3.new(2, 4, 2)
        other.Position = Vector3.new(1, 10, 0)
        local out = main:SubtractAsync({other})
        print(out.Size, out.Position, out.ExtentsCFrame.Position)
        "#,
        0,
        &["2, 2, 2 -1, 10, 0 -1, 10, 0"],
    );
}

#[test]
fn a_client_may_not_call_the_base_part_methods() {
    let rt = crate::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.Script",
        r#"
        local main = Instance.new("Part")
        main.Parent = workspace
        for _, name in {"UnionAsync", "IntersectAsync", "SubtractAsync"} do
            print(pcall(main[name], main, {main:Clone()}))
            print(pcall(main[name], main))
        end
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "false CSG API can only be called from the Server.",
            "false Argument 1 missing or nil",
        ]
        .repeat(3)
    );
}

#[test]
fn sweep_part_async_takes_the_parts_look() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local part = Instance.new("Part")
        part.Size = Vector3.new(2, 2, 2)
        part.Anchored, part.Material = true, Enum.Material.Metal
        part.Color = Color3.new(1, 0, 0)
        local out = gs:SweepPartAsync(part, {CFrame.new(), CFrame.new(4, 0, 0)}, {
            CollisionFidelity = Enum.CollisionFidelity.Box,
        })
        print(out.Position, out.ExtentsCFrame.Position, out.Anchored, out.CanCollide)
        print(out.Material, out.Color == part.Color, out.CollisionFidelity)
        "#,
        0,
        &[
            "0, 0, 0 2, 0, 0 true true",
            "Enum.Material.Metal true Enum.CollisionFidelity.Hull",
        ],
    );
}

#[test]
fn fragment_async_cuts_a_cell_for_each_site() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local part = Instance.new("Part")
        part.Size = Vector3.new(4, 4, 4)
        part.Position = Vector3.new(0, 10, 0)
        part.Anchored, part.Color = true, Color3.new(1, 0, 0)
        local O = part.Position
        local left, right = O + Vector3.new(-1, 0, 0), O + Vector3.new(1, 0, 0)
        local function show(label, sites, options)
            local rows = {}
            for _, entry in gs:FragmentAsync(part, sites, options) do
                local out = entry.Instance
                local centre = out.ExtentsCFrame.Position - O
                table.insert(rows, string.format("%d %s %g,%g,%g at %g,%g,%g %s %s %s %s",
                    entry.Index, out.ClassName, out.Size.X, out.Size.Y, out.Size.Z,
                    centre.X, centre.Y, centre.Z, tostring(out.Position == O),
                    tostring(out.Anchored), tostring(out.Color == part.Color), out.CollisionFidelity.Name))
            end
            table.sort(rows)
            print(label, #rows)
            for _, row in rows do
                print(row)
            end
        end
        show("two", {left, right})
        local forward, back = Vector3.new(0, 0, 1), Vector3.new(0, 0, -1)
        show("grouped", {{left + forward, left + back}, right}, {CollisionFidelity = Enum.CollisionFidelity.Box})
        local corner = {{O + Vector3.new(-1.5, 0, 0), O + Vector3.new(1.5, 0, 0)}, O}
        show("apart", corner)
        show("together", corner, {SplitApart = false})
        print(part.Parent, part.Size)
        "#,
        0,
        &[
            "two 2",
            "1 MeshPart 2,4,4 at -1,0,0 true true true Default",
            "2 MeshPart 2,4,4 at 1,0,0 true true true Default",
            "grouped 2",
            "1 MeshPart 2.75,4,4 at -0.625,0,0 true true true Hull",
            "2 MeshPart 2.25,4,4 at 0.875,0,0 true true true Hull",
            "apart 3",
            "1 MeshPart 1.25,4,4 at -1.375,0,0 true true true Default",
            "1 MeshPart 1.25,4,4 at 1.375,0,0 true true true Default",
            "2 MeshPart 1.5,4,4 at 0,0,0 true true true Default",
            "together 2",
            "1 MeshPart 4,4,4 at 0,0,0 true true true Default",
            "2 MeshPart 1.5,4,4 at 0,0,0 true true true Default",
            "nil 4, 4, 4",
        ],
    );
}

#[test]
fn a_fragments_mesh_size_is_its_share_of_the_part() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local part = Instance.new("Part")
        part.Size = Vector3.new(4, 8, 8)
        for _, shape in {Enum.PartType.Block, Enum.PartType.Wedge} do
            part.Shape = shape
            local pieces = gs:FragmentAsync(part, {Vector3.xAxis * 0.5, Vector3.xAxis * 1.5})
            for _, entry in pieces do
                print(entry.Instance.Size, entry.Instance.MeshSize)
            end
            local copy = pieces[1].Instance:Clone()
            copy.Size *= 2
            local sweep = gs:SweepPartAsync(part, {CFrame.new(), CFrame.new(4, 0, 0)})
            print(copy.MeshSize, sweep.MeshSize)
            sweep:ApplyMesh(copy)
            print(sweep.MeshSize)
        end
        "#,
        0,
        &[
            "3, 8, 8 0.75, 1, 1",
            "1, 8, 8 0.25, 1, 1",
            "0.75, 1, 1 8, 8, 8",
            "0.75, 1, 1",
            "3, 8, 8 0.75, 1, 1",
            "1, 8, 8 0.25, 1, 1",
            "0.75, 1, 1 8, 8, 8",
            "0.75, 1, 1",
        ],
    );
}

#[test]
fn a_hull_fidelity_result_collides_as_one_hull() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local part = Instance.new("Part")
        part.Size = Vector3.new(4, 4, 4)
        local function fills(options)
            local forward, back = Vector3.new(-1, 0, 1), Vector3.new(-1, 0, -1)
            for _, entry in gs:FragmentAsync(part, {{forward, back}, Vector3.new(1, 0, 0)}, options) do
                if entry.Index == 1 then
                    local out = entry.Instance
                    out.Anchored, out.Parent = true, workspace
                    local params = RaycastParams.new()
                    params.FilterType = Enum.RaycastFilterType.Include
                    params.FilterDescendantsInstances = {out}
                    local hit = workspace:Raycast(Vector3.new(0.1, 10, 0.1), Vector3.new(0, -20, 0), params)
                    out:Destroy()
                    return hit ~= nil
                end
            end
            return nil
        end
        print(fills(), fills({CollisionFidelity = Enum.CollisionFidelity.Box}))
        local other = Instance.new("Part")
        other.Size = Vector3.new(2, 4, 2)
        other.Position = Vector3.new(1, 0, 0)
        local box = {CollisionFidelity = Enum.CollisionFidelity.Box}
        for _, name in {"UnionAsync", "IntersectAsync", "SubtractAsync"} do
            print(gs[name](gs, part, {other}, box)[1].CollisionFidelity)
        end
        "#,
        0,
        &[
            "false true",
            "Enum.CollisionFidelity.Box",
            "Enum.CollisionFidelity.Hull",
            "Enum.CollisionFidelity.Box",
        ],
    );
}

#[test]
fn a_subtraction_keeps_a_requested_box_only_with_the_first_parts_bounds() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local options = {CollisionFidelity = Enum.CollisionFidelity.Box, SplitApart = false}
        local function block(x, y, size)
            local part = Instance.new("Part")
            part.Size, part.Position, part.Anchored = size, Vector3.new(x, y, 0), true
            return part
        end
        local cube = Vector3.new(4, 4, 4)
        local function show(name, a, b)
            local out = gs[name](gs, a, {b}, options)[1]
            print(out.CollisionFidelity.Name, out.Size)
        end
        show("UnionAsync", block(0, 0, cube), block(4, 0, cube))
        show("SubtractAsync", block(0, 0, cube), block(2, 2, Vector3.new(4, 4, 6)))
        show("IntersectAsync", block(0, 0, cube), block(2, 0, cube))
        show("SubtractAsync", block(0, 0, cube), block(2, 0, cube))
        show("UnionAsync", block(0, 0, cube), block(10, 0, cube))
        local wedge = Instance.new("WedgePart")
        wedge.Size, wedge.Position, wedge.Anchored = Vector3.new(6, 4, 4), Vector3.zero, true
        show("SubtractAsync", block(0, 0, cube), wedge)
        show("SubtractAsync", block(0, 0, cube), block(0, 0, Vector3.new(1, 6, 6)))
        show("SubtractAsync", block(0, 0, cube), block(20, 0, cube))
        local turned = block(0, 2.828, Vector3.new(8, 8, 8))
        turned.CFrame = turned.CFrame * CFrame.Angles(0, 0, math.rad(45))
        show("SubtractAsync", block(0, 0, cube), turned)
        local assets = game:GetService("AssetService")
        local mesh = assets:CreateEditableMesh()
        local v = {}
        for i, p in { {0, 0, 0}, {4, 0, 0}, {0, 6, 0}, {0, 0, 2}, {4, 0, 2}, {0, 6, 2} } do
            v[i] = mesh:AddVertex(Vector3.new(p[1], p[2], p[3]))
        end
        for _, t in { {1, 3, 2}, {4, 5, 6}, {1, 2, 5}, {1, 5, 4}, {2, 3, 6}, {2, 6, 5}, {3, 1, 4}, {3, 4, 6} } do
            mesh:AddTriangle(v[t[1]], v[t[2]], v[t[3]])
        end
        local made = assets:CreateMeshPartAsync(Content.fromObject(mesh), {CollisionFidelity = Enum.CollisionFidelity.Box})
        print(made.CollisionFidelity.Name)
        "#,
        0,
        &[
            "Hull 8, 4, 4",
            "Box 4, 4, 4",
            "Hull 2, 4, 4",
            "Hull 2, 4, 4",
            "Hull 14, 4, 4",
            "Box 4, 4, 4",
            "Box 4, 4, 4",
            "Box 4, 4, 4",
            "Hull 4, 1.1711459159851074, 4",
            "Hull",
        ],
    );
}

#[test]
fn a_requested_box_survives_only_a_result_centred_on_the_first_part() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local V = Vector3.new
        local function block(at, size)
            local part = Instance.new("Part")
            part.Size, part.Position, part.Anchored = size, at, true
            return part
        end
        local four = V(4, 4, 4)
        for _, c in {
            { V(0, 0, 0), four, V(4, 2, 0), four },
            { V(0, 0, 0), four, V(4, 0, 0), four },
            { V(0, 0, 0), four, V(3, 2, 0), four },
            { V(0, 0, 0), V(4, 2, 2), V(1, 0, 0), V(2, 4, 2) },
            { V(0, 0, 0), V(4, 4, 2), V(1, 0, 0), V(2, 2, 4) },
            { V(0, 0, 0), four, V(0, 0, 0), V(2, 2, 2) },
        } do
            local row = {}
            for _, name in { "UnionAsync", "IntersectAsync" } do
                local ok, out = pcall(gs[name], gs, block(c[1], c[2]), { block(c[3], c[4]) },
                    { CollisionFidelity = Enum.CollisionFidelity.Box, SplitApart = false })
                table.insert(row, ok and out[1] and out[1].CollisionFidelity.Name or "none")
            end
            print(table.concat(row, " "))
        end
        "#,
        0,
        &[
            "Hull none",
            "Hull none",
            "Hull Hull",
            "Box Hull",
            "Box Hull",
            "Box Box",
        ],
    );
}

#[test]
fn intersect_keeps_the_first_parts_space_inside_any_other() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local function block(x, size)
            local part = Instance.new("Part")
            part.Size, part.Position, part.Anchored = size, Vector3.new(x, 0, 0), true
            return part
        end
        local options = {CollisionFidelity = Enum.CollisionFidelity.Box, SplitApart = false}
        for _, case in {
            {3, Vector3.new(4, 2, 2)},
            {2, Vector3.new(2, 6, 6)},
        } do
            local first = block(0, Vector3.new(4, 4, 4))
            local out = gs:IntersectAsync(first, {block(case[1], case[2]), block(-case[1], case[2])}, options)
            print(#out, out[1].CollisionFidelity.Name, out[1].Size, out[1].Position)
        end
        "#,
        0,
        &["1 Box 4, 2, 2 0, 0, 0", "1 Box 4, 4, 4 0, 0, 0"],
    );
}
