use rook_dom::{Dom, InstanceId};
use rook_lua::runtime::scheduler::Clock;
use rook_lua_interface::InterfaceRuntime;
use rook_types::{Color3, UDim2, Value, Vector2};

use super::*;

fn set(dom: &mut Dom, id: InstanceId, name: &str, value: Value) {
    dom.set_property_by_name(id, name, value).unwrap();
}

fn add(dom: &mut Dom, class: &str, parent: InstanceId) -> InstanceId {
    let id = dom.create_by_name(class).unwrap();
    dom.set_parent(id, Some(parent)).unwrap();
    id
}

fn covered_by_red() -> Dom {
    let mut dom = Dom::new();
    let workspace = dom.get_service("Workspace").unwrap();
    let camera = add(&mut dom, "Camera", workspace);
    set(
        &mut dom,
        camera,
        "ViewportSize",
        Value::Vector2(Vector2::new(256.0, 256.0)),
    );
    set(
        &mut dom,
        workspace,
        "CurrentCamera",
        Value::Ref(Some(camera.to_ref())),
    );
    let players = dom.get_service("Players").unwrap();
    let player = add(&mut dom, "Player", players);
    set(
        &mut dom,
        players,
        "LocalPlayer",
        Value::Ref(Some(player.to_ref())),
    );
    let player_gui = add(&mut dom, "PlayerGui", player);
    let gui = add(&mut dom, "ScreenGui", player_gui);
    let cover = add(&mut dom, "Frame", gui);
    set(
        &mut dom,
        cover,
        "Size",
        Value::UDim2(UDim2::from_scale(1.0, 1.0)),
    );
    let red = Value::Color3(Color3::new(1.0, 0.0, 0.0));
    set(&mut dom, cover, "BackgroundColor3", red);
    dom
}

fn red_at_center(pixels: &[u8]) -> bool {
    let at = (128 * 256 + 128) * 4;
    pixels[at] > 200 && pixels[at + 1] < 60 && pixels[at + 2] < 60
}

#[test]
fn screen_gui_is_in_a_screenshot_only_when_asked_and_stays_on_the_window() {
    let Ok(mut renderer) = Renderer::headless() else {
        return;
    };
    rook_lua_interface::register();
    let runtime =
        rook_lua_services::new(covered_by_red(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    runtime.world_mut().is_client = true;
    runtime.set_screen_capture(true);
    runtime
        .run_source(
            "Workspace.Script",
            "local s = game:GetService('CaptureService')
            for _, mode in { Enum.UICaptureMode.None, Enum.UICaptureMode.All } do
                s:TakeScreenshotCaptureAsync(function(result) print(result) end, { UICaptureMode = mode })
            end",
            None,
        )
        .unwrap();
    runtime.sync_gui();
    let camera = Camera::look_at(glam::Vec3::new(0.0, 5.0, 10.0), glam::Vec3::ZERO);
    let screen = {
        let mut world = runtime.world_mut();
        let world = &mut *world;
        world.gui.draw(&world.dom)
    };
    renderer.set_gui(Some(&screen), None);
    assert!(red_at_center(
        &renderer.render_to_image(256, 256, &camera).unwrap()
    ));

    let mut captures = Captures::default();
    let job = captures.job(&runtime, 256, 256).expect("a request waits");
    captures.deliver(&runtime);
    assert!(runtime.take_log().is_empty());
    job(&mut renderer, &camera);
    let taken = captures.waiting.as_ref().unwrap().1.recv().unwrap();
    assert!(!red_at_center(&taken.bare.unwrap().pixels));
    assert!(red_at_center(&taken.with_screen_gui.unwrap().pixels));
    assert!(red_at_center(
        &renderer.render_to_image(256, 256, &camera).unwrap()
    ));
}

#[test]
fn a_screenshot_with_no_window_to_read_answers_no_device_support() {
    let runtime = rook_lua_services::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    runtime.world_mut().is_client = true;
    runtime.set_screen_capture(true);
    runtime
        .run_source(
            "Workspace.Script",
            "game:GetService('CaptureService'):TakeScreenshotCaptureAsync(function(result) print(result) end)",
            None,
        )
        .unwrap();
    let mut captures = Captures::default();
    drop(captures.job(&runtime, 0, 0));
    captures.deliver(&runtime);
    let log: Vec<_> = runtime.take_log().into_iter().map(|e| e.message).collect();
    assert_eq!(log, ["Enum.ScreenshotCaptureResult.NoDeviceSupport"]);
}
