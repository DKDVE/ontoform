//! Model names shared by the benchmark harness (spec 00) and `extract` (spec 02): the alias
//! deny-list (Decisions 00.12 and 02.11) and the recorded temperature setting.

/// The temperature setting recorded with every recording: dag-agent 0.1.1 sends none.
pub const TEMPERATURE: &str = "not set (provider default; dag-agent 0.1.1 sends none)";

/// Whether `name`, the part of a model string after `openai:`, is an alias rather than an
/// exact version: `auto`, `latest`, or any name ending in `-latest` (00.12, 02.11).
pub fn is_alias(name: &str) -> bool {
    name == "auto" || name == "latest" || name.ends_with("-latest")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliases_are_auto_latest_and_dash_latest() {
        for name in ["auto", "latest", "gpt-4o-latest", "-latest"] {
            assert!(is_alias(name), "{name}");
        }
        for name in [
            "gpt-oss-120b",
            "latest-model",
            "autopilot",
            "gpt-4o-2024-08-06",
        ] {
            assert!(!is_alias(name), "{name}");
        }
    }
}
