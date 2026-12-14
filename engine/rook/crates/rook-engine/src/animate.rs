//! Roblox's `Animate` script for characters, read from its client packages
//! (`avatar/scripts/humanoidAnimateR15.lua` and the StringValues and
//! Animations it reads, `avatar/animations/humanoidR15AnimateChildren.rbxm`)
//! when the first character spawns, and never shipped
//! (docs/design/policies.md#content-and-assets,
//! docs/behavior/characters/animation.md).

use std::sync::{Arc, OnceLock};

use rbx_dom_weak::WeakDom;
use rook_lua::{AnimateSource, RigType};
use rook_types::Value;

const R15_SCRIPT: &str = "rbxasset://avatar/scripts/humanoidAnimateR15.lua";
const R15_CHILDREN: &str = "rbxasset://avatar/animations/humanoidR15AnimateChildren.rbxm";

struct Files {
    source: String,
    children: WeakDom,
}

/// `Animate` scripts for a server, read through `resolver`. R6 characters
/// get none: the packages hold no R6 script, only its children.
pub(crate) fn source(resolver: Arc<rook_content::Resolver>) -> AnimateSource {
    let files: Arc<OnceLock<Option<Files>>> = Arc::default();
    AnimateSource(Arc::new(move |dom, rig| {
        if rig != RigType::R15 {
            return None;
        }
        let files = files.get_or_init(|| read(&resolver)).as_ref()?;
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
    }))
}

fn read(resolver: &rook_content::Resolver) -> Option<Files> {
    let fetch = |url: &str| {
        rook_content::ContentRef::parse(url)
            .and_then(|r| resolver.resolve(&r).ok())
            .map(|f| f.bytes)
    };
    let files = (|| {
        let source = String::from_utf8(fetch(R15_SCRIPT)?.to_vec()).ok()?;
        let children = rook_formats::load(&fetch(R15_CHILDREN)?).ok()?.dom;
        Some(Files { source, children })
    })();
    if files.is_none() {
        tracing::warn!("{R15_SCRIPT} isn't available: characters don't animate");
    }
    files
}
