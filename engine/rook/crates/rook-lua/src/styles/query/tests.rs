use super::*;

#[test]
fn parses_filters_combinators_lists_and_pseudos() {
    let q = Query::parse(
        "Model#Wall[$OnFire = true] > Part.Apple[name = \"Hi\"][Size > 2], \
             Model:has(> Part#Root):in-radius(10, .x, #Root) >> :not(Tool, ImageButton)",
    )
    .unwrap();
    assert_eq!(q.selectors.len(), 2);
    let first = &q.selectors[0];
    assert_eq!(first.parts.len(), 2);
    assert_eq!(first.joins, [Combinator::Descendant, Combinator::Child]);
    assert_eq!(first.parts[0].class.as_deref(), Some("Model"));
    assert_eq!(first.parts[0].name.as_deref(), Some("Wall"));
    assert_eq!(first.parts[0].filters.len(), 1);
    assert_eq!(first.parts[1].filters.len(), 2);

    let second = &q.selectors[1];
    assert_eq!(
        second.joins,
        [Combinator::Descendant, Combinator::Descendant]
    );
    assert_eq!(second.parts[0].pseudos.len(), 2);
    assert!(matches!(second.parts[1].pseudos[0], Pseudo::Not(_)));
    match &second.parts[0].pseudos[1] {
        Pseudo::InRadius { radius, selectors } => {
            assert_eq!(*radius, 10.0);
            assert_eq!(selectors.len(), 2);
        }
        other => panic!("expected in-radius, got {other:?}"),
    }
}

#[test]
fn rejects_malformed_selectors() {
    let nested = format!("{}Part{}", ":not(".repeat(1024), ")".repeat(1024));
    for bad in [
        nested.as_str(),
        "Part,",
        "Frame[Text = true]junk",
        "Part ]",
        "Part#one#two",
        "",
        "[",
        "Part >",
        "Part:bogus",
        ":not(",
        "Part[CanCollide]",
        ":in-radius(-1, Part)",
        "Part[CanCollide = ]",
        "Part[CanCollide == true]",
        "Part[CanCollide = @]",
    ] {
        assert!(Query::parse(bad).is_err(), "should reject {bad:?}");
    }
}
