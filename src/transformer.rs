use anyhow::{Context, Result};
use rayon::prelude::*;
use regex::Regex;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::config::Config;
use crate::pattern::ClassMapping;
use crate::scanner::ScanResult;

/// Result of transforming files
#[derive(Debug)]
pub struct TransformResult {
    pub files_modified: usize,
    pub replacements_made: usize,
    pub bytes_saved: usize,
    pub css_bytes_added: usize,
}

/// Transform files by replacing class patterns with consolidated names
pub fn transform_files(
    scan_result: &ScanResult,
    mappings: &[ClassMapping],
    config: &Config,
) -> Result<TransformResult> {
    // Build a lookup map: normalized pattern -> consolidated name
    let pattern_map: HashMap<String, &ClassMapping> = mappings
        .iter()
        .map(|m| (m.original.clone(), m))
        .collect();

    let files_modified = AtomicUsize::new(0);
    let replacements_made = AtomicUsize::new(0);
    let bytes_saved = AtomicUsize::new(0);

    // Process files in parallel
    let results: Vec<Result<Option<(PathBuf, String, usize, usize)>>> = scan_result
        .scanned_files
        .par_iter()
        .map(|file| {
            transform_file(file, &pattern_map, config)
        })
        .collect();

    // Apply transformations
    for result in results {
        if let Ok(Some((path, new_content, count, saved))) = result {
            if !config.dry_run {
                if config.backup {
                    let backup_path = path.with_extension("bak");
                    fs::copy(&path, &backup_path)
                        .with_context(|| format!("Failed to create backup of {}", path.display()))?;
                }

                fs::write(&path, new_content)
                    .with_context(|| format!("Failed to write {}", path.display()))?;
            }

            files_modified.fetch_add(1, Ordering::Relaxed);
            replacements_made.fetch_add(count, Ordering::Relaxed);
            bytes_saved.fetch_add(saved, Ordering::Relaxed);
        }
    }

    // Calculate CSS overhead
    let css_bytes_added: usize = mappings
        .iter()
        .map(|m| {
            // Estimate: .g-abc { declarations } = ~50-100 bytes per rule
            50 + m.classes.len() * 20
        })
        .sum();

    Ok(TransformResult {
        files_modified: files_modified.load(Ordering::Relaxed),
        replacements_made: replacements_made.load(Ordering::Relaxed),
        bytes_saved: bytes_saved.load(Ordering::Relaxed),
        css_bytes_added,
    })
}

/// Transform a single file, returning the new content if changes were made
fn transform_file(
    path: &PathBuf,
    pattern_map: &HashMap<String, &ClassMapping>,
    _config: &Config,
) -> Result<Option<(PathBuf, String, usize, usize)>> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("Failed to read {}", path.display()))?;

    let (new_content, count, bytes_saved) = replace_class_patterns(&content, pattern_map);

    if count > 0 {
        Ok(Some((path.clone(), new_content, count, bytes_saved)))
    } else {
        Ok(None)
    }
}

/// Replace class patterns in content with consolidated names
fn replace_class_patterns(
    content: &str,
    pattern_map: &HashMap<String, &ClassMapping>,
) -> (String, usize, usize) {
    let mut result = content.to_string();
    let mut total_count = 0;
    let mut total_bytes_saved = 0;

    // Build regex patterns for each class attribute format
    let patterns = [
        // className="..." or className='...'
        (r#"(className\s*=\s*)(["'])([^"']+)(["'])"#, 3),
        // className:"..." (minified)
        (r#"(["']?className["']?\s*:\s*)(["'])([^"']+)(["'])"#, 3),
        // class="..." or class='...'
        (r#"(class\s*=\s*)(["'])([^"']+)(["'])"#, 3),
    ];

    for (pattern_str, class_group) in patterns {
        let re = match Regex::new(pattern_str) {
            Ok(r) => r,
            Err(_) => continue,
        };

        let mut new_result = String::new();
        let mut last_end = 0;

        for caps in re.captures_iter(&result) {
            let full_match = caps.get(0).unwrap();
            let class_content = caps.get(class_group).unwrap();

            // Get the parts before and after the class content
            let prefix = &result[full_match.start()..class_content.start()];
            let suffix = &result[class_content.end()..full_match.end()];

            // Try to replace the class content
            let original_classes = class_content.as_str();
            let (replaced, replaced_count, bytes_diff) =
                try_replace_classes(original_classes, pattern_map);

            new_result.push_str(&result[last_end..full_match.start()]);

            if replaced_count > 0 {
                new_result.push_str(prefix);
                new_result.push_str(&replaced);
                new_result.push_str(suffix);
                total_count += replaced_count;
                total_bytes_saved += bytes_diff;
            } else {
                new_result.push_str(full_match.as_str());
            }

            last_end = full_match.end();
        }

        new_result.push_str(&result[last_end..]);
        result = new_result;
    }

    (result, total_count, total_bytes_saved)
}

/// Try to replace a class string with consolidated names
fn try_replace_classes(
    class_str: &str,
    pattern_map: &HashMap<String, &ClassMapping>,
) -> (String, usize, usize) {
    // Normalize the classes
    let classes: Vec<String> = class_str
        .split_whitespace()
        .map(|s| s.to_string())
        .collect();

    // Sort and join to create normalized key
    let mut sorted = classes.clone();
    sorted.sort();
    sorted.dedup();
    let normalized = sorted.join(" ");

    // Check if this exact pattern exists
    if let Some(mapping) = pattern_map.get(&normalized) {
        let original_len = class_str.len();
        let new_len = mapping.consolidated.len();
        let bytes_saved = original_len.saturating_sub(new_len);
        return (mapping.consolidated.clone(), 1, bytes_saved);
    }

    // No match - return original
    (class_str.to_string(), 0, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_replace_classes() {
        let mut pattern_map = HashMap::new();
        let mapping = ClassMapping {
            original: "flex gap-4 items-center".to_string(),
            consolidated: "g-a".to_string(),
            classes: vec![
                "flex".to_string(),
                "gap-4".to_string(),
                "items-center".to_string(),
            ],
            occurrences: 5,
        };
        pattern_map.insert(mapping.original.clone(), &mapping);

        // Test exact match (different order)
        let (result, count, _) = try_replace_classes("items-center flex gap-4", &pattern_map);
        assert_eq!(result, "g-a");
        assert_eq!(count, 1);
    }

    #[test]
    fn test_no_match() {
        let pattern_map: HashMap<String, &ClassMapping> = HashMap::new();

        let (result, count, _) = try_replace_classes("flex gap-2", &pattern_map);
        assert_eq!(result, "flex gap-2");
        assert_eq!(count, 0);
    }
}
