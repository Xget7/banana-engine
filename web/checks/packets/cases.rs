// Exercise changes that the camera sweep may never encounter.
use crate::{
    codec::{Receiver, Sender},
    wire::Packet,
};
use glam::{Mat3, Vec3};
use rook_render::{
    Camera, DrawShape, LightShape, LocalLight, PartInstance, Scene, SceneChange, ToRender,
    remote::RemoteScene,
};
use rook_types::PartShape;
use wasm_bindgen::prelude::*;

fn motion(changed: Vec<usize>, moved: Vec<usize>) -> SceneChange {
    SceneChange::Parts {
        changed,
        moved,
        lighting: false,
        highlights: false,
        post: false,
    }
}

#[wasm_bindgen]
pub fn exercise() -> Result<(), String> {
    let mut near = Scene::default();
    let mut far = Scene::default();
    let mut keeper = RemoteScene::default();
    let mut sender = Sender::default();
    let mut receiver = Receiver::default();
    let mut legacy = Receiver::default();
    let lamp = LocalLight {
        position: Vec3::ZERO,
        shape: LightShape::Point,
        color: [1.; 3],
        brightness: 1.,
        range: 10.,
        shadows: false,
        part: (Vec3::ZERO, Vec3::ONE),
    };
    let block = PartInstance::plain(
        DrawShape::Part(PartShape::Block),
        Vec3::ZERO,
        Mat3::IDENTITY,
        Vec3::ONE,
    );
    near.parts.push(block);
    near.lights = vec![lamp; 4];
    for step in 0..7 {
        let (change, lights) = match step {
            0 => (SceneChange::Full, vec![]),
            1 => {
                near.parts[0].position = Vec3::new(-0.0, 1.0, 3.5);
                near.parts[0].rotation = Mat3::from_rotation_y(0.7);
                near.lights[2].brightness = 0.25;
                (motion(vec![], vec![0]), vec![2])
            }
            2 => {
                near.parts[0].color = [0.1, 0.7, 0.9];
                near.lights.swap_remove(1);
                (motion(vec![0], vec![0]), vec![1])
            }
            3 => {
                near.parts.push(block);
                near.lights.push(lamp);
                (motion(vec![1], vec![]), vec![3])
            }
            4 => {
                near.lights[2].position = Vec3::splat(0.25);
                (motion(vec![], vec![1, 0]), vec![2, 2])
            }
            5 => (SceneChange::None, vec![]),
            _ => (SceneChange::Full, vec![]),
        };
        let packet = Packet {
            camera: Camera::look_at(Vec3::Y, Vec3::ZERO),
            install: None,
            frame: keeper.frame(
                &near,
                ToRender {
                    change,
                    lights,
                    ..Default::default()
                },
            ),
        };
        let original = rmp_serde::to_vec(&packet).unwrap();
        let bytes = sender.encode(packet);
        let old = legacy.decode(&original, &far)?;
        assert_eq!(rmp_serde::to_vec(&old).unwrap(), original);
        assert!(legacy.decode(&bytes, &far).is_err());
        if step == 0 {
            let mut broken = bytes.clone();
            broken[1] = 2;
            assert!(receiver.decode(&broken, &far).is_err());
            broken[1] = 1;
            broken[2] = 1;
            assert!(receiver.decode(&broken, &far).is_err());
            assert!(receiver.decode(&bytes[..bytes.len() - 1], &far).is_err());
        }
        if step == 1 {
            assert!(bytes.len() < original.len());
            assert!(receiver.decode(&bytes, &Scene::default()).is_err());
        }
        let rebuilt = receiver.decode(&bytes, &far)?;
        assert_eq!(rmp_serde::to_vec(&rebuilt).unwrap(), original);
        assert!(receiver.decode(&bytes, &far).is_err());
        assert!(receiver.decode(&original, &far).is_err());
        let _ = rebuilt.frame.changes_in(&mut far);
        assert_eq!(near.parts, far.parts);
        assert_eq!(near.lights, far.lights);
    }
    Ok(())
}
