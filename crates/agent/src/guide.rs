//! Short references an agent reads before writing content.

pub const TOPICS: [&str; 10] = [
    "request",
    "auth",
    "scripts",
    "checks",
    "variables",
    "runs",
    "settings",
    "specification",
    "visualizer",
    "limits",
];

pub fn read(topic: &str) -> Option<&'static str> {
    Some(match topic {
        "request" => include_str!("guide/request.md"),
        "auth" => include_str!("guide/auth.md"),
        "scripts" => include_str!("guide/scripts.md"),
        "checks" => include_str!("guide/checks.md"),
        "variables" => include_str!("guide/variables.md"),
        "runs" => include_str!("guide/runs.md"),
        "settings" => include_str!("guide/settings.md"),
        "specification" => include_str!("guide/specification.md"),
        "visualizer" => include_str!("guide/visualizer.md"),
        "limits" => include_str!("guide/limits.md"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_topic_has_a_page() {
        for topic in super::TOPICS {
            assert!(
                super::read(topic).is_some_and(|page| page.len() > 100),
                "{topic}"
            );
        }
    }
}
