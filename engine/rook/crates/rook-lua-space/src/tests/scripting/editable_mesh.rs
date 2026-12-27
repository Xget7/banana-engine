use crate::tests::*;
use rook_dom::{EditableMesh, InstanceId};

/// Run a script with an EditableMesh named `Mesh` under Workspace.
fn mesh_log(source: &str) -> Vec<String> {
    mesh_log_with(false, source)
}

fn add_mesh(dom: &mut Dom, ws: InstanceId, name: &str, fixed_size: bool) -> InstanceId {
    let mesh = dom.create_by_name("EditableMesh").unwrap();
    dom.set_name(mesh, name.into()).unwrap();
    dom.set_parent(mesh, Some(ws)).unwrap();
    if fixed_size {
        *dom.editable_mesh_mut(mesh).unwrap() = EditableMesh::new(true);
    }
    mesh
}

fn mesh_log_with(fixed_size: bool, source: &str) -> Vec<String> {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    add_mesh(&mut dom, ws, "Mesh", fixed_size);
    add_mesh(&mut dom, ws, "Spare", false);
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    finish(&rt, 0)
}

#[track_caller]
fn expect_mesh(source: &str, lines: &[&str]) {
    let out = mesh_log(source);
    assert_eq!(out, lines, "\nsource:\n{source}");
}

#[allow(dead_code)]
fn mesh_instance(fixed_size: bool) -> (Dom, InstanceId, InstanceId) {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    let mesh = add_mesh(&mut dom, ws, "Mesh", fixed_size);
    add_mesh(&mut dom, ws, "Spare", false);
    (dom, ws, mesh)
}

#[test]
fn triangle_attributes_topology_and_stable_ids() {
    expect_mesh(
        r#"
        local m = workspace.Mesh
        local v1 = m:AddVertex(Vector3.new(0, 0, 0))
        local v2 = m:AddVertex(Vector3.new(1, 0, 0))
        local v3 = m:AddVertex(Vector3.new(0, 1, 0))
        local f = m:AddTriangle(v1, v2, v3)
        print("ids", type(v1), v1 ~= v2, v1 ~= f, m:IdDebugString(v1), m:IdDebugString(f))
        print("vertices", #m:GetVertices(), m:GetVertices()[1] == v1)
        print("faces", #m:GetFaces(), m:GetFaces()[1] == f)
        local fv = m:GetFaceVertices(f)
        print("corners", #fv, fv[1] == v1, fv[2] == v2, fv[3] == v3)
        local fn, fu, fc = m:GetFaceNormals(f), m:GetFaceUVs(f), m:GetFaceColors(f)
        print("auto counts", #fn, #fu, #fc, #m:GetNormals(), #m:GetUVs(), #m:GetColors())
        print("corner unique", fn[1] ~= fn[2], fu[1] ~= fu[2], fc[1] ~= fc[2])
        local n = m:GetNormal(fn[1])
        print("normal", n.X, n.Y, n.Z, m:GetNormal(fn[2]) == n)
        print("uv", m:GetUV(fu[1]).X, m:GetUV(fu[1]).Y, m:GetUV(fu[2]).X)
        local c, a = m:GetColor(fc[1]), m:GetColorAlpha(fc[1])
        print("color", c.R, c.G, c.B, a)
        print("corner attr", m:GetVertexFaceNormal(v2, f) == fn[2], m:GetVertexFaceUV(v2, f) == fu[2], m:GetVertexFaceColor(v2, f) == fc[2])
        local vn = m:GetVertexNormals(v1)
        print("vertex attrs", #vn, vn[1] == fn[1], #m:GetVertexUVs(v1), #m:GetVertexColors(v1))
        print("vertex faces", #m:GetVertexFaces(v1), m:GetVertexFaces(v1)[1] == f)
        print("with attr", m:GetFacesWithNormal(fn[1])[1] == f, m:GetFacesWithUV(fu[1])[1] == f, m:GetFacesWithColor(fc[1])[1] == f)
        print("verts with attr", m:GetVerticesWithNormal(fn[2])[1] == v2, m:GetVerticesWithUV(fu[2])[1] == v2, m:GetVerticesWithColor(fc[2])[1] == v2)
        print("deprecated", m:GetFacesWithAttribute(v2)[1] == f, m:GetVerticesWithAttribute(fn[2])[1] == v2)
        print("bounds", m:GetCenter().X, m:GetCenter().Y, m:GetSize().X, m:GetSize().Y)

        -- Edit attribute values in place.
        local uv = m:GetVertexFaceUV(v1, f)
        m:SetUV(uv, Vector2.new(0.25, 0.75))
        print("uv set", m:GetUV(uv).X, m:GetUV(uv).Y, m:GetUV(m:GetVertexFaceUV(v1, f)).X)
        m:SetNormal(fn[1], Vector3.new(0, 0, 5))
        print("normal set", m:GetNormal(fn[1]).Z)
        m:ResetNormal(fn[1])
        print("normal reset", m:GetNormal(fn[1]).X, m:GetNormal(fn[1]).Y, m:GetNormal(fn[1]).Z)
        local cn = m:AddNormal(Vector3.new(0, 0, -1))
        local cu = m:AddUV(Vector2.new(2, 3))
        local cc = m:AddColor(Color3.new(1, 0, 0), 0.5)
        m:SetFaceNormals(f, {cn, cn, cn})
        m:SetFaceUVs(f, {cu, cu, cu})
        m:SetFaceColors(f, {cc, cc, cc})
        print("face set", m:GetVertexFaceNormal(v1, f) == cn, m:GetUV(m:GetVertexFaceUV(v2, f)) == Vector2.new(2, 3), m:GetColorAlpha(m:GetVertexFaceColor(v3, f)))
        m:SetColor(cc, Color3.new(0, 1, 0))
        m:SetColorAlpha(cc, 0.25)
        local c2 = m:GetColor(cc)
        print("color set", c2.R, c2.G, c2.B, m:GetColorAlpha(cc))
        m:SetVertexFaceNormal(v1, f, fn[1])
        m:SetVertexFaceUV(v1, f, fu[1])
        m:SetVertexFaceColor(v1, f, fc[1])
        print("corner set", m:GetVertexFaceNormal(v1, f) == fn[1], m:GetVertexFaceUV(v1, f) == fu[1], m:GetVertexFaceColor(v1, f) == fc[1])

        -- Move a vertex: auto normal follows geometry.
        m:SetFaceNormals(f, {fn[1], fn[2], fn[3]})
        m:SetPosition(v3, Vector3.new(0, 0, 1))
        local nn = m:GetNormal(fn[1])
        print("moved", m:GetPosition(v3).Z, nn.X, nn.Y, nn.Z, m:GetSize().Z)

        -- A quad sharing an edge reuses the shared vertices' attributes.
        local v4 = m:AddVertex(Vector3.new(1, 1, 0))
        local q = m:AddFace(v2, v3, v4, v1)
        local qv, qn, qu, qc = m:GetFaceVertices(q), m:GetFaceNormals(q), m:GetFaceUVs(q), m:GetFaceColors(q)
        print("quad", #qv, qv[1] == v2, qn[1] == m:GetVertexFaceNormal(v2, f), qu[4] == m:GetVertexFaceUV(v1, f), qc[1] == m:GetVertexFaceColor(v2, f))

        -- Removing a face keeps vertices and attributes until RemoveUnused.
        local oldv = m:GetVertices()
        m:RemoveFace(q)
        print("remove face", #m:GetFaces(), #m:GetVertices(), m:IdDebugString(q))
        local badOk, badErr = pcall(function() return m:GetFaceVertices(q) end)
        print("removed face invalid", badOk, badErr:match("Invalid id") ~= nil)
        local removed = m:RemoveUnused()
        print("unused", #removed > 0, #m:GetVertices(), #m:GetUVs())
        local v5 = m:AddVertex(Vector3.new(0, 0, 0))
        local v6 = m:AddVertex(Vector3.new(1, 0, 0))
        local v7 = m:AddVertex(Vector3.new(1, 1, 0))
        local f2 = m:AddTriangle(v5, v6, v7)
        m:SetFaceUVs(f2, {m:AddUV(Vector2.new(0, 0)), m:AddUV(Vector2.new(1, 0)), m:AddUV(Vector2.new(1, 1))})
        local f3 = m:AddTriangle(v5, v7, m:AddVertex(Vector3.new(0, 1, 0)))
        print("stable", v5 > v4 and v5 > oldv[1], f2 ~= f, #m:GetFaces(), #m:GetVertexFaces(v5))

        local f4 = m:AddFace(v5, v6, v7, m:AddVertex(Vector3.new(0, 1, 0)))
        local _, before = #m:GetFaces(), m:GetFaceVertices(f4)
        m:Triangulate()
        print("quad id gone", pcall(function() return m:GetFaceVertices(f4) end))
        f4 = m:GetFaces()[#m:GetFaces()]
        local after = m:GetFaceVertices(f4)
        print("triangulated", #before, #m:GetFaces(), #after, #m:GetFaceVertices(m:GetFaces()[#m:GetFaces()]))
        print("attrs kept", m:GetFaceNormals(f4)[1] == m:GetVertexFaceNormal(f4 and m:GetFaceVertices(f4)[1] or v5, f4))

        -- SetFaceVertices turns a triangle into a quad and back, keeping its ID.
        m:SetFaceVertices(f4, {v5, v6, v7, v1})
        print("quadify", #m:GetFaceVertices(f4), #m:GetFaceNormals(f4), #m:GetFaceUVs(f4))
        m:SetFaceVertices(f4, {v5, v6, v7})
        print("triagain", #m:GetFaceVertices(f4), #m:GetFaces())
        "#,
        &[
            "ids number true true v1 f1",
            "vertices 3 true",
            "faces 1 true",
            "corners 3 true true true",
            "auto counts 3 3 3 3 3 3",
            "corner unique true true true",
            "normal 0 0 1 true",
            "uv 0 0 0",
            "color 1 1 1 1",
            "corner attr true true true",
            "vertex attrs 1 true 1 1",
            "vertex faces 1 true",
            "with attr true true true",
            "verts with attr true true true",
            "deprecated true true",
            "bounds 0.5 0.5 1 1",
            "uv set 0.25 0.75 0.25",
            "normal set 5",
            "normal reset 0 0 1",
            "face set true true 0.501960813999176",
            "color set 0 1 0 0.250980406999588",
            "corner set true true true",
            "moved 1 0 -1 0 1",
            "quad 4 true true true true",
            "remove face 1 4 f2",
            "removed face invalid false true",
            "unused true 3 2",
            "stable true true 3 2",
            "quad id gone false Invalid id",
            "triangulated 4 5 3 3",
            "attrs kept true",
            "quadify 4 4 4",
            "triagain 3 5",
        ],
    );
}

#[test]
fn queries_measure_local_geometry() {
    expect_mesh(
        r#"
        local m = workspace.Mesh
        local v0 = m:AddVertex(Vector3.new(0, 0, 0))
        local v1 = m:AddVertex(Vector3.new(2, 0, 0))
        local v2 = m:AddVertex(Vector3.new(0, 2, 0))
        local f = m:AddTriangle(v0, v1, v2)
        local function near(a, b) return math.abs(a - b) < 1e-4 end

        print("closest vertex", m:FindClosestVertex(Vector3.new(0.1, 0.1, 5)) == v0)
        local near3 = m:FindVerticesWithinSphere(Vector3.new(1, 1, 0), 1.42)
        local near1 = m:FindVerticesWithinSphere(Vector3.new(0.5, 0, 0), 1.1)
        print("sphere", #near3, #near1, near1[1] == v0)
        print("sphere exact", #m:FindVerticesWithinSphere(Vector3.new(0, 0, 0), 0), #m:FindVerticesWithinSphere(Vector3.new(0, 0, 0), 2))
        print("negative radius", pcall(function() return m:FindVerticesWithinSphere(Vector3.new(0, 0, 0), -1) end))

        local face, point, bary, a, b, c = m:FindClosestPointOnSurface(Vector3.new(1, 1, 5))
        print("closest surface", face == f, point.X, point.Y, point.Z, near(bary.X + bary.Y + bary.Z, 1))
        local corners = {[a] = true, [b] = true, [c] = true}
        print("surface vertices", corners[v0] == true or corners[v1] == true or corners[v2] == true,
            near(m:GetPosition(a).X * bary.X + m:GetPosition(b).X * bary.Y + m:GetPosition(c).X * bary.Z, point.X))
        local face2, point2, bary2, a2, b2 = m:FindClosestPointOnSurface(Vector3.new(3, 0.2, 6))
        print("closest outside", face2 == f, point2.X, point2.Y, point2.Z, bary2.Y > 0.99, b2 == v1)

        local hitFace, hitPoint, hitBary, h1, h2, h3 = m:RaycastLocal(Vector3.new(0.2, 0.2, 1), Vector3.new(0, 0, -2))
        print("ray hit", hitFace == f, near(hitPoint.X, 0.2), hitPoint.Z, near(hitBary.X + hitBary.Y + hitBary.Z, 1))
        print("ray bary", near(hitPoint.X, m:GetPosition(h1).X * hitBary.X + m:GetPosition(h2).X * hitBary.Y + m:GetPosition(h3).X * hitBary.Z))
        local backFace, backPoint = m:RaycastLocal(Vector3.new(0.2, 0.2, -1), Vector3.new(0, 0, 2))
        print("ray back", backFace == f, backPoint.Z == 0)
        print("ray miss", m:RaycastLocal(Vector3.new(3, 3, 1), Vector3.new(0, 0, -2)) == nil)
        print("ray parallel", m:RaycastLocal(Vector3.new(0, 0, 1), Vector3.new(1, 0, 0)) == nil)
        print("ray short", m:RaycastLocal(Vector3.new(0.2, 0.2, 1), Vector3.new(0, 0, -0.5)) == nil, m:RaycastLocal(Vector3.new(0.2, 0.2, 1), Vector3.new(0, 0, -1)) == nil)
        print("ray zero", m:RaycastLocal(Vector3.new(0.2, 0.2, 1), Vector3.new(0, 0, 0)) == nil)

        -- A quad's query results name 3 of its 4 corners and weights summing to 1.
        local w = workspace.Spare
        local p0 = w:AddVertex(Vector3.new(0, 0, 0))
        local p1 = w:AddVertex(Vector3.new(2, 0, 0))
        local p2 = w:AddVertex(Vector3.new(0, 2, 0))
        local p3 = w:AddVertex(Vector3.new(2, 2, 0))
        local q = w:AddFace(p0, p1, p3, p2)
        local qf, qp, qb, q1, q2, q3 = w:RaycastLocal(Vector3.new(0.5, 0.25, 2), Vector3.new(0, 0, -4))
        local set = {[q1] = true, [q2] = true, [q3] = true}
        print("quad ray", qf == q, qp.Z, near(qb.X + qb.Y + qb.Z, 1), (set[p0] and 1 or 0) + (set[p1] and 1 or 0) + (set[p3] and 1 or 0) + (set[p2] and 1 or 0))
        local cf, cp, cb, c1, c2, c3 = w:FindClosestPointOnSurface(Vector3.new(0.5, 0.25, 1))
        print("quad closest", cf == q, near(cp.X, 0.5), near(cp.Y, 0.25), near(cb.X + cb.Y + cb.Z, 1), c1 ~= c2 and c2 ~= c3 and c1 ~= c3)

        -- Adjacency follows shared edges, not a single shared vertex.
        local x = workspace.Mesh
        local t0 = x:AddVertex(Vector3.new(5, 0, 0))
        local t1 = x:AddVertex(Vector3.new(6, 0, 0))
        local t2 = x:AddVertex(Vector3.new(5, 1, 0))
        local t3 = x:AddVertex(Vector3.new(6, 1, 0))
        local t4 = x:AddVertex(Vector3.new(7, 2, 0))
        local t5 = x:AddVertex(Vector3.new(5, 2, 0))
        local f1 = x:AddTriangle(t0, t1, t2)
        local f2 = x:AddTriangle(t3, t2, t1)
        local f3 = x:AddTriangle(t1, t4, t5)
        local af = x:GetAdjacentFaces(f1)
        print("adjacent faces", #af, af[1] == f2, #x:GetAdjacentFaces(f3) == 0)
        local av = x:GetAdjacentVertices(t1)
        print("adjacent vertices", #av, #x:GetAdjacentVertices(t0))
        print("adjacent invalid", pcall(function() return x:GetAdjacentVertices(9999) end))

        -- Weld a vertex seam across tolerance and keep corner attributes.
        local b0 = w:AddVertex(Vector3.new(2, 0.001, 0))
        local b1 = w:AddVertex(Vector3.new(2, 2, 0))
        local b2 = w:AddVertex(Vector3.new(0, 2, 0))
        local fb = w:AddTriangle(b0, b1, b2)
        local beforeUv = w:GetFaceUVs(fb)[1]
        local merged = w:MergeVertices(0.01)
        local count = 0
        for old, new in pairs(merged) do count += 1 end
        print("merged", count, #w:GetVertices())
        print("merged faces", w:GetFaceVertices(fb)[1] == p1, w:GetFaceUVs(fb)[1] == beforeUv, #w:GetAdjacentFaces(q))
        print("merge invalid", pcall(function() return w:MergeVertices(-1) end))
        local c0 = w:AddVertex(Vector3.new(9, 9, 9))
        local c1 = w:AddVertex(Vector3.new(9, 9, 9))
        local c2 = w:AddVertex(Vector3.new(9, 9, 9))
        local zero = w:MergeVertices(0)
        print("merge zero", zero[tostring(c1)] == c0, zero[tostring(c2)] == c0, zero[tostring(b2)], zero[c1])
        "#,
        &[
            "closest vertex true",
            "sphere 3 1 true",
            "sphere exact 1 3",
            "negative radius false radius must be a finite number of 0 or more",
            "closest surface true 1 1 0 true",
            "surface vertices true true",
            "closest outside true 2 0 0 true true",
            "ray hit true true 0 true",
            "ray bary true",
            "ray back true true",
            "ray miss true",
            "ray parallel true",
            "ray short true true",
            "ray zero true",
            "quad ray true 0 true 3",
            "quad closest true true true true true",
            "adjacent faces 1 true true",
            "adjacent vertices 5 2",
            "adjacent invalid false Unexpected EditableMesh id type. Expected Vertex id, received value that doesn't appear to be an id",
            "merged 0 7",
            "merged faces true true 1",
            "merge invalid false mergeTolerance must be a finite number of 0 or more",
            "merge zero true true nil nil",
        ],
    );
}

#[test]
fn batch_methods_read_write_create_and_remove() {
    expect_mesh(
        r#"
        local m = workspace.Mesh
        local vs = m:BatchAdd(Enum.MeshAttribute.Vertex, {
            Vector3.new(0, 0, 0), Vector3.new(1, 0, 0), Vector3.new(0, 1, 0),
        })
        local n = m:BatchAdd(Enum.MeshAttribute.Normal, {Vector3.new(0, 0, 2)})[1]
        local u = m:BatchAdd(Enum.MeshAttribute.UV, {Vector2.new(0.5, 0.25)})[1]
        local c = m:BatchAdd(Enum.MeshAttribute.Color, {Color3.new(1, 0.5, 0)}, {0.75})[1]
        local faces = m:BatchAdd(Enum.MeshAttribute.Face, {{vs[1], vs[2], vs[3]}})
        local f = faces[1]
        print("batch add", #vs, #faces, m:GetPosition(vs[2]).X, m:GetNormal(n).Z, m:GetUV(u).X, m:GetColorAlpha(c))

        local ps, pnil = m:BatchGetValues(vs)
        print("get positions", #ps, pnil == nil, ps[3].Y)
        local ns, nnil = m:BatchGetValues({n})
        local us, unil = m:BatchGetValues({u})
        local cs, cas = m:BatchGetValues({c})
        print("get attrs", ns[1].Z, nnil == nil, us[1].Y, unil == nil, cs[1].G, cas[1])
        local empty, enil = m:BatchGetValues({})
        print("get empty", #empty, enil == nil)
        print("get mixed", pcall(function() return m:BatchGetValues({vs[1], n}) end))
        print("get face id", pcall(function() return m:BatchGetValues({f}) end))
        print("get bad id", pcall(function() return m:BatchGetValues({9999}) end))

        print("add bad normal", pcall(function() return m:BatchAdd(Enum.MeshAttribute.Normal, {5}) end))
        print("add bad face", pcall(function() return m:BatchAdd(Enum.MeshAttribute.Face, {{vs[1], 9999, vs[2]}}) end))
        print("add bad color", pcall(function() return m:BatchAdd(Enum.MeshAttribute.Color, {Color3.new(1, 1, 1)}) end))

        -- Write several elements; an invalid ID partway keeps earlier writes.
        local ok = pcall(function()
            m:BatchSetValues({vs[1], 999999}, {Vector3.new(5, 5, 5), Vector3.new(6, 6, 6)})
        end)
        print("partial set", ok, m:GetPosition(vs[1]).X, m:GetPosition(vs[2]).X)
        m:BatchSetValues({vs[1]}, {Vector3.new(0, 0, 0)})
        m:BatchSetValues({n}, {Vector3.new(0, 1, 0)})
        m:SetFaceNormals(f, {n, n, n})
        print("set normal", m:GetNormal(n).Y)
        m:BatchSetValues({n}, nil)
        print("reset normal", m:GetNormal(n).X, m:GetNormal(n).Y, m:GetNormal(n).Z)
        m:BatchSetValues({u}, {Vector2.new(0.2, 0.8)})
        m:BatchSetValues({c}, {Color3.new(0, 0, 1)})
        print("set values", math.abs(m:GetUV(u).X - 0.2) < 1e-6, m:GetColor(c).B)
        m:BatchSetValues({c}, {0.25})
        print("set alpha", m:GetColorAlpha(c))
        print("set mismatch", pcall(function() return m:BatchSetValues({vs[1], vs[2]}, {Vector3.new()}) end))
        print("set nil nonnormal", pcall(function() return m:BatchSetValues({u}, nil) end))

        -- Face attribute get/set, including per-corner vertex IDs.
        m:BatchSetFaceAttributes({f}, {{n, n, n}})
        local fn = m:GetFaceNormals(f)
        print("set face normals", fn[1] == n, fn[3] == n)
        local before = m:BatchGetFaceAttributes(Enum.MeshAttribute.Vertex, {f})
        print("face attrs", before[1][1] == vs[1], m:BatchGetFaceAttributes(Enum.MeshAttribute.Normal, {f})[1][2] == n)
        print("face uv/color", #m:BatchGetFaceAttributes(Enum.MeshAttribute.UV, {f})[1], #m:BatchGetFaceAttributes(Enum.MeshAttribute.Color, {f})[1])
        print("face attr errors", pcall(function() return m:BatchGetFaceAttributes(Enum.MeshAttribute.Face, {f}) end))
        print("face attr bad face", pcall(function() return m:BatchGetFaceAttributes(Enum.MeshAttribute.Normal, {9999}) end))
        print("set face wrong len", pcall(function() return m:BatchSetFaceAttributes({f}, {{n, n}}) end))
        print("set face mixed", pcall(function() return m:BatchSetFaceAttributes({f}, {{n, u, n}}) end))
        print("set face missing", pcall(function() return m:BatchSetFaceAttributes({f, 9999}, {{n,n,n},{n,n,n}}) end))
        m:BatchSetFaceAttributes({f}, {{vs[3], vs[2], vs[1]}})
        print("set face vertices", m:GetFaceVertices(f)[1] == vs[3], m:GetFaceNormals(f)[1] == n)
        m:BatchSetFaceAttributes({f}, {{vs[1], vs[2], vs[3]}})

        -- Vertex and vertex-face attribute reads/writes.
        local va = m:BatchGetVertexAttributes(Enum.MeshAttribute.Normal, {vs[1]})
        local vf = m:BatchGetVertexAttributes(Enum.MeshAttribute.Face, {vs[1]})
        print("vertex attrs", va[1][1] == m:GetVertexNormals(vs[1])[1], vf[1][1] == f)
        print("vertex attr errors", pcall(function() return m:BatchGetVertexAttributes(Enum.MeshAttribute.Vertex, {vs[1]}) end))
        local vfa = m:BatchGetVertexFaceAttributes(Enum.MeshAttribute.Normal, {vs[1]}, {f})
        print("vertex face attr", vfa[1] == m:GetVertexFaceNormal(vs[1], f))
        print("vfa errors", pcall(function() return m:BatchGetVertexFaceAttributes(Enum.MeshAttribute.Vertex, {vs[1]}, {f}) end))
        print("vfa lengths", pcall(function() return m:BatchGetVertexFaceAttributes(Enum.MeshAttribute.Normal, {vs[1], vs[2]}, {f}) end))
        m:BatchSetVertexFaceAttributes({vs[1]}, {f}, {u})
        print("set vertex face", m:GetVertexFaceUV(vs[1], f) == u)
        print("set vfa mixed", pcall(function() return m:BatchSetVertexFaceAttributes({vs[1], vs[2]}, {f, f}, {u, n}) end))
        local extra = m:AddVertex(Vector3.new(4, 4, 0))
        local ncOk, ncErr = pcall(function() return m:BatchSetVertexFaceAttributes({extra}, {f}, {n}) end)
        print("set vfa not corner", ncOk, ncErr:match("is not a corner of face") ~= nil)

        -- BatchRemove is all-or-nothing and collapses duplicates.
        local f2 = m:AddTriangle(vs[1], vs[2], m:AddVertex(Vector3.new(1, 1, 0)))
        local dupOk = pcall(function() m:BatchRemove({f, f}) end)
        print("remove dup", dupOk, #m:GetFaces(), m:GetFaces()[1] == f2)
        local badOk = pcall(function() m:BatchRemove({f2, 9999}) end)
        print("remove atomic", badOk, #m:GetFaces(), m:GetFaces()[1] == f2)
        print("remove after", pcall(function() return m:BatchRemove({f}) end))
        print("remove bad type", pcall(function() return m:BatchRemove("bad") end))
        "#,
        &[
            "batch add 3 1 1 2 0.5 0.7529411911964417",
            "get positions 3 true 1",
            "get attrs 2 true 0.25 true 0.501960813999176 0.7529411911964417",
            "get empty 0 false",
            "get mixed false IDs of different attribute types cannot be mixed",
            "get face id false ID 8589934593 is not a vertex, normal, UV or color",
            "get bad id false Invalid mesh ID 9999",
            "add bad normal false Unable to cast double to Vector3",
            "add bad face false Unexpected EditableMesh id type. Expected Vertex id, received value that doesn't appear to be an id",
            "add bad color false Argument 3 missing or nil",
            "partial set false 5 1",
            "set normal 1",
            "reset normal 0 0 1",
            "set values true 1",
            "set alpha 0.250980406999588",
            "set mismatch false ids and values must have the same length",
            "set nil nonnormal false values can only be nil to reset normal IDs",
            "set face normals true true",
            "face attrs true true",
            "face uv/color 3 3",
            "face attr errors false MeshAttribute.Face is not supported by BatchGetFaceAttributes",
            "face attr bad face false Invalid id",
            "set face wrong len false Face 8589934593 has 3 corners, got 2 attribute IDs",
            "set face mixed false Cannot mix normal and UV IDs in one batch",
            "set face missing false Invalid id",
            "set face vertices true true",
            "vertex attrs true true",
            "vertex attr errors false MeshAttribute.Vertex is not supported by BatchGetVertexAttributes",
            "vertex face attr true",
            "vfa errors false MeshAttribute.Vertex is not supported by BatchGetVertexFaceAttributes",
            "vfa lengths false vertexIds and faceIds must have the same length",
            "set vertex face true",
            "set vfa mixed false Cannot mix UV and normal IDs in one batch",
            "set vfa not corner false true",
            "remove dup true 1 true",
            "remove atomic false 1 true",
            "remove after false Invalid id",
            "remove bad type false BatchRemove: faceIds must be an array",
        ],
    );
}

#[test]
fn bones_skinning_and_facs_poses() {
    expect_mesh(
        r#"
        local m = workspace.Mesh
        local root = m:AddBone({Name = "Root", CFrame = CFrame.new(1, 2, 3), Virtual = false})
        local jaw = m:AddBone({Name = "Jaw", ParentId = root, CFrame = CFrame.new(0, 1, 0), Virtual = true})
        local brow = m:AddBone({Name = "Brow", CFrame = CFrame.new(), Virtual = true})
        print("bones", #m:GetBones(), m:GetBones()[1] ~= root, m:GetBoneByName("Jaw") == jaw)
        local cf = m:GetBoneCFrame(root)
        print("bone props", cf.Position.X, cf.Position.Y, cf.Position.Z, m:GetBoneName(jaw), m:GetBoneIsVirtual(jaw), m:GetBoneIsVirtual(root))
        print("parent", m:GetBoneParent(jaw) == root, m:GetBoneParent(root) == 0, m:GetBoneParent(brow) == 0)
        m:SetBoneCFrame(root, CFrame.new(4, 5, 6))
        m:SetBoneIsVirtual(brow, false)
        m:SetBoneName(brow, "Eyebrow")
        local cf2 = m:GetBoneCFrame(root)
        print("bone set", cf2.Position.X, m:GetBoneName(brow), m:GetBoneIsVirtual(brow))
        m:SetBoneIsVirtual(brow, true)
        m:SetBoneParent(brow, jaw)
        print("reparent", m:GetBoneParent(brow) == jaw)
        print("dup name", pcall(function() return m:AddBone({Name = "Root", CFrame = CFrame.new(), Virtual = false}) end))
        print("missing name", pcall(function() return m:AddBone({}) end))
        print("missing cframe", pcall(function() return m:AddBone({Name = "Partial"}) end))
        print("missing virtual", pcall(function() return m:AddBone({Name = "Partial", CFrame = CFrame.new()}) end))
        print("long name", pcall(function() return m:AddBone({Name = string.rep("x", 101), CFrame = CFrame.new(), Virtual = false}) end))
        print("bad parent", pcall(function() return m:AddBone({Name = "Orphan", ParentId = 9999, CFrame = CFrame.new(), Virtual = false}) end))
        print("unknown bone", pcall(function() return m:GetBoneName(9999) end))
        print("unknown name", pcall(function() return m:GetBoneByName("Nope") end))
        print("dup rename", pcall(function() return m:SetBoneName(jaw, "Root") end))
        print("self parent", pcall(function() return m:SetBoneParent(jaw, jaw) end))
        local a = m:AddBone({Name = "A", CFrame = CFrame.new(), Virtual = true})
        local b = m:AddBone({Name = "B", CFrame = CFrame.new(), Virtual = true})
        m:SetBoneParent(a, b)
        print("cycle", pcall(function() return m:SetBoneParent(b, a) end))
        m:SetBoneParent(brow, 0)

        -- Skinning: bones, weights and cleanup when a bone is removed.
        local v = m:AddVertex(Vector3.new(0, 0, 0))
        local v2 = m:AddVertex(Vector3.new(1, 0, 0))
        print("weights before", #m:GetVertexBones(v), #m:GetVertexBoneWeights(v))
        m:SetVertexBones(v, {jaw, brow})
        print("skin bones", #m:GetVertexBones(v), m:GetVertexBones(v)[1] == jaw, m:GetVertexBoneWeights(v)[1])
        m:SetVertexBoneWeights(v, {0.75, 0.25})
        local w = m:GetVertexBoneWeights(v)
        print("skin weights", string.format("%.8f %.8f", w[1], w[2]))
        print("skin errors", (pcall(function() return m:SetVertexBones(v, {jaw, jaw}) end)),
            (pcall(function() return m:SetVertexBoneWeights(v, {1}) end)),
            (pcall(function() return m:SetVertexBoneWeights(v, {2, 0}) end)),
            (pcall(function() return m:SetVertexBones(v, {jaw, brow, root, a, b}) end)),
            (pcall(function() return m:SetVertexBones(9999, {jaw}) end)))

        -- FACS base and corrective poses on virtual bones only.
        print("facs nonvirtual", pcall(function() return m:SetFacsPose(Enum.FacsActionUnit.JawDrop, {root}, {CFrame.new()}) end))
        m:SetFacsPose(Enum.FacsActionUnit.JawDrop, {jaw}, {CFrame.new(0, 2, 0)})
        local poseBones, poseCFs = m:GetFacsPose(Enum.FacsActionUnit.JawDrop)
        print("facs set", #poseBones, poseBones[1] == jaw, poseCFs[1].Position.Y)
        local poses = m:GetFacsPoses()
        print("facs poses", #poses, poses[1] == Enum.FacsActionUnit.JawDrop, poses[1].Name)
        m:SetFacsBonePose(Enum.FacsActionUnit.JawDrop, brow, CFrame.new(1, 0, 0))
        local pb2, pc2 = m:GetFacsPose(Enum.FacsActionUnit.JawDrop)
        print("facs bone pose", #pb2, pb2[1] == jaw, pb2[2] == brow, pc2[2].Position.X)
        local emptyB, emptyC = m:GetFacsPose(Enum.FacsActionUnit.MouthLeft)
        print("facs empty", #emptyB, #emptyC)
        m:SetFacsPose(Enum.FacsActionUnit.JawDrop, {jaw, brow}, {CFrame.new(0, 2, 0), CFrame.new(1, 0, 0)})
        local pb3 = m:GetFacsPose(Enum.FacsActionUnit.JawDrop)
        print("facs replace", #pb3)

        local actions = {Enum.FacsActionUnit.JawDrop, Enum.FacsActionUnit.MouthLeft}
        m:SetFacsCorrectivePose(actions, {jaw, brow}, {CFrame.new(0, 3, 0), CFrame.new(2, 0, 0)})
        print("corrective poses", #m:GetFacsCorrectivePoses(), #m:GetFacsCorrectivePoses()[1])
        local rpB, rpC = m:GetFacsCorrectivePose({Enum.FacsActionUnit.MouthLeft, Enum.FacsActionUnit.JawDrop})
        print("corrective get", #rpB, rpB[1] == jaw, rpC[1].Position.Y)
        print("corrective errors", (pcall(function() return m:SetFacsCorrectivePose({Enum.FacsActionUnit.JawDrop}, {jaw}, {CFrame.new()}) end)),
            (pcall(function() return m:SetFacsCorrectivePose({Enum.FacsActionUnit.JawDrop, Enum.FacsActionUnit.JawDrop}, {jaw}, {CFrame.new()}) end)),
            (pcall(function() return m:SetFacsCorrectivePose(actions, {root}, {CFrame.new()}) end)),
            (pcall(function() return m:SetFacsCorrectivePose(actions, {jaw, brow}, {CFrame.new()}) end)),
            (pcall(function() return m:GetFacsCorrectivePose({Enum.FacsActionUnit.JawDrop}) end)))
        print("set pose mismatch", pcall(function() return m:SetFacsPose(Enum.FacsActionUnit.JawDrop, {jaw, brow}, {CFrame.new()}) end))

        -- Removing a bone clears skinning weights and pose references.
        m:RemoveBone(jaw)
        print("removed bone", #m:GetBones(), (pcall(function() return m:GetBoneName(jaw) end)))
        local wb = m:GetVertexBones(v)
        local ww = m:GetVertexBoneWeights(v)
        print("skin cleanup", #wb, wb[1] == brow, string.format("%.8f", ww[1]))
        local ppB, ppC = m:GetFacsPose(Enum.FacsActionUnit.JawDrop)
        print("pose cleanup", #ppB, ppB[1] == brow, ppC[1].Position.X)
        print("corrective cleanup", #m:GetFacsCorrectivePoses())
        print("remove bad bone", pcall(function() return m:RemoveBone(9999) end))
        print("removed name lookup", pcall(function() return m:GetBoneByName("Jaw") end))
        "#,
        &[
            "bones 3 true true",
            "bone props 1 2 3 Jaw true false",
            "parent true true true",
            "bone set 4 Eyebrow false",
            "reparent true",
            "dup name false A bone named \"Root\" already exists",
            "missing name false Missing bone Name value",
            "missing cframe false Missing bone CFrame value",
            "missing virtual false Missing bone Virtual value",
            "long name false Bone names can be at most 100 characters",
            "bad parent false Invalid id",
            "unknown bone false Invalid id",
            "unknown name false No bone named \"Nope\"",
            "dup rename false A bone named \"Root\" already exists",
            "self parent false A bone cannot be its own parent",
            "cycle false Setting this parent would create a cycle in the bone hierarchy",
            "weights before 0 0",
            "skin bones 2 true 0",
            "skin weights 0.75294119 0.25098041",
            "skin errors false false false false false",
            "facs nonvirtual false Only virtual bones can be used in Facs Poses, unable to use bone \"Root\", id 25769803777",
            "facs set 1 true 2",
            "facs poses 1 true JawDrop",
            "facs bone pose 2 true true 1",
            "facs empty 0 0",
            "facs replace 2",
            "corrective poses 1 2",
            "corrective get 2 true 3",
            "corrective errors false false false false false",
            "set pose mismatch false Expected the same number of bone IDs and CFrames, got 2 and 1",
            "removed bone 4 false",
            "skin cleanup 1 true 0.25098041",
            "pose cleanup 1 true 1",
            "corrective cleanup 1",
            "remove bad bone false Invalid id",
            "removed name lookup false No bone named \"Jaw\"",
        ],
    );
}

fn fixed_mesh_log(source: &str) -> Vec<String> {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    let mesh = add_mesh(&mut dom, ws, "Mesh", false);
    add_mesh(&mut dom, ws, "Spare", false);
    let mut m = EditableMesh::new(false);
    let v0 = m.add_vertex(glam::Vec3::new(0.0, 0.0, 0.0)).unwrap();
    let v1 = m.add_vertex(glam::Vec3::new(1.0, 0.0, 0.0)).unwrap();
    let v2 = m.add_vertex(glam::Vec3::new(0.0, 1.0, 0.0)).unwrap();
    let v3 = m.add_vertex(glam::Vec3::new(1.0, 1.0, 0.0)).unwrap();
    m.add_triangle(v0, v1, v2).unwrap();
    m.add_face(&[v0, v1, v3, v2]).unwrap();
    m.add_bone("Root".into(), None, rook_types::CFrame::IDENTITY, true)
        .unwrap();
    *dom.editable_mesh_mut(mesh).unwrap() = m.into_fixed_size();
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    finish(&rt, 0)
}

#[test]
fn fixed_size_allows_values_and_refuses_topology() {
    let out = fixed_mesh_log(
        r#"
        local m = workspace.Mesh
        print("fixed", m.FixedSize)
        print("write fixed", pcall(function() m.FixedSize = false end))
        local vs = m:GetVertices()
        local f = m:GetFaces()[1]
        local n = m:GetFaceNormals(f)[1]
        local u = m:GetFaceUVs(f)[1]
        local c = m:GetFaceColors(f)[1]
        m:SetPosition(vs[1], Vector3.new(2, 3, 4))
        m:SetNormal(n, Vector3.new(0, 0, 1))
        m:SetUV(u, Vector2.new(0.1, 0.2))
        m:SetColor(c, Color3.new(0.5, 0.25, 0.125))
        m:SetColorAlpha(c, 0.5)
        m:SetFaceNormals(f, {n, n, n})
        m:BatchSetValues({vs[1]}, {Vector3.new(5, 5, 5)})
        print("values ok", m:GetPosition(vs[1]).X, m:GetNormal(n).Z, m:GetUV(u).X, m:GetColorAlpha(c), m:GetFaceNormals(f)[2] == n)
        print("topology denied",
            (pcall(function() return m:AddVertex(Vector3.new()) end)),
            (pcall(function() return m:AddFace(vs[1], vs[2], vs[3]) end)),
            (pcall(function() return m:AddTriangle(vs[1], vs[2], vs[3]) end)),
            (pcall(function() return m:AddNormal() end)),
            (pcall(function() return m:AddUV(Vector2.zero) end)),
            (pcall(function() return m:AddColor(Color3.new(), 1) end)),
            (pcall(function() return m:AddBone({Name = "Other", CFrame = CFrame.new(), Virtual = false}) end)),
            (pcall(function() return m:BatchAdd(Enum.MeshAttribute.Vertex, {Vector3.new()}) end)))
        print("remove denied",
            (pcall(function() return m:RemoveFace(f) end)),
            (pcall(function() return m:RemoveUnused() end)),
            (pcall(function() return m:Clear() end)),
            (pcall(function() return m:Triangulate() end)),
            (pcall(function() return m:MergeVertices(0) end)),
            (pcall(function() return m:BatchRemove({f}) end)),
            (pcall(function() return m:RemoveBone(m:GetBones()[1]) end)))
        print("still intact", #m:GetVertices(), #m:GetFaces(), #m:GetBones())
        "#,
    );
    assert_eq!(
        out,
        [
            "fixed true",
            "write fixed false The current thread cannot write 'FixedSize' (lacking capability RobloxEngine)",
            "values ok 5 1 0.10000000149011612 0.501960813999176 true",
            "topology denied false false false false false false false false",
            "remove denied false false false false false false false",
            "still intact 4 2 1",
        ]
    );
}

#[test]
fn every_member_rejects_an_invalid_input_or_denied_operation() {
    let out = mesh_log(
        r#"
        local m = workspace.Mesh
        local tested = {}
        local failed = {}
        local function bad(name, f)
            tested[name] = (tested[name] or 0) + 1
            local ok = pcall(f)
            if ok then table.insert(failed, name) end
        end
        local function denied(name)
            bad(name, function()
                local fn = m[name]
                return fn(workspace)
            end)
        end

        bad("AddBone", function() m:AddBone("bad") end)
        bad("AddColor", function() m:AddColor(Color3.new(), nil) end)
        bad("AddFace", function() m:AddFace(9999, 9998, 9997) end)
        bad("AddNormal", function() m:AddNormal("bad") end)
        bad("AddTriangle", function() m:AddTriangle(9999, 1, 2) end)
        bad("AddUV", function() m:AddUV(5) end)
        bad("AddVertex", function() m:AddVertex("bad") end)
        bad("BatchAdd", function() m:BatchAdd(Enum.MeshAttribute.Vertex, 5) end)
        bad("BatchGetFaceAttributes", function() m:BatchGetFaceAttributes(Enum.MeshAttribute.Face, {999}) end)
        bad("BatchGetValues", function() m:BatchGetValues({9999}) end)
        bad("BatchGetVertexAttributes", function() m:BatchGetVertexAttributes(Enum.MeshAttribute.Vertex, {9999}) end)
        bad("BatchGetVertexFaceAttributes", function() m:BatchGetVertexFaceAttributes(Enum.MeshAttribute.Face, {9999}, {1}) end)
        bad("BatchRemove", function() m:BatchRemove({9999}) end)
        bad("BatchSetFaceAttributes", function() m:BatchSetFaceAttributes({9999}, {{1, 2, 3}}) end)
        bad("BatchSetValues", function() m:BatchSetValues({9999}, {Vector3.new()}) end)
        bad("BatchSetVertexFaceAttributes", function() m:BatchSetVertexFaceAttributes({9999}, {9999}, {9999}) end)
        denied("Clear")
        denied("Destroy")
        bad("FindClosestPointOnSurface", function() m:FindClosestPointOnSurface(5) end)
        bad("FindClosestVertex", function() m:FindClosestVertex(5) end)
        bad("FindVerticesWithinSphere", function() m:FindVerticesWithinSphere(Vector3.new(), -1) end)
        bad("GetAdjacentFaces", function() m:GetAdjacentFaces(9999) end)
        bad("GetAdjacentVertices", function() m:GetAdjacentVertices(9999) end)
        bad("GetBoneByName", function() m:GetBoneByName("None") end)
        bad("GetBoneCFrame", function() m:GetBoneCFrame(9999) end)
        bad("GetBoneIsVirtual", function() m:GetBoneIsVirtual(9999) end)
        bad("GetBoneName", function() m:GetBoneName(9999) end)
        bad("GetBoneParent", function() m:GetBoneParent(9999) end)
        denied("GetBones")
        denied("GetCenter")
        bad("GetColor", function() m:GetColor(9999) end)
        bad("GetColorAlpha", function() m:GetColorAlpha(9999) end)
        denied("GetColors")
        bad("GetFaceColors", function() m:GetFaceColors(9999) end)
        bad("GetFaceNormals", function() m:GetFaceNormals(9999) end)
        denied("GetFaces")
        bad("GetFacesWithColor", function() m:GetFacesWithColor(9999) end)
        bad("GetFacesWithNormal", function() m:GetFacesWithNormal(9999) end)
        bad("GetFacesWithUV", function() m:GetFacesWithUV(9999) end)
        bad("GetFaceUVs", function() m:GetFaceUVs(9999) end)
        bad("GetFaceVertices", function() m:GetFaceVertices(9999) end)
        bad("GetFacsCorrectivePose", function() m:GetFacsCorrectivePose({Enum.FacsActionUnit.JawDrop}) end)
        denied("GetFacsCorrectivePoses")
        bad("GetFacsPose", function() m:GetFacsPose("bad") end)
        denied("GetFacsPoses")
        bad("GetNormal", function() m:GetNormal(9999) end)
        denied("GetNormals")
        bad("GetPosition", function() m:GetPosition(9999) end)
        denied("GetSize")
        bad("GetUV", function() m:GetUV(9999) end)
        denied("GetUVs")
        bad("GetVertexBones", function() m:GetVertexBones(9999) end)
        bad("GetVertexBoneWeights", function() m:GetVertexBoneWeights(9999) end)
        bad("GetVertexColors", function() m:GetVertexColors(9999) end)
        bad("GetVertexFaceColor", function() m:GetVertexFaceColor(9999, 9998) end)
        bad("GetVertexFaceNormal", function() m:GetVertexFaceNormal(9999, 9998) end)
        bad("GetVertexFaces", function() m:GetVertexFaces(9999) end)
        bad("GetVertexFaceUV", function() m:GetVertexFaceUV(9999, 9998) end)
        bad("GetVertexNormals", function() m:GetVertexNormals(9999) end)
        bad("GetVertexUVs", function() m:GetVertexUVs(9999) end)
        denied("GetVertices")
        bad("GetVerticesWithColor", function() m:GetVerticesWithColor(9999) end)
        bad("GetVerticesWithNormal", function() m:GetVerticesWithNormal(9999) end)
        bad("GetVerticesWithUV", function() m:GetVerticesWithUV(9999) end)
        bad("IdDebugString", function() m:IdDebugString(9999) end)
        bad("MergeVertices", function() m:MergeVertices(-1) end)
        bad("RaycastLocal", function() m:RaycastLocal(5, Vector3.new()) end)
        bad("RemoveBone", function() m:RemoveBone(9999) end)
        bad("RemoveFace", function() m:RemoveFace(9999) end)
        denied("RemoveUnused")
        bad("ResetNormal", function() m:ResetNormal(9999) end)
        bad("SetBoneCFrame", function() m:SetBoneCFrame(9999, CFrame.new()) end)
        bad("SetBoneIsVirtual", function() m:SetBoneIsVirtual(9999, true) end)
        bad("SetBoneName", function() m:SetBoneName(9999, "x") end)
        bad("SetBoneParent", function() m:SetBoneParent(9999, 0) end)
        bad("SetColor", function() m:SetColor(9999, Color3.new()) end)
        bad("SetColorAlpha", function() m:SetColorAlpha(9999, 0.5) end)
        bad("SetFaceColors", function() m:SetFaceColors(9999, {}) end)
        bad("SetFaceNormals", function() m:SetFaceNormals(9999, {}) end)
        bad("SetFaceUVs", function() m:SetFaceUVs(9999, {}) end)
        bad("SetFaceVertices", function() m:SetFaceVertices(9999, {}) end)
        bad("SetFacsBonePose", function() m:SetFacsBonePose(Enum.FacsActionUnit.JawDrop, 9999, CFrame.new()) end)
        bad("SetFacsCorrectivePose", function() m:SetFacsCorrectivePose({Enum.FacsActionUnit.JawDrop}, {9999}, {CFrame.new()}) end)
        bad("SetFacsPose", function() m:SetFacsPose(Enum.FacsActionUnit.JawDrop, {9999}, {CFrame.new()}) end)
        bad("SetNormal", function() m:SetNormal(9999, Vector3.new()) end)
        bad("SetPosition", function() m:SetPosition(9999, Vector3.new()) end)
        bad("SetUV", function() m:SetUV(9999, Vector2.zero) end)
        bad("SetVertexBones", function() m:SetVertexBones(9999, {}) end)
        bad("SetVertexBoneWeights", function() m:SetVertexBoneWeights(9999, {}) end)
        bad("SetVertexFaceColor", function() m:SetVertexFaceColor(9999, 9998, 9997) end)
        bad("SetVertexFaceNormal", function() m:SetVertexFaceNormal(9999, 9998, 9997) end)
        bad("SetVertexFaceUV", function() m:SetVertexFaceUV(9999, 9998, 9997) end)
        denied("Triangulate")
        bad("GetFacesWithAttribute", function() m:GetFacesWithAttribute(9999) end)
        bad("GetVerticesWithAttribute", function() m:GetVerticesWithAttribute(9999) end)

        local names = {
            "AddBone","AddColor","AddFace","AddNormal","AddTriangle","AddUV","AddVertex",
            "BatchAdd","BatchGetFaceAttributes","BatchGetValues","BatchGetVertexAttributes",
            "BatchGetVertexFaceAttributes","BatchRemove","BatchSetFaceAttributes","BatchSetValues",
            "BatchSetVertexFaceAttributes","Clear","Destroy","FindClosestPointOnSurface",
            "FindClosestVertex","FindVerticesWithinSphere","GetAdjacentFaces","GetAdjacentVertices",
            "GetBoneByName","GetBoneCFrame","GetBoneIsVirtual","GetBoneName","GetBoneParent",
            "GetBones","GetCenter","GetColor","GetColorAlpha","GetColors","GetFaceColors",
            "GetFaceNormals","GetFaces","GetFacesWithColor","GetFacesWithNormal","GetFacesWithUV",
            "GetFaceUVs","GetFaceVertices","GetFacsCorrectivePose","GetFacsCorrectivePoses",
            "GetFacsPose","GetFacsPoses","GetNormal","GetNormals","GetPosition","GetSize","GetUV",
            "GetUVs","GetVertexBones","GetVertexBoneWeights","GetVertexColors","GetVertexFaceColor",
            "GetVertexFaceNormal","GetVertexFaces","GetVertexFaceUV","GetVertexNormals","GetVertexUVs",
            "GetVertices","GetVerticesWithColor","GetVerticesWithNormal","GetVerticesWithUV",
            "IdDebugString","MergeVertices","RaycastLocal","RemoveBone","RemoveFace","RemoveUnused",
            "ResetNormal","SetBoneCFrame","SetBoneIsVirtual","SetBoneName","SetBoneParent",
            "SetColor","SetColorAlpha","SetFaceColors","SetFaceNormals","SetFaceUVs",
            "SetFaceVertices","SetFacsBonePose","SetFacsCorrectivePose","SetFacsPose","SetNormal",
            "SetPosition","SetUV","SetVertexBones","SetVertexBoneWeights","SetVertexFaceColor",
            "SetVertexFaceNormal","SetVertexFaceUV","Triangulate","GetFacesWithAttribute",
            "GetVerticesWithAttribute",
        }
        local covered, missing = 0, {}
        for _, name in ipairs(names) do
            if tested[name] then covered += 1 else table.insert(missing, name) end
        end
        print("rejected", #failed == 0, covered, #names)
        if #failed > 0 then print("unexpected ok", table.concat(failed, ",")) end
        if #missing > 0 then print("missing", table.concat(missing, ",")) end
        "#,
    );
    assert_eq!(out, ["rejected true 95 95"]);
}

#[test]
fn clear_destroy_isolate_and_clean_up() {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    let mesh = add_mesh(&mut dom, ws, "Mesh", false);
    let spare = add_mesh(&mut dom, ws, "Spare", false);
    let rt = Runtime::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source(
        "Workspace.Script",
        r#"
        local m = workspace.Mesh
        local s = workspace.Spare
        print("kind", m.ClassName, m:IsA("EditableMesh"), m:IsA("Instance"), pcall(function() return Instance.new("EditableMesh") end))
        local v = m:AddVertex(Vector3.new(1, 2, 3))
        local s1 = s:AddVertex(Vector3.new(4, 5, 6))
        s:AddTriangle(s1, s:AddVertex(Vector3.new(5, 5, 6)), s:AddVertex(Vector3.new(4, 6, 6)))
        print("isolated", #m:GetVertices(), #s:GetVertices(), #m:GetFaces(), #s:GetFaces())
        m:SetPosition(v, Vector3.new(9, 9, 9))
        print("separate edits", m:GetPosition(v).X, s:GetPosition(s1).X)
        m:Clear()
        local oldOk = pcall(function() return m:GetPosition(v) end)
        print("clear", #m:GetVertices(), #m:GetFaces(), #m:GetColors(), oldOk)
        local nv = m:AddVertex(Vector3.new(1, 1, 1))
        print("first id repeats", nv == v, #s:GetVertices())
        s:Destroy()
        local deadOk = pcall(function() return s:GetVertices() end)
        print("destroy", workspace:FindFirstChild("Spare") == nil, deadOk)
        print("mesh alive", #m:GetVertices(), #m:GetFaces())
        "#,
        None,
    )
    .unwrap();
    let out: Vec<String> = rt.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(
        out,
        [
            "kind EditableMesh true false false Unable to create an Instance of type \"EditableMesh\"",
            "isolated 1 3 0 1",
            "separate edits 9 4",
            "clear 0 0 0 false",
            "first id repeats true 3",
            "destroy true true",
            "mesh alive 1 0",
        ]
    );
    let w = rt.world();
    assert!(w.dom.editable_mesh(spare).is_none());
    let m = w.dom.editable_mesh(mesh).expect("Mesh keeps its geometry");
    assert_eq!(m.get_vertices().len(), 1);
}

#[test]
fn clear_releases_every_element_kind_and_keeps_fixed_size() {
    let mut m = EditableMesh::new(false);
    let a = m.add_vertex(glam::Vec3::ZERO).unwrap();
    let b = m.add_vertex(glam::Vec3::X).unwrap();
    let c = m.add_vertex(glam::Vec3::Y).unwrap();
    let f = m.add_triangle(a, b, c).unwrap();
    let n = m.add_normal(Some(glam::Vec3::Z)).unwrap();
    let u = m.add_uv(glam::Vec2::ZERO).unwrap();
    let col = m
        .add_color(rook_types::Color3::new(1.0, 0.0, 0.0), 1.0)
        .unwrap();
    let bone = m
        .add_bone("Bone".into(), None, rook_types::CFrame::IDENTITY, true)
        .unwrap();
    m.set_facs_pose(0, &[(bone, rook_types::CFrame::IDENTITY)])
        .unwrap();
    m.set_vertex_bones(a, &[bone]).unwrap();
    m.set_vertex_bone_weights(a, &[1.0]).unwrap();
    m.clear().unwrap();
    for id in [a, b, c, f, n, u, col] {
        assert!(m.id_debug_string(id).is_ok());
        assert!(m.id_kind(id).is_none(), "id {id} should be gone");
    }
    assert!(m.get_normal(n).is_err());
    assert!(m.get_bone_name(bone).is_err());
    assert!(m.get_bones().is_empty());
    assert!(m.get_facs_poses().is_empty());
    assert!(m.get_vertices().is_empty());
    assert!(m.get_faces().is_empty());
    let fresh = m.add_vertex(glam::Vec3::ZERO).unwrap();
    assert!(fresh == a, "serials start over after a clear");
    let mut fixed = m.into_fixed_size();
    assert!(fixed.fixed_size());
    assert!(fixed.clear().is_err());
    assert!(fixed.add_vertex(glam::Vec3::ZERO).is_err());
}

#[test]
fn bones_list_in_creation_order_and_a_destroyed_mesh_is_empty_and_fixed() {
    expect_core(
        r###"
        local assets = game:GetService("AssetService")
        local mesh = assets:CreateEditableMesh()
        for i = 1, 3 do
            mesh:AddBone({ Name = "B" .. i, ParentId = 0, CFrame = CFrame.identity, Virtual = false })
        end
        local names = {}
        for _, id in mesh:GetBones() do
            table.insert(names, mesh:GetBoneName(id))
        end
        print(table.concat(names, ","))
        mesh:Destroy()
        print(#mesh:GetVertices(), mesh:GetSize())
        print(pcall(mesh.AddVertex, mesh, Vector3.zero))
        print(pcall(mesh.Clear, mesh))
        print(select("#", mesh:RaycastLocal(Vector3.zAxis, -Vector3.zAxis)))
        "###,
        0,
        &[
            "B1,B2,B3",
            "0 -inf, -inf, -inf",
            "false EditableMesh is fixed-size, adding or removing elements is not allowed in-experience",
            "false EditableMesh is fixed-size, adding or removing elements is not allowed in-experience",
            "0",
        ],
    );
}

#[test]
fn virtual_bones_list_first_and_moves_swap_places() {
    expect_core(
        r###"
        local assets = game:GetService("AssetService")
        local function build(specs)
            local mesh, ids = assets:CreateEditableMesh(), {}
            for _, spec in specs do
                ids[spec[1]] = mesh:AddBone({ Name = spec[1], ParentId = 0, CFrame = CFrame.identity, Virtual = spec[2] })
            end
            return mesh, ids
        end
        local function list(mesh)
            local names = {}
            for _, id in mesh:GetBones() do
                table.insert(names, mesh:GetBoneName(id))
            end
            print(table.concat(names, ","))
        end
        local mesh, ids = build({ { "d", true }, { "c", false }, { "b", true }, { "a", false }, { "e", true } })
        list(mesh)
        mesh:SetBoneIsVirtual(ids.c, true)
        list(mesh)
        mesh:SetBoneIsVirtual(ids.d, false)
        list(mesh)
        mesh, ids = build({ { "a", false }, { "b", false }, { "c", false }, { "d", false }, { "e", false } })
        mesh:RemoveBone(ids.b)
        list(mesh)
        mesh:RemoveBone(ids.a)
        list(mesh)
        mesh:AddBone({ Name = "f", ParentId = 0, CFrame = CFrame.identity, Virtual = false })
        list(mesh)
        mesh:RemoveBone(ids.d)
        list(mesh)
        "###,
        0,
        &[
            "d,b,e,a,c",
            "d,b,e,c,a",
            "c,b,e,d,a",
            "a,e,c,d",
            "d,e,c",
            "d,e,c,f",
            "f,e,c",
        ],
    );
}
