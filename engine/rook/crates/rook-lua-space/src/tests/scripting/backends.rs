use crate::runtime::scheduler::Clock;
use crate::tests::*;

#[test]
fn a_video_sampler_is_never_made_without_a_video() {
    expect(
        r#"
        local service = game:GetService("VideoService")
        local content = Content.fromUri("rbxassetid://1")
        local function show(...) print(select(2, pcall(service.CreateVideoSamplerAsync, service, ...))) end
        show(content)
        show(content, { Size = Enum.VideoSampleSize.Large })
        show(content, { Size = "Huge" })
        show("video")
        show()
        show(5)
        show(content, 5)
        print(pcall(function() Instance.new("VideoSampler") end))
        "#,
        0,
        &[
            "VideoSampler can only be created on the Client",
            "VideoSampler can only be created on the Client",
            "VideoSampler can only be created on the Client",
            "VideoSampler can only be created on the Client",
            "Argument 1 missing or nil",
            "Unable to cast double to Content",
            "Unable to cast double to Dictionary",
            "false Unable to create an Instance of type \"VideoSampler\"",
        ],
    );
}

#[test]
fn a_video_sampler_with_no_video_has_no_samples() {
    let mut dom = Dom::new();
    let sampler = dom.create_by_name("VideoSampler").unwrap();
    let rt = crate::new(dom, Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    let handle = crate::api::instance::push_instance(rt.lua(), sampler).unwrap();
    rt.lua().globals().set("sampler", handle).unwrap();
    rt.lua()
        .load(
            r#"
            local samples = sampler:GetSamplesAtTimesAsync({ 0, 0.5, 100 })
            assert(sampler.TimeLength == 0)
            assert(type(samples) == "table" and next(samples) == nil)
            local ok, message = pcall(function() sampler:GetSamplesAtTimesAsync() end)
            assert(not ok and message == "Argument 1 missing or nil", message)
            ok, message = pcall(function() sampler:GetSamplesAtTimesAsync({ "soon" }) end)
            assert(not ok and message == "Unable to cast string to double", message)
            "#,
        )
        .exec()
        .unwrap();
}
