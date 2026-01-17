use anyhow::{Context, Result};
use dashmap::DashMap;
use lazy_static::lazy_static;
use rayon::prelude::*;
use regex::Regex;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

use crate::config::Config;

/// Represents the context where a class pattern was found
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileContext {
    /// Server-rendered HTML files
    Html,
    /// Client-side JavaScript files
    JavaScript,
    /// React Server Component payloads
    Rsc,
    /// CSS files
    Css,
}

/// A location where a class pattern was found
#[derive(Debug, Clone)]
pub struct Location {
    pub file: PathBuf,
    pub context: FileContext,
    pub line: Option<usize>,
}

/// Information about a found class pattern
#[derive(Debug, Clone)]
pub struct ClassOccurrence {
    /// The original class string as found in the file
    pub original: String,
    /// Normalized (sorted, deduplicated) class list
    pub normalized: String,
    /// Individual classes
    pub classes: Vec<String>,
    /// Where this pattern was found
    pub locations: Vec<Location>,
}

/// Result of scanning the build directory
#[derive(Debug)]
pub struct ScanResult {
    /// Map of normalized pattern -> occurrence info
    pub patterns: DashMap<String, ClassOccurrence>,
    /// All files that were scanned
    pub scanned_files: Vec<PathBuf>,
    /// Files that had errors (path, error message)
    pub errors: Vec<(PathBuf, String)>,
}

lazy_static! {
    // JSX: className="..." or className='...'
    static ref RE_JSX_CLASSNAME: Regex = Regex::new(
        r#"className\s*=\s*["']([^"']+)["']"#
    ).unwrap();

    // JSX minified: className:"..." or "className":"..."
    static ref RE_JSX_MINIFIED: Regex = Regex::new(
        r#"["']?className["']?\s*:\s*["']([^"']+)["']"#
    ).unwrap();

    // HTML: class="..." or class='...'
    static ref RE_HTML_CLASS: Regex = Regex::new(
        r#"class\s*=\s*["']([^"']+)["']"#
    ).unwrap();

    // HTML entity encoded: class=&quot;...&quot;
    static ref RE_HTML_ENCODED: Regex = Regex::new(
        r#"class\s*=\s*(?:&quot;|&#34;)([^&]+)(?:&quot;|&#34;)"#
    ).unwrap();

    // RSC payload: \"className\":\"...\"
    static ref RE_RSC_PAYLOAD: Regex = Regex::new(
        r#"\\"className\\":\s*\\"([^\\]+)\\""#
    ).unwrap();

    // Vue/other: class:"..."
    static ref RE_VUE_CLASS: Regex = Regex::new(
        r#"class\s*:\s*["']([^"']+)["']"#
    ).unwrap();
}

/// Scan the build directory for class patterns
pub fn scan_build_dir(config: &Config) -> Result<ScanResult> {
    let build_path = Path::new(&config.build_dir);

    if !build_path.exists() {
        anyhow::bail!("Build directory not found: {}", config.build_dir);
    }

    let patterns: DashMap<String, ClassOccurrence> = DashMap::new();
    let errors: DashMap<PathBuf, String> = DashMap::new();

    // Collect all files to scan
    let files: Vec<PathBuf> = WalkDir::new(build_path)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter(|e| {
            let path = e.path();
            if let Some(ext) = path.extension() {
                let ext_str = ext.to_string_lossy().to_lowercase();
                matches!(ext_str.as_str(), "js" | "jsx" | "html" | "htm" | "css")
            } else {
                false
            }
        })
        .map(|e| e.path().to_path_buf())
        .collect();

    let scanned_files = files.clone();

    // Process files in parallel
    files.par_iter().for_each(|file| {
        match scan_file(file, config) {
            Ok(occurrences) => {
                for occ in occurrences {
                    patterns
                        .entry(occ.normalized.clone())
                        .and_modify(|existing| {
                            existing.locations.extend(occ.locations.clone());
                        })
                        .or_insert(occ);
                }
            }
            Err(e) => {
                errors.insert(file.clone(), e.to_string());
            }
        }
    });

    let errors: Vec<(PathBuf, String)> = errors.into_iter().collect();

    Ok(ScanResult {
        patterns,
        scanned_files,
        errors,
    })
}

/// Scan a single file for class patterns
fn scan_file(path: &Path, config: &Config) -> Result<Vec<ClassOccurrence>> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read {}", path.display()))?;

    let context = determine_context(path);
    let mut occurrences = Vec::new();

    // Apply all regex patterns
    let regexes: &[&Regex] = &[
        &RE_JSX_CLASSNAME,
        &RE_JSX_MINIFIED,
        &RE_HTML_CLASS,
        &RE_HTML_ENCODED,
        &RE_RSC_PAYLOAD,
        &RE_VUE_CLASS,
    ];

    for regex in regexes {
        for cap in regex.captures_iter(&content) {
            if let Some(class_match) = cap.get(1) {
                let class_str = class_match.as_str();

                // Skip if it looks like a dynamic class (contains ${, concat, etc.)
                if is_dynamic_class(class_str) {
                    continue;
                }

                // Parse and normalize classes
                let classes = parse_classes(class_str, config);

                if classes.len() >= config.min_classes {
                    let normalized = normalize_classes(&classes);

                    occurrences.push(ClassOccurrence {
                        original: class_str.to_string(),
                        normalized,
                        classes,
                        locations: vec![Location {
                            file: path.to_path_buf(),
                            context,
                            line: None, // Could calculate line number if needed
                        }],
                    });
                }
            }
        }
    }

    Ok(occurrences)
}

/// Determine the file context based on extension and path
fn determine_context(path: &Path) -> FileContext {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    let path_str = path.to_string_lossy().to_lowercase();

    // Check for RSC payloads (Next.js specific)
    if path_str.contains("rsc") || path_str.contains("flight") {
        return FileContext::Rsc;
    }

    match ext.as_str() {
        "html" | "htm" => FileContext::Html,
        "css" => FileContext::Css,
        "js" | "jsx" | "ts" | "tsx" | "mjs" => FileContext::JavaScript,
        _ => FileContext::JavaScript,
    }
}

/// Check if a class string appears to be dynamic
fn is_dynamic_class(class_str: &str) -> bool {
    class_str.contains("${")
        || class_str.contains(".concat(")
        || class_str.contains("` ")
        || class_str.contains(" `")
}

/// Parse a class string into individual classes, filtering excluded ones
fn parse_classes(class_str: &str, config: &Config) -> Vec<String> {
    class_str
        .split_whitespace()
        .filter(|c| !c.is_empty())
        .filter(|c| !config.is_excluded(c))
        .map(|c| c.to_string())
        .collect()
}

/// Normalize classes by sorting and joining
pub fn normalize_classes(classes: &[String]) -> String {
    let mut sorted = classes.to_vec();
    sorted.sort();
    sorted.dedup();
    sorted.join(" ")
}
