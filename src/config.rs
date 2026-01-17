use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Build directory to process (e.g., ".next", "dist", "build")
    pub build_dir: String,

    /// Minimum number of times a pattern must appear to be consolidated
    pub min_occurrences: usize,

    /// Minimum number of classes in a pattern to be considered
    pub min_classes: usize,

    /// Enable SSR-safe mode - only consolidate patterns appearing in both server and client
    pub ssr: bool,

    /// Dry run mode - don't actually modify files
    pub dry_run: bool,

    /// Create backups before modifying files
    pub backup: bool,

    /// Prefix for consolidated class names (e.g., "g-" -> "g-a", "g-b")
    pub prefix: String,

    /// Minimum bytes saved for a pattern to be worth consolidating
    pub min_bytes_saved: usize,

    /// Class patterns to exclude from consolidation (e.g., "js-*", "data-*")
    pub exclude_patterns: Vec<String>,

    /// File extensions to process
    pub extensions: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            build_dir: ".next".to_string(),
            min_occurrences: 2,
            min_classes: 2,
            ssr: false,
            dry_run: false,
            backup: false,
            prefix: "g-".to_string(),
            min_bytes_saved: 10,
            exclude_patterns: vec![
                "js-*".to_string(),
                "data-*".to_string(),
                "test-*".to_string(),
                "qa-*".to_string(),
            ],
            extensions: vec![
                "js".to_string(),
                "jsx".to_string(),
                "html".to_string(),
                "css".to_string(),
            ],
        }
    }
}

impl Config {
    /// Calculate CSS overhead for a single rule (selector + braces + newlines)
    pub fn css_rule_overhead(&self) -> usize {
        // .g-abc { } = ~15 bytes base + declarations
        15 + self.prefix.len()
    }

    /// Check if a class name matches any exclude pattern
    pub fn is_excluded(&self, class: &str) -> bool {
        for pattern in &self.exclude_patterns {
            if pattern.ends_with('*') {
                let prefix = &pattern[..pattern.len() - 1];
                if class.starts_with(prefix) {
                    return true;
                }
            } else if class == pattern {
                return true;
            }
        }
        false
    }
}
