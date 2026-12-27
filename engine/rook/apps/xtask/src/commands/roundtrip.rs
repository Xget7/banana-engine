use std::path::Path;

use rook_formats::{CompareOptions, Format, INVALID_UTF8, compare_with, load, save};

pub(crate) fn run(file: &Path, to: Option<Format>) -> anyhow::Result<()> {
    let bytes = fs_err::read(file)?;
    let first = load(&bytes)?;
    let target = to.unwrap_or(first.format);
    let saved = save(&first.dom, target)?;
    let second = load(&saved)?;

    // Converting to XML loses float digits, so allow a small tolerance then.
    let options = CompareOptions {
        float_tolerance: (first.format != target).then_some(1e-5),
    };
    let diffs = compare_with(&first.dom, &second.dom, options);
    println!(
        "{}: {:?} -> {:?}, {} bytes -> {} bytes",
        file.display(),
        first.format,
        target,
        bytes.len(),
        saved.len()
    );
    let skipped: Vec<_> = (first.skipped.iter().map(|skip| ("input", skip)))
        .chain(second.skipped.iter().map(|skip| ("reloaded", skip)))
        .collect();
    for (side, skip) in skipped.iter().take(50) {
        let item = (skip.item_referent.as_ref())
            .map_or_else(String::new, |referent| format!(" on item {referent:?}"));
        let outcome = if skip.type_name == INVALID_UTF8 {
            "held invalid UTF-8 and was read with U+FFFD in its place".to_owned()
        } else {
            format!("was not read (stored type {:?})", skip.type_name)
        };
        println!(
            "  {side}: {:?} of class {:?}{item} {outcome}",
            skip.property, skip.class
        );
    }
    if skipped.len() > 50 {
        println!("  ... and {} more not read or replaced", skipped.len() - 50);
    }
    if diffs.is_empty() && skipped.is_empty() {
        println!("round trip OK: no differences");
        return Ok(());
    }
    for d in diffs.iter().take(50) {
        println!("  {d:?}");
    }
    if diffs.len() > 50 {
        println!("  ... and {} more", diffs.len() - 50);
    }
    let replaced = (skipped.iter())
        .filter(|(_, skip)| skip.type_name == INVALID_UTF8)
        .count();
    anyhow::bail!(
        "differences: {}, properties not read: {}, replaced: {replaced}",
        diffs.len(),
        skipped.len() - replaced
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_property_that_was_not_read_fails_the_round_trip() {
        let part = |extra: &str| {
            format!(
                r#"<roblox version="4"><Item class="Part" referent="RBX0"><Properties><string name="Name">P</string>{extra}</Properties></Item></roblox>"#
            )
        };
        let reference =
            r#"<BinaryString name="AttributesSerialize">AQAAAAQAAABNUmVmJQAAAAA=</BinaryString>"#;
        for (case, extra, whole) in [
            ("clean", "", true),
            ("attribute reference", reference, false),
            (
                "unknown type",
                r#"<FutureType name="Later"><A>1</A></FutureType>"#,
                false,
            ),
        ] {
            let file = std::env::temp_dir().join(format!(
                "xtask-roundtrip-{}-{}.rbxmx",
                std::process::id(),
                case.replace(' ', "-")
            ));
            fs_err::write(&file, part(extra)).unwrap();
            let result = run(&file, None);
            fs_err::remove_file(&file).unwrap();
            assert_eq!(result.is_ok(), whole, "{case}: {result:?}");
        }
    }
}
