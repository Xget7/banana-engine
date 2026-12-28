use std::path::Path;

use rook_formats::{
    CompareOptions, Format, INVALID_UTF8, SkippedProperty, compare_with, load,
    without_xml_forbidden_text,
};

pub(crate) fn run(file: &Path, to: Option<Format>) -> anyhow::Result<()> {
    let bytes = fs_err::read(file)?;
    let first = load(&bytes)?;
    let target = to.unwrap_or(first.format);
    let saved = first.save(target)?;
    for value in saved.unwritten.iter().take(50) {
        println!(
            "  warning: {target:?} output omitted {:?} of class {:?} (stored type {:?})",
            value.property, value.class, value.type_name
        );
    }
    if saved.unwritten.len() > 50 {
        println!("  ... and {} more omitted", saved.unwritten.len() - 50);
    }
    let second = load(&saved.bytes)?;

    // Converting to XML loses float digits, so allow a small tolerance then.
    let options = CompareOptions {
        float_tolerance: (first.format != target).then_some(1e-5),
    };
    let carried = (target == Format::Xml)
        .then(|| without_xml_forbidden_text(&first.dom))
        .flatten();
    let diffs = compare_with(carried.as_ref().unwrap_or(&first.dom), &second.dom, options);
    println!(
        "{}: {:?} -> {:?}, {} bytes -> {} bytes",
        file.display(),
        first.format,
        target,
        bytes.len(),
        saved.bytes.len()
    );
    let skipped: Vec<_> = (first.skipped.iter().map(|skip| ("input", skip)))
        .chain(second.skipped.iter().map(|skip| ("reloaded", skip)))
        .filter(|(_, skip)| skip.type_name != INVALID_UTF8)
        .collect();
    for (side, skip) in skipped.iter().take(50) {
        let item = (skip.item_referent.as_ref())
            .map_or_else(String::new, |referent| format!(" on item {referent:?}"));
        println!(
            "  {side}: {:?} of class {:?}{item} was not read (stored type {:?})",
            skip.property, skip.class, skip.type_name
        );
    }
    if skipped.len() > 50 {
        println!("  ... and {} more not read", skipped.len() - 50);
    }
    for text in saved.replaced.iter().take(50) {
        println!(
            "  warning: {:?} of class {:?} holds a {}, and the export writes U+FFFD in its place",
            text.property, text.class, text.type_name
        );
    }
    if saved.replaced.len() > 50 {
        println!("  ... and {} more replaced", saved.replaced.len() - 50);
    }
    let lost =
        !saved.unwritten.is_empty() || bytes_lost(&first.skipped, &saved.replaced, &second.skipped);
    if diffs.is_empty() && skipped.is_empty() && !lost {
        println!("round trip OK: no differences");
        return Ok(());
    }
    for d in diffs.iter().take(50) {
        println!("  {d:?}");
    }
    if diffs.len() > 50 {
        println!("  ... and {} more", diffs.len() - 50);
    }
    anyhow::bail!(
        "differences: {}, properties not read: {}, stored bytes lost: {lost}",
        diffs.len(),
        skipped.len()
    )
}

fn bytes_lost(
    read: &[SkippedProperty],
    replaced: &[SkippedProperty],
    reread: &[SkippedProperty],
) -> bool {
    fn stored(text: &SkippedProperty) -> (&str, &str, &[u8]) {
        (&text.class, &text.property, &text.stored)
    }
    fn invalid(text: &&SkippedProperty) -> bool {
        text.type_name == INVALID_UTF8
    }
    let mut expected: Vec<_> = read.iter().filter(invalid).map(stored).collect();
    for text in replaced.iter().map(stored) {
        if let Some(at) = expected.iter().position(|&kept| kept == text) {
            expected.swap_remove(at);
        }
    }
    let mut found: Vec<_> = reread.iter().filter(invalid).map(stored).collect();
    expected.sort_unstable();
    found.sort_unstable();
    expected != found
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
