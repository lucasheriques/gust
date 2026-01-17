use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use crate::config::Config;
use crate::scanner::{FileContext, ScanResult};

/// A pattern that can be consolidated
#[derive(Debug, Clone)]
pub struct ConsolidatablePattern {
    /// Normalized class string (sorted, deduplicated)
    pub normalized: String,
    /// Individual classes
    pub classes: Vec<String>,
    /// Number of times this pattern appears
    pub occurrences: usize,
    /// Contexts where this pattern appears (HTML, JS, RSC)
    pub contexts: HashSet<FileContext>,
    /// Estimated bytes saved by consolidating
    pub bytes_saved: usize,
}

impl ConsolidatablePattern {
    /// Get a display string of classes
    pub fn classes_display(&self) -> String {
        self.classes.join(" ")
    }
}

/// A mapping from original class pattern to consolidated name
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassMapping {
    /// The original normalized class pattern
    pub original: String,
    /// The new consolidated class name (e.g., "g-a")
    pub consolidated: String,
    /// Individual classes in the pattern
    pub classes: Vec<String>,
    /// Number of occurrences
    pub occurrences: usize,
}

/// Statistics about detected patterns
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Stats {
    pub patterns_found: usize,
    pub total_occurrences: usize,
    pub estimated_savings_bytes: usize,
    pub css_overhead_bytes: usize,
    pub net_savings_bytes: i64,
}

/// Detect patterns that are worth consolidating
pub fn detect_patterns(scan_result: &ScanResult, config: &Config) -> Vec<ConsolidatablePattern> {
    let mut patterns: Vec<ConsolidatablePattern> = scan_result
        .patterns
        .iter()
        .filter_map(|entry| {
            let normalized = entry.key();
            let occurrence = entry.value();

            let occurrences = occurrence.locations.len();

            // Must meet minimum occurrence threshold
            if occurrences < config.min_occurrences {
                return None;
            }

            // Must have minimum number of classes
            if occurrence.classes.len() < config.min_classes {
                return None;
            }

            // Collect contexts
            let contexts: HashSet<FileContext> =
                occurrence.locations.iter().map(|l| l.context).collect();

            // SSR mode: must appear in both server and client contexts
            if config.ssr {
                let has_server = contexts.contains(&FileContext::Html)
                    || contexts.contains(&FileContext::Rsc);
                let has_client = contexts.contains(&FileContext::JavaScript);

                if !has_server || !has_client {
                    return None;
                }
            }

            // Calculate potential savings
            // Original: "flex items-center gap-4" repeated N times
            // New: "g-a" repeated N times + one CSS rule
            let original_bytes = normalized.len() * occurrences;
            let new_class_bytes = estimate_consolidated_name_length(config) * occurrences;
            let css_overhead = estimate_css_overhead(&occurrence.classes);

            let bytes_saved = original_bytes.saturating_sub(new_class_bytes);

            // Only include if net savings exceed threshold
            if bytes_saved <= css_overhead || bytes_saved < config.min_bytes_saved {
                return None;
            }

            Some(ConsolidatablePattern {
                normalized: normalized.clone(),
                classes: occurrence.classes.clone(),
                occurrences,
                contexts,
                bytes_saved,
            })
        })
        .collect();

    // Sort by occurrences (most frequent first) to give them shorter names
    patterns.sort_by(|a, b| b.occurrences.cmp(&a.occurrences));

    patterns
}

/// Create mappings from patterns to consolidated class names
pub fn create_mappings(patterns: &[ConsolidatablePattern], config: &Config) -> Vec<ClassMapping> {
    patterns
        .iter()
        .enumerate()
        .map(|(i, pattern)| {
            let consolidated = generate_class_name(i, &config.prefix);
            ClassMapping {
                original: pattern.normalized.clone(),
                consolidated,
                classes: pattern.classes.clone(),
                occurrences: pattern.occurrences,
            }
        })
        .collect()
}

/// Generate a sequential class name using base-36 encoding
/// 0 -> "g-a", 1 -> "g-b", ..., 35 -> "g-z", 36 -> "g-10", etc.
fn generate_class_name(index: usize, prefix: &str) -> String {
    // Use base-36 for short names (0-9, a-z)
    let suffix = to_base36(index);
    format!("{}{}", prefix, suffix)
}

/// Convert a number to base-36 string (0-9, a-z)
fn to_base36(mut n: usize) -> String {
    if n == 0 {
        return "a".to_string();
    }

    // Offset by 10 to start with letters (a-z) for single chars
    // Then use full base-36 (0-9, a-z) for longer names
    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";

    let mut result = Vec::new();

    // For the first 26 patterns, use single letters a-z
    if n < 26 {
        return ((b'a' + n as u8) as char).to_string();
    }

    // For patterns 26+, use base-36 encoding
    n -= 26;
    loop {
        result.push(CHARS[n % 36]);
        n /= 36;
        if n == 0 {
            break;
        }
    }

    result.reverse();
    String::from_utf8(result).unwrap()
}

/// Estimate the length of a consolidated class name
fn estimate_consolidated_name_length(config: &Config) -> usize {
    // prefix + 1-2 chars for most cases
    config.prefix.len() + 2
}

/// Estimate CSS overhead for a rule with the given classes
fn estimate_css_overhead(classes: &[String]) -> usize {
    // .g-abc { } = ~10 bytes
    // Each declaration = ~25 bytes average (property: value;)
    // We'll use the class count as a rough proxy
    10 + (classes.len() * 20)
}

/// Calculate statistics for the detected patterns
pub fn calculate_stats(patterns: &[ConsolidatablePattern], _config: &Config) -> Stats {
    let patterns_found = patterns.len();

    let total_occurrences: usize = patterns.iter().map(|p| p.occurrences).sum();

    let estimated_savings_bytes: usize = patterns.iter().map(|p| p.bytes_saved).sum();

    let css_overhead_bytes: usize = patterns
        .iter()
        .map(|p| estimate_css_overhead(&p.classes))
        .sum();

    let net_savings_bytes = estimated_savings_bytes as i64 - css_overhead_bytes as i64;

    Stats {
        patterns_found,
        total_occurrences,
        estimated_savings_bytes,
        css_overhead_bytes,
        net_savings_bytes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_to_base36() {
        assert_eq!(to_base36(0), "a");
        assert_eq!(to_base36(1), "b");
        assert_eq!(to_base36(25), "z");
        assert_eq!(to_base36(26), "a"); // Wraps to base-36 after z
    }

    #[test]
    fn test_generate_class_name() {
        assert_eq!(generate_class_name(0, "g-"), "g-a");
        assert_eq!(generate_class_name(1, "g-"), "g-b");
        assert_eq!(generate_class_name(25, "g-"), "g-z");
    }
}
