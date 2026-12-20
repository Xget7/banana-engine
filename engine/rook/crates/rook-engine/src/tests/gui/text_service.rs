use crate::tests::*;

#[test]
fn text_service_isolates_metadata_and_reports_load_errors() {
    let mut server = Server::new(&content_options("text-service")).unwrap();
    server.run_extra_script(r#"
        local text = game:GetService("TextService")
        local p = Instance.new("GetTextBoundsParams")
        p.Text = "test"
        p.Font = Font.fromName("NotInstalled")
        assert(not pcall(function() text:GetTextBoundsAsync(p) end))
        assert(not pcall(function() text:GetTextBoundsAsync(Instance.new("Frame")) end))
        assert(not pcall(function() text:GetFamilyInfoAsync("rbxasset://fonts/families/NotInstalled.json") end))
        assert(not pcall(function() text:GetFamilyInfoAsync("") end))
        print("rejected")
        local ok = pcall(function() text:GetFamilyInfoAsync("rbxassetid://514") end)
        print("unavailable", ok)
    "#).unwrap();
    let out = step_until(&mut server, |out| out.len() >= 2);
    assert_eq!(out, ["rejected", "unavailable false"]);
}

#[test]
fn text_service_measures_rich_and_wrapped_text_on_both_sides() {
    let url = "rbxasset://fonts/families/SourceSansPro.json";
    let resolver = crate::settings::local_content();
    let family = rook_content::ContentRef::parse(url).unwrap();
    if resolver.locate_local(&family).is_none() {
        assert_ne!(std::env::var("ROOK_TEST_FONTS").as_deref(), Ok("required"));
        return;
    }
    let mut server = Server::new(&Options::default()).unwrap();
    let mut client = DataModel::new_client(&Options::default()).unwrap();
    for (is_client, width, height) in [(false, 1280, 720), (true, 320, 600), (true, 1920, 1080)] {
        let dm = if is_client { &mut client } else { &mut server };
        dm.set_viewport(width, height);
        dm.run_extra_script(r#"
            local text = game:GetService("TextService")
            local p = Instance.new("GetTextBoundsParams")
            p.Font = Font.fromEnum(Enum.Font.SourceSans)
            p.Size = 24
            p.Text = "Banana World"
            local url = p.Font.Family
            local info = text:GetFamilyInfoAsync(url)
            assert(info.Name == "Source Sans Pro" and #info.Faces > 0)
            local normal = false
            for _, f in info.Faces do
                if f.Name == "Regular" and f.Weight == Enum.FontWeight.Regular and f.Style == Enum.FontStyle.Normal then normal = true end
            end
            assert(normal)
            info.Faces[1].Name = "changed"
            assert(text:GetFamilyInfoAsync(url).Faces[1].Name ~= "changed")
            local full = text:GetTextBoundsAsync(p)
            assert(full.X > 0 and full.Y == 24, tostring(full))
            assert(full == text:GetTextSize(p.Text,24,Enum.Font.SourceSans,Vector2.new(1000,1000)))
            p.Width = full.X * 0.7
            local narrow = text:GetTextBoundsAsync(p)
            assert(narrow.Y > full.Y and narrow.X < full.X)
            p.Width = 0
            p.Text = "<i></i><u>Banana World</u>"
            assert(text:GetTextBoundsAsync(p).X > full.X)
            p.RichText = true
            assert(text:GetTextBoundsAsync(p) == full)
            p.Text = "Banana\nWorld"
            assert(text:GetTextBoundsAsync(p).Y == 48)
            p.Text = ""
            assert(text:GetTextBoundsAsync(p).X == 0)
            print("measured")
        "#).unwrap();
        dm.run_for(0.15);
        assert_eq!(lines(dm), ["measured"]);
    }
}

#[test]
fn suspended_font_requests_share_one_download_and_resume_in_order() {
    let client = DataModel::new_client(&content_options("text-service-async")).unwrap();
    let url = "rbxassetid://171";
    client
        .run_extra_script(
            r#"
        local text = game:GetService("TextService")
        local id = "rbxassetid://171"
        for i = 1,2 do
            task.spawn(function()
                local family = text:GetFamilyInfoAsync(id)
                assert(family.Faces[1].Style == Enum.FontStyle.Italic)
                assert(family.Faces[1].Weight == Enum.FontWeight.Bold)
                print(i, family.Name)
                family.Faces[1].Style = nil
            end)
        end
        local p = Instance.new("GetTextBoundsParams")
        p.Font = Font.fromId(171)
        p.Text = "Suspended"
        task.spawn(function()
            local ok, message = pcall(function() return text:GetTextBoundsAsync(p) end)
            assert(not ok and string.find(message,"Unable to load font"))
            print("face failed")
        end)
        p.Font = Font.fromName("Missing")
        p:Destroy()
        print("waiting")
    "#,
        )
        .unwrap();
    assert_eq!(lines(&client), ["waiting"]);
    let rt = client.runtime();
    assert_eq!(rt.world_mut().gui.take_font_requests(), [url]);
    let family = br#"{"name":"Synthetic","faces":[{"name":"Bold Italic","weight":700,"style":"italic","assetId":"rbxassetid://172"}]}"#;
    rt.deliver_font(url, Some(Arc::from(family.as_slice())));
    assert_eq!(lines(&client), ["1 Synthetic", "2 Synthetic"]);
    assert_eq!(
        rt.world_mut().gui.take_font_requests(),
        ["rbxassetid://172"]
    );
    rt.deliver_font("rbxassetid://172", None);
    assert_eq!(lines(&client), ["face failed"]);
    client
        .run_extra_script(
            r#"
        local t = game:GetService("TextService")
        print(t:GetFamilyInfoAsync("rbxassetid://171").Name)
    "#,
        )
        .unwrap();
    assert_eq!(lines(&client), ["Synthetic"]);
    assert!(rt.world_mut().gui.take_font_requests().is_empty());
}
