use super::humanoids::{frames, standing};
use super::joints::weld;
use super::*;

/// A Model in Workspace holding one unanchored block at `at`.
fn owned_block(dom: &mut Dom, at: Vec3) -> (InstanceId, InstanceId) {
    let ws = dom.get_service("Workspace").unwrap();
    let model = child(dom, "Model", ws, &[]);
    let p = block(dom, at, false);
    dom.set_parent(p, Some(model)).unwrap();
    (model, p)
}

#[test]
fn a_server_leaves_client_owned_assemblies_where_the_client_puts_them() {
    let mut dom = Dom::new();
    let (model, p) = owned_block(&mut dom, Vec3::new(0.0, 20.0, 0.0));
    let free = block(&mut dom, Vec3::new(10.0, 20.0, 0.0), false);
    let mut physics = Physics::with_authority(Authority::Except(vec![model]));
    run(&mut physics, &mut dom, 0.5);
    assert_eq!(position(&dom, p).y, 20.0);
    assert!(
        position(&dom, free).y < 10.0,
        "the server simulates the rest"
    );
    assert!(!physics.simulates(p) && physics.simulates(free));

    // The client's position arrives, and the server's touches see it there.
    let pad = part(
        &mut dom,
        Vec3::new(0.0, 5.0, 0.0),
        Vec3::new(6.0, 1.0, 6.0),
        true,
    );
    run(&mut physics, &mut dom, 0.1);
    set(
        &mut dom,
        p,
        "CFrame",
        Value::CFrame(CFrame::from_position(Vec3::new(0.0, 6.0, 0.0))),
    );
    physics.sync(&mut dom);
    physics.step(1.0 / 60.0);
    physics.write_back(&mut dom);
    let touches = physics.take_touches(&dom);
    assert!(
        touches
            .iter()
            .any(|t| t.began && [t.part, t.other].contains(&p) && [t.part, t.other].contains(&pad)),
        "{touches:?}"
    );
    assert_eq!(position(&dom, p).y, 6.0);
}

#[test]
fn a_client_simulates_only_what_it_owns() {
    let mut dom = Dom::new();
    let (model, p) = owned_block(&mut dom, Vec3::new(0.0, 20.0, 0.0));
    let other = block(&mut dom, Vec3::new(10.0, 20.0, 0.0), false);
    let mut physics = Physics::with_authority(Authority::Only(Vec::new()));
    run(&mut physics, &mut dom, 0.25);
    assert_eq!(position(&dom, p).y, 20.0, "nothing is owned yet");

    // The character becomes the client's: it falls, the server's part doesn't.
    physics.set_authority(&dom, Authority::Only(vec![model]));
    run(&mut physics, &mut dom, 0.5);
    assert!(position(&dom, p).y < 10.0);
    assert_eq!(position(&dom, other).y, 20.0);
}

#[test]
fn only_the_simulating_side_counts_a_character_and_its_handles_as_awake() {
    let mut dom = Dom::new();
    let (model, root) = owned_block(&mut dom, Vec3::new(0.0, 500.0, 0.0));
    for i in 0..18 {
        let limb = block(&mut dom, Vec3::new(0.0, 503.0 + 3.0 * i as f32, 0.0), false);
        dom.set_parent(limb, Some(model)).unwrap();
        weld(&mut dom, root, limb);
    }
    let mut client = Physics::with_authority(Authority::Only(vec![model]));
    run(&mut client, &mut dom, 0.1);
    assert_eq!(client.awake_parts(), 19);
    let mut server = Physics::with_authority(Authority::Except(vec![model]));
    run(&mut server, &mut dom, 0.1);
    assert_eq!(server.awake_parts(), 0);
}

#[test]
fn a_client_counts_a_replicated_part_only_while_its_own_part_touches_it() {
    for (above, awake) in [(40.0, 1), (0.5, 2)] {
        let mut dom = Dom::new();
        let (model, _) = owned_block(&mut dom, Vec3::new(0.0, 100.0 + above, 0.0));
        block(&mut dom, Vec3::new(0.0, 100.0, 0.0), false);
        let mut client = Physics::with_authority(Authority::Only(vec![model]));
        run(&mut client, &mut dom, 0.05);
        assert_eq!(client.awake_parts(), awake, "{above} studs above");
    }
}

/// A server frame's updates write back only the assemblies they moved:
/// the others' parts already show where they are.
#[test]
fn an_update_writes_back_only_what_it_moved() {
    use rook_types::counters::{Counter, take_local};
    let mut dom = Dom::new();
    let a = block(&mut dom, Vec3::new(0.0, 20.0, 0.0), false);
    let b = block(&mut dom, Vec3::new(10.0, 20.0, 0.0), false);
    let mut physics = Physics::with_authority(Authority::Only(Vec::new()));
    physics.sync(&mut dom);
    let put = |dom: &mut Dom, id, y: f32| {
        let at = CFrame::from_position(Vec3::new(position(dom, id).x, y, 0.0));
        set(dom, id, "CFrame", Value::CFrame(at));
    };
    put(&mut dom, a, 19.0);
    put(&mut dom, b, 19.0);
    physics.receive_updates(&mut dom, 1.0);
    put(&mut dom, a, 18.0);
    take_local();
    physics.receive_updates(&mut dom, 1.1);
    let touched = take_local()[Counter::PhysicsBodiesTouched];
    assert_eq!(touched, 1, "a alone");
}

#[test]
fn a_placed_assembly_carries_only_until_a_frame_leaves_it_where_it_is() {
    for (quiet_frames, carried) in [(0, true), (1, false)] {
        let mut dom = Dom::new();
        let platform = part(
            &mut dom,
            Vec3::new(0.0, 20.0, 0.0),
            Vec3::new(40.0, 1.0, 12.0),
            false,
        );
        let (model, rider) = owned_block(&mut dom, Vec3::new(0.0, 22.5, 0.0));
        let mut physics = Physics::with_authority(Authority::Only(vec![model]));
        physics.sync(&mut dom);
        set(
            &mut dom,
            platform,
            "AssemblyLinearVelocity",
            v3(10.0, 0.0, 0.0),
        );
        physics.receive_placements(vec![platform]);
        physics.receive_updates(&mut dom, 1.0);
        for frame in 0..quiet_frames {
            physics.receive_updates(&mut dom, 1.1 + 0.1 * f64::from(frame));
        }
        run(&mut physics, &mut dom, 0.5);
        let moved = position(&dom, rider).x;
        assert_eq!(moved > 2.0, carried, "{quiet_frames}: moved {moved}");
    }
}

#[test]
fn a_placement_that_moves_is_held_until_its_time_then_plays_on_without_reversing() {
    let mut dom = Dom::new();
    let platform = part(
        &mut dom,
        Vec3::new(0.0, 20.0, 0.0),
        Vec3::new(40.0, 1.0, 12.0),
        false,
    );
    let mut physics = Physics::with_authority(Authority::Only(Vec::new()));
    physics.sync(&mut dom);
    let mut shown = Vec::new();
    for frame in 1..=120 {
        let at = Vec3::new(10.0 * frame as f32 / 60.0, 20.0, 0.0);
        let cframe = Value::CFrame(CFrame::from_position(at));
        set(&mut dom, platform, "CFrame", cframe);
        let velocity = v3(10.0, 0.0, 0.0);
        set(&mut dom, platform, "AssemblyLinearVelocity", velocity);
        if frame == 60 {
            physics.receive_placements(vec![platform]);
        }
        physics.receive_updates(&mut dom, f64::from(frame) / 60.0);
        run(&mut physics, &mut dom, 1.0 / 60.0);
        shown.push(position(&dom, platform).x);
    }
    let after = &shown[59..];
    assert!((after[0] - 10.0).abs() < 0.01, "{after:?}");
    assert!((after[6] - after[0]).abs() < 0.01, "held: {after:?}");
    assert!(
        after.windows(2).all(|w| w[1] - w[0] > -0.001),
        "reversed: {after:?}"
    );
    let resumed = after[after.len() - 1] - after[after.len() - 31];
    assert!((resumed - 5.0).abs() < 0.2, "resumed: {resumed}");
}

#[test]
fn a_placement_alone_does_not_move_on_by_its_velocity() {
    for (name, placed_again) in [("empty frames", false), ("placed again", true)] {
        let mut dom = Dom::new();
        let platform = part(
            &mut dom,
            Vec3::new(0.0, 20.0, 0.0),
            Vec3::new(40.0, 1.0, 12.0),
            false,
        );
        let mut physics = Physics::with_authority(Authority::Only(Vec::new()));
        physics.sync(&mut dom);
        set(
            &mut dom,
            platform,
            "AssemblyLinearVelocity",
            v3(40.0, 0.0, 0.0),
        );
        let mut at = 0.0;
        for frame in 1..=30 {
            if frame == 1 || (placed_again && frame == 3) {
                at += 5.0;
                let cframe = CFrame::from_position(Vec3::new(at, 20.0, 0.0));
                set(&mut dom, platform, "CFrame", Value::CFrame(cframe));
                physics.receive_placements(vec![platform]);
                physics.receive_updates(&mut dom, f64::from(frame) / 60.0);
            } else {
                physics.receive_updates(&mut dom, f64::from(frame) / 60.0);
            }
            run(&mut physics, &mut dom, 1.0 / 60.0);
            let x = position(&dom, platform).x;
            assert!((x - at).abs() < 0.01, "{name}, frame {frame}: {x} for {at}");
        }
    }
}

#[test]
fn a_placement_under_the_character_moves_on_until_the_next_update() {
    for (name, ledge, speed, led) in [
        ("on it", 0.0, 10.0, true),
        ("beside it", 12.0, 10.0, false),
        ("written still", 0.0, 0.0, false),
    ] {
        let mut dom = Dom::new();
        let mut physics = Physics::new();
        let drive = standing(&mut dom, &mut physics);
        let model = dom.get(drive.root).unwrap().parent().unwrap();
        physics.set_authority(&dom, Authority::Only(vec![model]));
        let size = Vec3::new(48.0, 1.0, 12.0);
        let platform = part(&mut dom, Vec3::new(0.0, 20.0, 0.0), size, false);
        part(
            &mut dom,
            Vec3::new(0.0, 20.0, 12.0),
            Vec3::new(8.0, 1.0, 8.0),
            true,
        );
        let on = CFrame::from_position(Vec3::new(0.0, 23.5, ledge));
        set(&mut dom, drive.root, "CFrame", Value::CFrame(on));
        frames(&mut dom, &mut physics, &drive, 60);
        let from = position(&dom, drive.root).x - position(&dom, platform).x;
        let mut at = 0.0;
        for frame in 1..=30 {
            at += speed / 60.0;
            let cframe = CFrame::from_position(Vec3::new(at, 20.0, 0.0));
            set(&mut dom, platform, "CFrame", Value::CFrame(cframe));
            set(
                &mut dom,
                platform,
                "AssemblyLinearVelocity",
                v3(speed, 0.0, 0.0),
            );
            physics.receive_placements(vec![platform]);
            physics.receive_updates(&mut dom, f64::from(frame) / 60.0);
            frames(&mut dom, &mut physics, &drive, 1);
            let ahead = position(&dom, platform).x - at;
            let expected = if led { speed / 60.0 } else { 0.0 };
            assert!((ahead - expected).abs() < 0.01, "{name}, {frame}: {ahead}");
        }
        if led {
            let slip = position(&dom, drive.root).x - position(&dom, platform).x - from;
            assert!(slip.abs() < 0.5, "{name}: rider slipped {slip}");
        }
    }
}

#[test]
fn a_platform_led_under_the_character_neither_runs_on_nor_reverses() {
    for (name, updates, moves) in [
        ("updates stop", false, true),
        ("updates go on", true, true),
        ("updates say it stayed", true, false),
    ] {
        let mut dom = Dom::new();
        let mut physics = Physics::new();
        let drive = standing(&mut dom, &mut physics);
        let model = dom.get(drive.root).unwrap().parent().unwrap();
        physics.set_authority(&dom, Authority::Only(vec![model]));
        let size = Vec3::new(48.0, 1.0, 12.0);
        let platform = part(&mut dom, Vec3::new(0.0, 20.0, 0.0), size, false);
        let on = CFrame::from_position(Vec3::new(0.0, 23.5, 0.0));
        set(&mut dom, drive.root, "CFrame", Value::CFrame(on));
        frames(&mut dom, &mut physics, &drive, 60);
        let mut shown = Vec::new();
        for frame in 1..=60 {
            if frame == 1 || (updates && moves) {
                let at = Vec3::new(10.0 * frame as f32 / 60.0, 20.0, 0.0);
                let cframe = Value::CFrame(CFrame::from_position(at));
                set(&mut dom, platform, "CFrame", cframe);
                let velocity = v3(10.0, 0.0, 0.0);
                set(&mut dom, platform, "AssemblyLinearVelocity", velocity);
                if frame == 1 {
                    physics.receive_placements(vec![platform]);
                }
            }
            if frame == 1 || updates {
                physics.receive_updates(&mut dom, f64::from(frame) / 60.0);
            }
            frames(&mut dom, &mut physics, &drive, 1);
            shown.push(position(&dom, platform).x);
        }
        let end = shown[shown.len() - 1];
        if !moves {
            assert!((end - 10.0 / 60.0).abs() < 0.001, "{name}: {shown:?}");
            continue;
        }
        assert!(
            shown.windows(2).all(|w| w[1] - w[0] > -0.001),
            "{name}, reversed: {shown:?}"
        );
        if updates {
            assert!(end - shown[29] > 4.5, "{name}: {shown:?}");
        } else {
            assert!(end < 10.0 / 60.0 + 1.7, "{name}: {shown:?}");
        }
    }
}

#[test]
fn a_placement_nothing_stands_on_is_held_longer_than_the_playback_delay() {
    let mut dom = Dom::new();
    let size = Vec3::new(40.0, 1.0, 12.0);
    let platform = part(&mut dom, Vec3::new(0.0, 20.0, 0.0), size, false);
    let mut physics = Physics::with_authority(Authority::Only(Vec::new()));
    physics.sync(&mut dom);
    let mut shown = Vec::new();
    for frame in 1..=120 {
        let at = Vec3::new(10.0 * frame as f32 / 60.0, 20.0, 0.0);
        set(
            &mut dom,
            platform,
            "CFrame",
            Value::CFrame(CFrame::from_position(at)),
        );
        set(
            &mut dom,
            platform,
            "AssemblyLinearVelocity",
            v3(10.0, 0.0, 0.0),
        );
        if frame == 60 {
            physics.receive_placements(vec![platform]);
        }
        physics.receive_updates(&mut dom, f64::from(frame) / 60.0);
        run(&mut physics, &mut dom, 1.0 / 60.0);
        shown.push(position(&dom, platform).x);
    }
    let held = shown[59..]
        .windows(2)
        .take_while(|w| (w[1] - w[0]).abs() < 0.001)
        .count();
    assert_eq!(held, 11, "held {held}");
}

/// A played assembly nothing simulated is near sleeps in Rapier and is
/// put in place once a frame, one beside the client's own moves at every
/// step, and the far one ends each frame where the near one does: the
/// same pose, velocity and drawn pose, 64 studs away (far enough, near
/// enough for the numbers to round alike).
#[test]
fn far_played_assemblies_end_each_frame_where_near_ones_do() {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    set(&mut dom, ws, "Gravity", Value::Float32(0.0));
    let (model, mine) = owned_block(&mut dom, Vec3::new(0.0, 20.0, 0.0));
    set(&mut dom, mine, "AssemblyLinearVelocity", v3(1.0, 0.0, 0.0));
    let away = Vec3::new(0.0, 0.0, 64.0);
    let near = block(&mut dom, Vec3::new(0.0, 20.0, 4.0), false);
    let far = block(&mut dom, Vec3::new(0.0, 20.0, 4.0) + away, false);
    let mut physics = Physics::with_authority(Authority::Only(vec![model]));
    physics.sync(&mut dom);
    let (mut client, mut server) = (0.0, 0.0);
    let mut i = 0;
    while client < 2.0 {
        let dt = if i % 2 == 0 { 1.0 / 144.0 } else { 1.0 / 45.0 };
        i += 1;
        client += dt;
        while server < client {
            server += 1.0 / 30.0;
            // Along a curve, turning as it goes.
            let s = server as f32;
            let at = CFrame::from_position(Vec3::new(3.0 * s, 20.0 + s.sin(), 4.0))
                * CFrame::angles(0.0, s, 0.0);
            let v = v3(3.0, s.cos(), 0.0);
            for (id, shift) in [(near, Vec3::ZERO), (far, away)] {
                let cf = CFrame::from_position(shift) * at;
                set(&mut dom, id, "CFrame", Value::CFrame(cf));
                set(&mut dom, id, "AssemblyLinearVelocity", v.clone());
            }
            physics.receive_updates(&mut dom, server);
        }
        physics.sync(&mut dom);
        rook_types::counters::take_local();
        physics.step(dt);
        let moves =
            rook_types::counters::take_local()[rook_types::counters::Counter::PhysicsPlayedMoves];
        if i % 2 == 0 && i > 2 {
            // 5 or 6 steps: each for the near one, one move for the far one.
            assert!((6..=7).contains(&moves), "frame {i}: {moves}");
            let active: Vec<_> = physics.world.islands.active_bodies().collect();
            let body = |id| physics.body_of(id).unwrap();
            assert!(!active.contains(&body(far)), "frame {i}: far one stepped");
            assert!(active.contains(&body(near)), "frame {i}: near one asleep");
        }
        physics.write_back(&mut dom);
        let drawn: Vec<(InstanceId, CFrame)> = physics.drawn_poses().collect();
        let drawn_at = |id| {
            drawn
                .iter()
                .find(|(p, _)| *p == id)
                .map(|(_, cf)| cf.position)
        };
        let close = |a: Vec3, b: Vec3| (a - b).length() < 1e-3;
        assert!(
            close(position(&dom, far) - away, position(&dom, near)),
            "frame {i}"
        );
        let velocity = |id| dom.vector3_property(id, "AssemblyLinearVelocity").unwrap();
        let (vf, vn) = (velocity(far), velocity(near));
        assert!((vf - vn).length() < 5e-3, "frame {i}: {vf} {vn}");
        match (drawn_at(far), drawn_at(near)) {
            (Some(f), Some(n)) => assert!(close(f - away, n), "frame {i}: {f} {n}"),
            (f, n) => assert_eq!(f.is_some(), n.is_some(), "frame {i}"),
        }
    }
    assert!(position(&dom, near).x > 3.0, "played");
    assert!(position(&dom, mine).x > 1.5, "simulated");
}

/// A client simulating nothing plays the server's assemblies back
/// without stepping: each moving one is put where its updates have it,
/// once a frame, one holding still costs nothing, and queries find them
/// where they're shown.
#[test]
fn a_client_simulating_nothing_plays_back_without_stepping() {
    use rook_types::counters::{Counter, take_local};
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    set(&mut dom, ws, "Gravity", Value::Float32(0.0));
    let moving = block(&mut dom, Vec3::new(0.0, 20.0, 0.0), false);
    let still = block(&mut dom, Vec3::new(40.0, 20.0, 0.0), false);
    let mut physics = Physics::with_authority(Authority::Only(Vec::new()));
    physics.sync(&mut dom);
    let (mut client, mut server) = (0.0, 0.0);
    for i in 0..60 {
        client += 1.0 / 60.0;
        while server < client {
            server += 1.0 / 30.0;
            let at = Vec3::new(3.0 * server as f32, 20.0, 0.0);
            set(
                &mut dom,
                moving,
                "CFrame",
                Value::CFrame(CFrame::from_position(at)),
            );
            // It comes to rest at the start, and is played standing.
            if server < 0.15 {
                let here = Vec3::new(40.0 - (0.1 - server as f32).max(0.0), 20.0, 0.0);
                set(
                    &mut dom,
                    still,
                    "CFrame",
                    Value::CFrame(CFrame::from_position(here)),
                );
            }
            physics.receive_updates(&mut dom, server);
        }
        physics.sync(&mut dom);
        take_local();
        physics.step(1.0 / 60.0);
        let moves = take_local()[Counter::PhysicsPlayedMoves];
        assert!(physics.playback.only, "frame {i}: stepped");
        if i > 20 {
            assert_eq!(moves, 1, "frame {i}: the moving one alone");
        }
        physics.write_back(&mut dom);
    }
    let x = position(&dom, moving).x;
    assert!(x > 2.0, "played: {x}");
    assert_eq!(position(&dom, still), Vec3::new(40.0, 20.0, 0.0));
    let hit = |physics: &mut Physics, dom: &mut Dom, x: f32| {
        let from = Vec3::new(x, 30.0, 0.0);
        let filter = Filter::legacy_ray(Vec::new(), false);
        physics
            .raycast(dom, from, Vec3::NEG_Y * 20.0, &filter)
            .map(|h| h.part)
    };
    assert_eq!(hit(&mut physics, &mut dom, x), Some(moving));
    assert_eq!(hit(&mut physics, &mut dom, 40.0), Some(still));
}

/// A script's owner holds the whole assembly as it was set: welding on
/// another part, breaking a weld or anchoring a part puts it back to
/// automatic at once; leaving Workspace and coming back keeps it
/// (measured in Studio 0.747).
#[test]
fn a_set_owner_lasts_until_the_assembly_changes() {
    let mut dom = Dom::new();
    let player = dom.create_by_name("Player").unwrap();
    let a = block(&mut dom, Vec3::new(0.0, 20.0, 0.0), false);
    let b = block(&mut dom, Vec3::new(0.0, 21.0, 0.0), false);
    let c = block(&mut dom, Vec3::new(0.0, 22.0, 0.0), false);
    let ws = dom.get_service("Workspace").unwrap();
    let weld = |dom: &mut Dom, x, y| {
        let refs = |p: InstanceId| Value::Ref(Some(p.to_ref()));
        child(
            dom,
            "WeldConstraint",
            x,
            &[("Part0", refs(x)), ("Part1", refs(y))],
        )
    };
    let ab = weld(&mut dom, a, b);
    let mut physics = Physics::new();
    physics.set_network_owner(&dom, b, Some(Some(player)));
    assert_eq!(
        physics.network_setting(&dom, a),
        Some(Some(player)),
        "the whole assembly"
    );

    weld(&mut dom, b, c);
    assert_eq!(physics.network_setting(&dom, a), None, "joined");

    physics.set_network_owner(&dom, a, Some(None));
    assert_eq!(
        physics.network_setting(&dom, c),
        Some(None),
        "set to the server"
    );
    dom.destroy(ab).unwrap();
    assert_eq!(physics.network_setting(&dom, c), None, "split");

    physics.set_network_owner(&dom, a, Some(Some(player)));
    set(&mut dom, a, "Anchored", Value::Bool(true));
    set(&mut dom, a, "Anchored", Value::Bool(false));
    assert_eq!(physics.network_setting(&dom, a), None, "anchored");

    physics.set_network_owner(&dom, a, Some(Some(player)));
    let storage = dom.get_service("ReplicatedStorage").unwrap();
    dom.set_parent(a, Some(storage)).unwrap();
    dom.set_parent(a, Some(ws)).unwrap();
    assert_eq!(physics.network_setting(&dom, a), Some(Some(player)), "kept");

    physics.forget_network_owner(player);
    assert_eq!(physics.network_setting(&dom, a), None, "its player left");
}

fn slot(id: InstanceId) -> String {
    let name = format!("{id:?}");
    name.split('v').next().unwrap().to_owned()
}

fn hinge(dom: &mut Dom, a: InstanceId, b: InstanceId) {
    let [x, y] = [a, b].map(|p| child(dom, "Attachment", p, &[]));
    let refs = |id: InstanceId| Value::Ref(Some(id.to_ref()));
    child(
        dom,
        "HingeConstraint",
        a,
        &[("Attachment0", refs(x)), ("Attachment1", refs(y))],
    );
}

fn collect(physics: &mut Physics, dom: &mut Dom) -> Vec<InstanceId> {
    physics.note_ownership(dom);
    dom.announce_collectable(|_| false);
    physics.note_ownership(dom);
    dom.free_collected(|_| false)
}

#[test]
fn a_destroyed_part_leaves_its_setting_to_the_rest_of_the_mechanism() {
    let mut dom = Dom::new();
    let player = dom.create_by_name("Player").unwrap();
    let a = block(&mut dom, Vec3::new(0.0, 20.0, 0.0), false);
    let b = block(&mut dom, Vec3::new(4.0, 20.0, 0.0), false);
    hinge(&mut dom, a, b);
    let mut physics = Physics::new();
    physics.set_network_owner(&dom, a, Some(Some(player)));
    assert_eq!(physics.network_settings(&dom).len(), 2);

    dom.destroy(a).unwrap();
    assert_eq!(physics.network_settings(&dom), [(b, Some(player))]);
    assert!(collect(&mut physics, &mut dom).contains(&a));
    assert_eq!(physics.network_settings(&dom), [(b, Some(player))]);

    set(&mut dom, b, "Anchored", Value::Bool(true));
    set(&mut dom, b, "Anchored", Value::Bool(false));
    assert_eq!(physics.network_settings(&dom), [], "alone and anchored");
}

#[test]
fn a_part_in_a_reused_slot_starts_with_automatic_ownership() {
    let mut dom = Dom::new();
    let player = dom.create_by_name("Player").unwrap();
    let old = block(&mut dom, Vec3::new(0.0, 20.0, 0.0), false);
    let mut physics = Physics::new();
    physics.set_network_owner(&dom, old, Some(Some(player)));
    dom.destroy(old).unwrap();
    assert_eq!(collect(&mut physics, &mut dom), [old]);

    let new = block(&mut dom, Vec3::new(0.0, 20.0, 0.0), false);
    assert_eq!(slot(new), slot(old));
    assert_ne!(new, old);
    assert_eq!(physics.network_settings(&dom), []);
    physics.set_network_owner(&dom, new, Some(None));
    assert_eq!(physics.network_settings(&dom), [(new, None)]);
}

#[test]
fn a_player_leaving_around_a_destroy_leaves_no_setting() {
    for leaves_first in [true, false] {
        let mut dom = Dom::new();
        let [player, other] = [(); 2].map(|()| dom.create_by_name("Player").unwrap());
        let a = block(&mut dom, Vec3::new(0.0, 20.0, 0.0), false);
        let b = block(&mut dom, Vec3::new(4.0, 20.0, 0.0), false);
        let kept = block(&mut dom, Vec3::new(20.0, 20.0, 0.0), false);
        hinge(&mut dom, a, b);
        let mut physics = Physics::new();
        physics.set_network_owner(&dom, a, Some(Some(player)));
        physics.set_network_owner(&dom, kept, Some(Some(other)));
        if leaves_first {
            physics.forget_network_owner(player);
            dom.destroy(a).unwrap();
        } else {
            dom.destroy(a).unwrap();
            physics.forget_network_owner(player);
        }
        assert!(collect(&mut physics, &mut dom).contains(&a));
        assert_eq!(physics.network_settings(&dom), [(kept, Some(other))]);
    }
}

#[test]
fn a_client_authority_simulates_only_local_and_explicitly_owned_parts() {
    let mut dom = Dom::new();
    floor(&mut dom);
    let local = block(&mut dom, Vec3::new(0.0, 4.0, 0.0), false);
    let replicated = block(&mut dom, Vec3::new(6.0, 4.0, 0.0), false);
    let owned = block(&mut dom, Vec3::new(-6.0, 4.0, 0.0), false);
    dom.instance_mut(replicated).unwrap().mark_replicated();
    dom.instance_mut(owned).unwrap().mark_replicated();
    let mut physics = Physics::with_authority(Authority::Client(vec![owned]));
    run(&mut physics, &mut dom, 1.0);
    assert!(position(&dom, local).y < 2.5);
    assert_eq!(position(&dom, replicated).y, 4.0);
    assert!(position(&dom, owned).y < 2.5);
    assert!(physics.simulates(local));
    assert!(!physics.simulates(replicated));
    assert!(physics.simulates(owned));
}

#[test]
fn a_played_assembly_rebuilt_every_frame_plays_on() {
    let mut dom = Dom::new();
    let a = block(&mut dom, Vec3::new(0.0, 20.0, 0.0), false);
    let b = block(&mut dom, Vec3::new(0.0, 22.0, 0.0), false);
    let c = block(&mut dom, Vec3::new(0.0, 24.0, 0.0), false);
    set(&mut dom, a, "Size", v3(8.0, 2.0, 8.0));
    let weld = |dom: &mut Dom, held: InstanceId, up: f32| {
        child(
            dom,
            "Weld",
            a,
            &[
                ("Part0", Value::Ref(Some(a.to_ref()))),
                ("Part1", Value::Ref(Some(held.to_ref()))),
                ("C0", Value::CFrame(CFrame::from_position(Vec3::Y * up))),
            ],
        )
    };
    weld(&mut dom, b, 2.0);
    let mut physics = Physics::with_authority(Authority::Only(Vec::new()));
    physics.sync(&mut dom);
    let mut joint = None;
    let mut last = position(&dom, b).x;
    for i in 1..=120 {
        let time = f64::from(i) / 60.0;
        let at = CFrame::from_position(Vec3::new(24.0 * time as f32, 20.0, 0.0));
        set(&mut dom, a, "CFrame", Value::CFrame(at));
        set(&mut dom, a, "AssemblyLinearVelocity", v3(24.0, 0.0, 0.0));
        match joint.take() {
            Some(id) => dom.destroy(id).unwrap(),
            None => joint = Some(weld(&mut dom, c, 4.0)),
        }
        physics.receive_updates(&mut dom, time);
        physics.sync(&mut dom);
        physics.step(1.0 / 60.0);
        physics.write_back(&mut dom);
        let x = position(&dom, b).x;
        if i > 30 {
            assert!((x - last - 0.4).abs() < 0.02, "frame {i}: {last} to {x}");
        }
        last = x;
    }
}

fn unmarked(dom: &Dom, from: u64, name: &str) -> usize {
    let changes = dom.journal().since(from).iter().enumerate();
    changes
        .filter(|(i, change)| {
            matches!(change, rook_dom::Change::Property { id, property }
                if Some(*property) == dom.property_id(*id, name))
                && !dom.journal().is_motion(from + *i as u64)
        })
        .count()
}

fn placements(dom: &Dom, from: u64) -> usize {
    unmarked(dom, from, "CFrame")
}

#[test]
fn only_a_scripts_move_counts_as_a_placement_on_the_server() {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    let model = child(&mut dom, "Model", ws, &[]);
    let root = block(&mut dom, Vec3::new(0.0, 20.0, 0.0), false);
    let limb = block(&mut dom, Vec3::new(3.0, 20.0, 0.0), false);
    let free = block(&mut dom, Vec3::new(20.0, 20.0, 0.0), false);
    dom.set_parent(root, Some(model)).unwrap();
    dom.set_parent(limb, Some(model)).unwrap();
    weld(&mut dom, root, limb);
    let mut server = Physics::with_authority(Authority::Except(vec![model]));
    server.sync(&mut dom);
    let from = dom.journal().end();
    run(&mut server, &mut dom, 0.25);
    assert!(position(&dom, free).y < 20.0, "falling");
    assert_eq!(placements(&dom, from), 0, "physics");

    let asm = crate::assembly::Assembly::of(&dom, limb).unwrap();
    for i in 1..30 {
        let from = dom.journal().end();
        let turn = CFrame::angles(0.3 * i as f32, 0.7 * i as f32, 1.1);
        let at = CFrame::from_position(Vec3::new(0.37 * i as f32, 21.0, 0.0)) * turn;
        let velocities = [Vec3::X * i as f32, Vec3::Y * i as f32];
        crate::assembly::take_pose(&mut dom, &asm, limb, at, velocities).unwrap();
        run(&mut server, &mut dom, 1.0 / 60.0);
        for name in [
            "CFrame",
            "AssemblyLinearVelocity",
            "AssemblyAngularVelocity",
        ] {
            assert_eq!(unmarked(&dom, from, name), 0, "owner pose {i}: {name}");
        }
    }

    let from = dom.journal().end();
    set(&mut dom, limb, "AssemblyLinearVelocity", v3(1.0, 2.0, 3.0));
    assert_eq!(
        unmarked(&dom, from, "AssemblyLinearVelocity"),
        1,
        "a script's velocity"
    );

    let from = dom.journal().end();
    let at = CFrame::from_position(Vec3::new(50.0, 20.0, 0.0));
    set(&mut dom, free, "CFrame", Value::CFrame(at));
    server.sync(&mut dom);
    assert_eq!(placements(&dom, from), 1, "a script");
}

#[test]
fn a_read_that_places_a_part_sends_it_as_a_sync_would() {
    let mut dom = Dom::new();
    let root = block(&mut dom, Vec3::new(0.0, 20.0, 0.0), false);
    let limb = block(&mut dom, Vec3::new(3.0, 20.0, 0.0), false);
    let loose = block(&mut dom, Vec3::new(20.0, 20.0, 0.0), false);
    set(&mut dom, root, "Size", v3(8.0, 8.0, 8.0));
    let joint = super::joints::weld(&mut dom, root, limb);
    let mut server = Physics::new();
    server.sync(&mut dom);
    let c0 = |x| Value::CFrame(CFrame::from_position(Vec3::new(x, 0.0, 0.0)));

    let from = dom.journal().end();
    set(&mut dom, joint, "C0", c0(5.0));
    server.settle_joints(&mut dom, limb);
    assert!((position(&dom, limb).x - 5.0).abs() < 0.01);
    assert_eq!(placements(&dom, from), 0, "a joint that turned");

    let from = dom.journal().end();
    let joint = super::joints::weld(&mut dom, root, loose);
    set(&mut dom, joint, "C0", c0(-5.0));
    server.settle_joints(&mut dom, loose);
    assert!((position(&dom, loose).x + 5.0).abs() < 0.01);
    assert_eq!(placements(&dom, from), 1, "a part just joined");
}

#[test]
fn a_placed_server_assembly_drops_what_it_had_still_to_play() {
    for (name, speed, jump, placed, joint, released) in [
        ("teleport through mine", 0.0, -96.0, true, false, false),
        ("teleport while moving", 40.0, -96.0, true, false, false),
        ("the same pose unplaced", 0.0, -96.0, false, false, false),
        ("placed where it is shown", 40.0, 0.0, true, false, false),
        ("as a joint changes", 0.0, -96.0, true, true, false),
        ("just handed to the server", 0.0, -96.0, true, false, true),
    ] {
        let mut dom = Dom::new();
        let ws = dom.get_service("Workspace").unwrap();
        set(&mut dom, ws, "Gravity", Value::Float32(0.0));
        let (model, mine) = owned_block(&mut dom, Vec3::new(16.0, 20.0, 0.0));
        let (theirs, other) = owned_block(&mut dom, Vec3::new(32.0, 20.0, 0.0));
        let rider = block(&mut dom, Vec3::new(32.0, 24.0, 40.0), false);
        let start = if released {
            vec![model, theirs]
        } else {
            vec![model]
        };
        let mut physics = Physics::with_authority(Authority::Only(start));
        physics.sync(&mut dom);
        if released {
            run(&mut physics, &mut dom, 0.1);
            physics.set_authority(&dom, Authority::Only(vec![model]));
            physics.sync(&mut dom);
        }
        let mut target = 32.0;
        let mut between = 0;
        for i in 1..=120 {
            let server = f64::from(i) / 60.0;
            if i % 2 == 0 && i <= 60 {
                target = 32.0 + speed * server as f32;
                if i == 60 {
                    target = if jump == 0.0 {
                        position(&dom, other).x
                    } else {
                        target + jump
                    };
                    if placed {
                        physics.receive_placements(vec![other]);
                    }
                    if joint {
                        weld(&mut dom, other, rider);
                    }
                }
                let at = CFrame::from_position(Vec3::new(target, 20.0, 0.0));
                set(&mut dom, other, "CFrame", Value::CFrame(at));
                set(
                    &mut dom,
                    other,
                    "AssemblyLinearVelocity",
                    v3(speed, 0.0, 0.0),
                );
                physics.receive_updates(&mut dom, server);
            }
            physics.sync(&mut dom);
            physics.step(1.0 / 60.0);
            physics.write_back(&mut dom);
            let x = position(&dom, other).x;
            if i >= 60 {
                if placed {
                    assert!(
                        (x - target).abs() < 0.01,
                        "{name}, frame {i}: {x} for {target}"
                    );
                } else if (-60.0..28.0).contains(&x) {
                    between += 1;
                }
            }
        }
        if placed {
            assert!(
                (position(&dom, mine).x - 16.0).abs() < 0.01,
                "{name}: shoved to {}",
                position(&dom, mine)
            );
        } else {
            assert!(between > 2, "{name}: {between}");
        }
    }
}

#[test]
fn a_placement_of_the_clients_own_part_is_left_to_the_script_move() {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    set(&mut dom, ws, "Gravity", Value::Float32(0.0));
    let (model, p) = owned_block(&mut dom, Vec3::new(0.0, 20.0, 0.0));
    set(&mut dom, p, "AssemblyLinearVelocity", v3(6.0, 0.0, 0.0));
    let mut physics = Physics::with_authority(Authority::Only(vec![model]));
    run(&mut physics, &mut dom, 0.5);
    let at = CFrame::from_position(Vec3::new(40.0, 20.0, 0.0));
    set(&mut dom, p, "CFrame", Value::CFrame(at));
    physics.receive_placements(vec![p]);
    physics.receive_updates(&mut dom, 1.0);
    run(&mut physics, &mut dom, 0.5);
    assert!(
        (position(&dom, p).x - 43.0).abs() < 0.1,
        "{}",
        position(&dom, p)
    );
}

#[test]
fn a_played_assembly_reads_the_velocity_the_server_sent_and_moves_at_its_own() {
    for (moving, sent) in [(0.0, 0.0), (40.0, 0.0), (24.0, 24.0), (300.0, 300.0)] {
        let mut dom = Dom::new();
        let ws = dom.get_service("Workspace").unwrap();
        set(&mut dom, ws, "Gravity", Value::Float32(0.0));
        let (model, _) = owned_block(&mut dom, Vec3::new(0.0, 20.0, 0.0));
        let other = block(&mut dom, Vec3::new(0.0, 20.0, 8.0), false);
        let mut physics = Physics::with_authority(Authority::Only(vec![model]));
        physics.sync(&mut dom);
        let (mut last, mut travelled) = (0.0, 0.0);
        for i in 1..=90 {
            let server = f64::from(i) / 60.0;
            if moving != 0.0 {
                let at = Vec3::new(moving * server as f32, 20.0, 8.0);
                set(
                    &mut dom,
                    other,
                    "CFrame",
                    Value::CFrame(CFrame::from_position(at)),
                );
                set(
                    &mut dom,
                    other,
                    "AssemblyLinearVelocity",
                    v3(sent, 0.0, 0.0),
                );
                physics.receive_updates(&mut dom, server);
            }
            physics.sync(&mut dom);
            physics.step(1.0 / 60.0);
            physics.write_back(&mut dom);
            let x = position(&dom, other).x;
            let stepped = (x - last) * 60.0;
            last = x;
            if i <= 40 {
                continue;
            }
            travelled += stepped / 60.0;
            let read = dom
                .vector3_property(other, "AssemblyLinearVelocity")
                .unwrap();
            assert!(
                (read.x - sent).abs() < 0.01,
                "{moving} sent {sent}: read {read}"
            );
            let body = physics.body_of(other).unwrap();
            let felt = physics.velocity_of(body).0.x;
            let ripple = if sent == moving { 0.02 } else { 0.5 };
            assert!(
                (felt - moving).abs() < ripple * moving + 0.01,
                "{moving} sent {sent}: moves at {felt}, stepped {stepped}"
            );
        }
        let expected = moving * 50.0 / 60.0;
        assert!(
            (travelled - expected).abs() < 0.05 * expected + 0.01,
            "{moving} sent {sent}: travelled {travelled}"
        );
    }
}

#[test]
fn an_assembly_handed_to_the_server_moves_on_from_where_it_is() {
    let mut dom = Dom::new();
    let ws = dom.get_service("Workspace").unwrap();
    set(&mut dom, ws, "Gravity", Value::Float32(0.0));
    let (model, p) = owned_block(&mut dom, Vec3::new(0.0, 20.0, 0.0));
    let other = block(&mut dom, Vec3::new(0.0, 20.0, 200.0), false);
    set(&mut dom, p, "AssemblyLinearVelocity", v3(24.0, 0.0, 0.0));
    let mut physics = Physics::with_authority(Authority::Only(vec![model]));
    physics.sync(&mut dom);
    let mut last = 0.0;
    for i in 1..=120 {
        let time = f64::from(i) / 60.0;
        let there = Vec3::new(time as f32, 20.0, 200.0);
        let at = |v| Value::CFrame(CFrame::from_position(v));
        set(&mut dom, other, "CFrame", at(there));
        if i == 60 {
            physics.set_authority(&dom, Authority::Only(Vec::new()));
        }
        if i >= 60 {
            let here = Vec3::new(24.0 * time as f32, 20.0, 0.0);
            set(&mut dom, p, "CFrame", at(here));
            set(&mut dom, p, "AssemblyLinearVelocity", v3(24.0, 0.0, 0.0));
        }
        physics.receive_updates(&mut dom, time);
        physics.sync(&mut dom);
        physics.step(1.0 / 60.0);
        physics.write_back(&mut dom);
        let x = position(&dom, p).x;
        assert!((0.3..0.5).contains(&(x - last)), "frame {i}: {last} to {x}");
        last = x;
    }
}

fn claimant(player: InstanceId, x: f32) -> crate::ownership::Claimant {
    crate::ownership::Claimant {
        player,
        character: None,
        at: Some(Vec3::new(x, 3.0, 0.0)),
        holds: None,
    }
}

#[test]
fn a_loose_part_goes_to_the_player_who_reaches_it() {
    for (seconds, at, side, owned) in [
        (0.0, Vec3::new(20.0, 1.0, 0.0), 2.0, true),
        (0.0, Vec3::new(30.0, 1.0, 0.0), 2.0, false),
        (10.0, Vec3::new(30.0, 1.0, 0.0), 2.0, true),
        (0.0, Vec3::new(20.0, 90.0, 0.0), 2.0, false),
        (0.0, Vec3::new(20.0, 20.0, 20.0), 2.0, true),
        (0.0, Vec3::new(20.0, 8.0, 0.0), 16.0, false),
        (600.0, Vec3::new(990.0, 1.0, 0.0), 2.0, true),
        (600.0, Vec3::new(1010.0, 1.0, 0.0), 2.0, false),
    ] {
        let mut dom = Dom::new();
        let player = dom.create_by_name("Player").unwrap();
        let a = block(&mut dom, at, false);
        set(&mut dom, a, "Size", v3(side, side, side));
        let mut physics = Physics::new();
        physics.sync(&mut dom);
        for now in [0.0, seconds + 0.5] {
            physics.assign_nearby_owners(&dom, now, &[claimant(player, 0.0)]);
        }
        assert_eq!(
            physics.nearby_owner(&dom, a),
            owned.then_some(player),
            "{at} side {side} after {seconds} s"
        );
    }
}

#[test]
fn a_newly_loose_part_waits_before_a_player_takes_it() {
    for (released, at_once) in [(false, false), (true, true)] {
        let mut dom = Dom::new();
        let player = dom.create_by_name("Player").unwrap();
        block(&mut dom, Vec3::new(5.0, 1.0, 0.0), false);
        let mut physics = Physics::new();
        physics.sync(&mut dom);
        physics.assign_nearby_owners(&dom, 0.0, &[claimant(player, 0.0)]);
        let new = block(&mut dom, Vec3::new(-5.0, 1.0, 0.0), false);
        physics.sync(&mut dom);
        if released {
            physics.set_network_owner(&dom, new, Some(None));
            physics.set_network_owner(&dom, new, None);
        }
        for (now, owned) in [(1.0, at_once), (1.1, at_once), (1.13, true)] {
            physics.assign_nearby_owners(&dom, now, &[claimant(player, 0.0)]);
            assert_eq!(
                physics.nearby_owner(&dom, new),
                owned.then_some(player),
                "released {released} at {now} s"
            );
        }
    }
}

#[test]
fn the_nearer_player_takes_a_part_and_a_server_write_takes_it_back_for_a_while() {
    let mut dom = Dom::new();
    let [near, far] = [(); 2].map(|()| dom.create_by_name("Player").unwrap());
    let a = block(&mut dom, Vec3::new(5.0, 1.0, 0.0), false);
    let mut physics = Physics::new();
    physics.sync(&mut dom);
    let both = || [claimant(far, -12.0), claimant(near, 12.0)];
    physics.assign_nearby_owners(&dom, 0.0, &both());
    assert_eq!(physics.nearby_owner(&dom, a), Some(near));

    set(&mut dom, a, "AssemblyLinearVelocity", v3(0.0, 5.0, 0.0));
    physics.note_ownership(&dom);
    assert_eq!(physics.nearby_owner(&dom, a), None);
    physics.assign_nearby_owners(&dom, 1.0, &both());
    set(&mut dom, a, "AssemblyLinearVelocity", v3(0.0, 6.0, 0.0));
    physics.note_ownership(&dom);
    for (now, owner) in [(2.9, None), (3.1, Some(near))] {
        physics.assign_nearby_owners(&dom, now, &both());
        assert_eq!(physics.nearby_owner(&dom, a), owner, "at {now} s");
    }
}
