//! intel_tex_2 links a C++ object (its ASTC encoder) without the C++
//! runtime it calls into. macOS and Windows link that runtime anyway; on
//! Linux every binary and test with this crate fails to link
//! (`undefined symbol: __gxx_personality_v0`) unless something asks for it.

fn main() {
    let target = |key| std::env::var(key).unwrap_or_default();
    if target("CARGO_CFG_TARGET_OS") == "linux"
        && target("CARGO_CFG_TARGET_ENV") == "gnu"
        && target("CARGO_CFG_TARGET_ARCH") != "wasm32"
    {
        println!("cargo:rustc-link-lib=stdc++");
    }
}
