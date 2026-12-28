use super::waiting::Kind;
use super::*;

const FARTHEST: f32 = 1e9;
const ACTION_BYTES: usize = 64;
const CLICKS: [&str; 4] = [
    "MouseClick",
    "RightMouseClick",
    "MouseHoverEnter",
    "MouseHoverLeave",
];

pub(super) const NOT_REPLICATED: &str = "RemoteFunction is not replicated";
pub(super) const TOO_LARGE: &str = "Remote payload is too large";

pub(super) struct Admitted {
    pub(super) kind: Option<Kind>,
    pub(super) bytes: usize,
}

pub(super) fn admit(
    dom: &rook_dom::Dom,
    limits: &NetworkLimits,
    player: InstanceId,
    sees: &dyn Fn(InstanceId) -> bool,
    message: &mut ToServer,
) -> Result<Admitted, &'static str> {
    let is = |id: InstanceId, class: &str| sees(id) && dom.is_a(id, class);
    let mut bytes = ACTION_BYTES;
    let mut kind = None;
    let good = match message {
        ToServer::Heard { time } => time.is_finite(),
        ToServer::Kick { .. } => true,
        ToServer::Track(track) => {
            kind = Some(Kind::Track);
            bytes = size_of::<ToServer>();
            if let TrackChange::Play {
                animator,
                ref animation,
                ..
            } = track.change
            {
                bytes += animation.len();
                let character = dom.ref_property(player, "Character");
                track.is_valid()
                    && is(animator, "Animator")
                    && character.is_some_and(|c| dom.is_ancestor_of(c, animator))
            } else {
                track.is_valid()
            }
        }
        ToServer::Clip(clip) => {
            kind = Some(Kind::Track);
            bytes = clip.bytes();
            clip.is_bounded()
        }
        ToServer::Click { detector, event } => {
            kind = Some(Kind::Action);
            is(*detector, "ClickDetector") && CLICKS.contains(event)
        }
        ToServer::Prompt(action) => {
            kind = Some(Kind::Action);
            is(action.prompt, "ProximityPrompt")
        }
        ToServer::ActivateTool(activation) => {
            kind = Some(Kind::Action);
            is(activation.tool, "Tool")
        }
        ToServer::MoveTool { tool, parent, .. } => is(*tool, "Tool") && sees(*parent),
        ToServer::LeaveSeat { seat } => sees(*seat),
        ToServer::HumanoidState(reported) => {
            kind = Some(Kind::Action);
            is(reported.humanoid, "Humanoid") && reported.state != State::None
        }
        ToServer::Sit { seat } => {
            kind = Some(Kind::Action);
            sees(*seat)
        }
        ToServer::Drive { seat, controls } => sees(*seat) && controls.iter().all(|v| near(*v)),
        ToServer::Pose {
            part,
            cframe,
            linear,
            angular,
        } => sees(*part) && is_place(cframe) && is_near(*linear) && is_near(*angular),
        ToServer::DragStart {
            detector,
            clicked_part,
            ray,
            view_frame,
            hit_frame,
            ..
        } => {
            is(*detector, "DragDetector")
                && sees(*clicked_part)
                && is_ray(ray)
                && is_place(view_frame)
                && is_place(hit_frame)
        }
        ToServer::DragContinue {
            detector,
            ray,
            view_frame,
            ..
        } => is(*detector, "DragDetector") && is_ray(ray) && is_place(view_frame),
        ToServer::DragEnd { detector } => is(*detector, "DragDetector"),
        ToServer::Remote(RemoteMessage {
            remote,
            kind: call,
            args,
        }) => {
            let Some(size) = rook_lua::size_within(args, limits.message_bytes) else {
                return Err(TOO_LARGE);
            };
            bytes = size + size_of::<ToServer>();
            for arg in args {
                arg.map_instances(&|id| sees(id).then_some(id));
            }
            let is = |class| remote.is_some_and(|r| is(r, class));
            match call {
                RemoteKind::FireServer if is("UnreliableRemoteEvent") => {
                    kind = Some(Kind::Unreliable);
                    size <= limits.unreliable_bytes
                }
                RemoteKind::FireServer => {
                    kind = Some(Kind::Event);
                    is("RemoteEvent") || is("TextChatService")
                }
                RemoteKind::InvokeServer { .. } => {
                    kind = Some(Kind::Invoke);
                    is("RemoteFunction")
                }
                RemoteKind::Reply { .. } => true,
                RemoteKind::FireClient { .. }
                | RemoteKind::FireAllClients
                | RemoteKind::InvokeClient { .. } => false,
            }
        }
    };
    if good {
        Ok(Admitted { kind, bytes })
    } else {
        Err(NOT_REPLICATED)
    }
}

fn near(v: f32) -> bool {
    v.abs() <= FARTHEST
}

fn is_near(v: glam::Vec3) -> bool {
    v.to_array().into_iter().all(near)
}

fn is_place(frame: &rook_types::CFrame) -> bool {
    let turn = frame.rotation;
    is_near(frame.position)
        && (turn.to_cols_array().into_iter()).all(|v| v.abs() <= 1.01)
        && (turn.determinant() - 1.0).abs() < 0.1
}

fn is_ray(ray: &rook_types::Ray) -> bool {
    [ray.origin, ray.direction]
        .into_iter()
        .all(|v| near(v.x) && near(v.y) && near(v.z))
}
