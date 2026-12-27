use mlua::{Buffer, Lua, Value as LuaValue};
use rook_audio::graph::Channel;
use rook_dom::InstanceId;

use crate::api::methods::RawMethod;
use crate::audio_api::streams::{channels, join, split};
use crate::runtime::ctx::args::{Args, cast_error};
use crate::runtime::ctx::{ApiResult, Outcome, ScriptError, with_world};
use crate::space_area::SPACE;

const SAMPLE: usize = size_of::<f32>();
const FLAG: &str = "RookAudioStreams";

fn enabled(lua: &Lua, class: &str) -> ApiResult<()> {
    let on = with_world(lua, |w| {
        w.fast_flags
            .get(FLAG)
            .is_some_and(|value| value.eq_ignore_ascii_case("true"))
    });
    if on {
        Ok(())
    } else {
        Err(ScriptError(format!("{class} is not enabled")))
    }
}

pub(super) fn native(owner: &str, name: &str) -> Option<RawMethod> {
    Some(match (owner, name) {
        ("AudioStreamReader", "Peek") => peek,
        ("AudioStreamReader", "Read") => read,
        ("AudioStreamWriter", "Space") => space,
        ("AudioStreamWriter", "Write") => write,
        _ => return None,
    })
}

fn peek(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    take(lua, this, a, false)
}

fn read(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    take(lua, this, a, true)
}

fn take(lua: &Lua, this: InstanceId, a: &Args, consume: bool) -> ApiResult<Outcome> {
    let (layout, buffers) = arguments(lua, this, a)?;
    let wanted = frames(&buffers);
    let heard = with_world(lua, |w| {
        if consume {
            w.area[SPACE].audio.streams.read(this, wanted)
        } else {
            w.area[SPACE].audio.streams.peek(this, wanted)
        }
    });
    for (&channel, buffer) in layout.iter().zip(&buffers) {
        for (i, &frame) in heard.iter().enumerate() {
            buffer.write_bytes(i * SAMPLE, &split(frame, channel, layout).to_le_bytes());
        }
    }
    Outcome::ret(lua, heard.len())
}

fn space(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    enabled(lua, a.member().0)?;
    Outcome::ret(
        lua,
        with_world(lua, |w| w.area[SPACE].audio.streams.space(&w.dom, this)),
    )
}

fn write(lua: &Lua, this: InstanceId, a: &Args) -> ApiResult<Outcome> {
    let (layout, buffers) = arguments(lua, this, a)?;
    let space = with_world(lua, |w| w.area[SPACE].audio.streams.space(&w.dom, this));
    let taken = frames(&buffers).min(space);
    let samples = (0..taken).map(|i| {
        join(layout.iter().zip(&buffers).map(|(&channel, buffer)| {
            let sample = f32::from_le_bytes(buffer.read_bytes(i * SAMPLE));
            (channel, sample)
        }))
    });
    with_world(lua, |w| w.area[SPACE].audio.streams.write(this, samples));
    Outcome::ret(lua, taken)
}

fn arguments(
    lua: &Lua,
    this: InstanceId,
    a: &Args,
) -> ApiResult<(&'static [Channel], Vec<Buffer>)> {
    enabled(lua, a.member().0)?;
    a.check_declared(lua)?;
    let mut buffers = Vec::new();
    if let LuaValue::Table(list) = a.get(0) {
        for item in list.clone().sequence_values::<LuaValue>() {
            match item? {
                LuaValue::Buffer(buffer) => buffers.push(buffer),
                other => return Err(cast_error(&other, "buffer")),
            }
        }
    }
    let name = with_world(lua, |w| w.dom.enum_item_property(this, "Layout")).unwrap_or("Mono");
    let layout = channels(name);
    if buffers.len() != layout.len() {
        let (class, method) = a.member();
        let plural = if layout.len() == 1 { "" } else { "s" };
        return Err(ScriptError(format!(
            "{class}:{method} takes {} buffer{plural} for the {name} layout, got {}",
            layout.len(),
            buffers.len()
        )));
    }
    Ok((layout, buffers))
}

fn frames(buffers: &[Buffer]) -> usize {
    buffers.iter().map(|b| b.len() / SAMPLE).min().unwrap_or(0)
}
