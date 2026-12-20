use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::runtime::world::EffectCall;
use crate::tests::*;
use rook_dom::Dom;

fn effect_calls(source: &str) -> Vec<EffectCall> {
    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.run_source("Workspace.Script", source, None).unwrap();
    rt.world()
        .effect_calls
        .iter()
        .map(|(_, call)| call.clone())
        .collect()
}

/// `ParticleEmitter2D:Emit` and `Clear` record the same calls as
/// ParticleEmitter's, in order: 16 particles when the count is left out,
/// fractions round down and a negative count emits nothing (Inference,
/// from ParticleEmitter's behavior).
#[test]
fn emit_and_clear_reach_the_effect_calls() {
    let calls = effect_calls(
        r#"
        local frame = Instance.new("Frame")
        local e = Instance.new("ParticleEmitter2D")
        e.Parent = frame
        e:Emit()
        e:Emit(5)
        e:Emit(2.9)
        e:Emit(-3)
        e:Clear()
        "#,
    );
    assert_eq!(
        calls,
        [
            EffectCall::Emit(16),
            EffectCall::Emit(5),
            EffectCall::Emit(2),
            EffectCall::Emit(0),
            EffectCall::Clear
        ]
    );
}

/// A count that isn't a number is refused, naming the argument and what it
/// got, and nothing is recorded.
#[test]
fn emit_rejects_a_count_that_is_not_a_number() {
    expect(
        r#"
        local frame = Instance.new("Frame")
        local e = Instance.new("ParticleEmitter2D")
        e.Parent = frame
        print(pcall(function() e:Emit(true) end))
        print(pcall(function() e:Emit({}) end))
        "#,
        0,
        &[
            "false invalid argument #1 to 'Emit' (number expected, got boolean)",
            "false invalid argument #1 to 'Emit' (number expected, got table)",
        ],
    );
}
