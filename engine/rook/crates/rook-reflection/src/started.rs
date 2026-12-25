use std::sync::LazyLock;

use serde::Deserialize;

#[derive(Deserialize)]
struct Started {
    both: Vec<String>,
    server: Vec<String>,
    client: Vec<String>,
}

static STARTED: LazyLock<Option<Started>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../data/services-at-start.json")).ok());

pub fn started_service(name: &str, is_client: bool) -> bool {
    STARTED.as_ref().is_some_and(|s| {
        let side = if is_client { &s.client } else { &s.server };
        s.both.iter().chain(side).any(|n| n == name)
    })
}
