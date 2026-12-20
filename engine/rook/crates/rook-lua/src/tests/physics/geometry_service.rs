use crate::tests::*;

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
            "false invalid argument #2 to 'GenerateFragmentSites' (table expected, got string)",
            "false SiteSpacing must be a positive number",
            "false Unable to cast string to double",
            "false Unable to cast double to Vector3",
            "false Radius must be a positive number",
        ],
    );
}

/// The service exists on demand and the CSG methods stay honest errors
/// rather than returning a copy or a box.
#[test]
fn geometry_service_csg_members_stay_unimplemented() {
    expect(
        r#"
        local gs = game:GetService("GeometryService")
        local part = Instance.new("Part")
        local ok, message = pcall(function() return gs:UnionAsync(part, {}) end)
        print(ok, string.find(message, "not implemented in Rook yet", 1, true) ~= nil)
        print(gs.ClassName, gs:IsA("Instance"))
        "#,
        0,
        &["false true", "GeometryService true"],
    );
}
