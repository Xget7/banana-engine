//! Roblox's `Animate` and `Health` scripts for characters, read from its
//! client packages (`avatar/scripts/humanoidAnimateR15.lua`, the
//! StringValues and Animations it reads in
//! `avatar/animations/humanoidR15AnimateChildren.rbxm`, and
//! `avatar/scripts/humanoidHealthRegenScript.rbxmx`) when the first
//! character spawns, and never shipped
//! (docs/design/policies.md#content-and-assets).

use std::sync::{Arc, OnceLock};

use rbx_dom_weak::WeakDom;
use rook_dom::{Dom, InstanceId};
use rook_lua_characters::{DefaultScript, DefaultScripts, RigType};
use rook_types::Value;

const R15_SCRIPT: &str = "rbxasset://avatar/scripts/humanoidAnimateR15.lua";
const R15_CHILDREN: &str = "rbxasset://avatar/animations/humanoidR15AnimateChildren.rbxm";
const R6_SCRIPT: &str = "rbxasset://avatar/scripts/humanoidAnimatePlayEmote.rbxm";
const HEALTH: &str = "rbxasset://avatar/scripts/humanoidHealthRegenScript.rbxmx";

struct Animate {
    source: String,
    children: WeakDom,
}

pub(crate) fn source(resolver: Arc<rook_content::Resolver>) -> DefaultScripts {
    let animate: Arc<OnceLock<Option<Animate>>> = Arc::default();
    let r6: Arc<OnceLock<Option<WeakDom>>> = Arc::default();
    let health: Arc<OnceLock<Option<WeakDom>>> = Arc::default();
    DefaultScripts(Arc::new(move |dom, script, rig| match script {
        DefaultScript::Animate if rig == RigType::R15 => build_animate(
            dom,
            animate.get_or_init(|| read_animate(&resolver)).as_ref()?,
        ),
        DefaultScript::Animate => build_script(
            dom,
            r6.get_or_init(|| read_model(&resolver, R6_SCRIPT, "characters don't animate"))
                .as_ref()?,
        ),
        DefaultScript::Health => build_script(
            dom,
            health
                .get_or_init(|| read_model(&resolver, HEALTH, "characters don't regenerate health"))
                .as_ref()?,
        ),
    }))
}

fn build_animate(dom: &mut Dom, files: &Animate) -> Option<InstanceId> {
    let script = dom.create_by_name("LocalScript").ok()?;
    dom.set_name(script, "Animate".into()).ok()?;
    let source = Value::String(files.source.clone());
    dom.set_property_by_name(script, "Source", source).ok()?;
    let holder = dom.create_by_name("Folder").ok()?;
    // The file's one root is a Folder `AnimationDefaultChildren`
    // (Observed), while the script finds its values and `PlayEmote`
    // as its own children, so a Folder at the top gives its children.
    for top in rook_formats::copy_into_dom(&files.children, dom, holder).top {
        let moved = match dom.class_name(top) == "Folder" {
            true => dom.children(top).to_vec(),
            false => vec![top],
        };
        for child in moved {
            rook_dom::ignore_stale(dom.set_parent(child, Some(script)));
        }
    }
    rook_dom::ignore_stale(dom.destroy(holder));
    Some(script)
}

fn build_script(dom: &mut Dom, file: &WeakDom) -> Option<InstanceId> {
    let holder = dom.create_by_name("Folder").ok()?;
    let top = rook_formats::copy_into_dom(file, dom, holder).top;
    let script = top.first().copied()?;
    dom.set_parent(script, None).ok()?;
    rook_dom::ignore_stale(dom.destroy(holder));
    Some(script)
}

fn fetch(resolver: &rook_content::Resolver, url: &str) -> Option<Vec<u8>> {
    rook_content::ContentRef::parse(url)
        .and_then(|r| resolver.resolve(&r).ok())
        .map(|f| f.bytes.to_vec())
}

fn read_animate(resolver: &rook_content::Resolver) -> Option<Animate> {
    let files = (|| {
        let source = String::from_utf8(fetch(resolver, R15_SCRIPT)?).ok()?;
        let bytes = fetch(resolver, R15_CHILDREN)?;
        let children = rook_formats::load(&bytes).ok()?.dom;
        Some(Animate { source, children })
    })();
    if files.is_none() {
        tracing::warn!("{R15_SCRIPT} isn't available: characters don't animate");
    }
    files
}

fn read_model(resolver: &rook_content::Resolver, url: &str, without: &str) -> Option<WeakDom> {
    let file = fetch(resolver, url).and_then(|bytes| Some(rook_formats::load(&bytes).ok()?.dom));
    if file.is_none() {
        tracing::warn!("{url} isn't available: {without}");
    }
    file
}
