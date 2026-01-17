use anyhow::{Context, Result};
use lazy_static::lazy_static;
use regex::Regex;
use std::collections::HashMap;
use std::path::Path;
use walkdir::WalkDir;

use crate::config::Config;
use crate::pattern::ClassMapping;

lazy_static! {
    /// Map of common Tailwind utilities to their CSS declarations
    static ref TAILWIND_UTILS: HashMap<&'static str, &'static str> = {
        let mut m = HashMap::new();

        // Display
        m.insert("flex", "display: flex");
        m.insert("inline-flex", "display: inline-flex");
        m.insert("grid", "display: grid");
        m.insert("inline-grid", "display: inline-grid");
        m.insert("block", "display: block");
        m.insert("inline-block", "display: inline-block");
        m.insert("inline", "display: inline");
        m.insert("hidden", "display: none");

        // Flex direction
        m.insert("flex-row", "flex-direction: row");
        m.insert("flex-row-reverse", "flex-direction: row-reverse");
        m.insert("flex-col", "flex-direction: column");
        m.insert("flex-col-reverse", "flex-direction: column-reverse");

        // Flex wrap
        m.insert("flex-wrap", "flex-wrap: wrap");
        m.insert("flex-wrap-reverse", "flex-wrap: wrap-reverse");
        m.insert("flex-nowrap", "flex-wrap: nowrap");

        // Flex grow/shrink
        m.insert("flex-1", "flex: 1 1 0%");
        m.insert("flex-auto", "flex: 1 1 auto");
        m.insert("flex-initial", "flex: 0 1 auto");
        m.insert("flex-none", "flex: none");
        m.insert("grow", "flex-grow: 1");
        m.insert("grow-0", "flex-grow: 0");
        m.insert("shrink", "flex-shrink: 1");
        m.insert("shrink-0", "flex-shrink: 0");

        // Justify content
        m.insert("justify-start", "justify-content: flex-start");
        m.insert("justify-end", "justify-content: flex-end");
        m.insert("justify-center", "justify-content: center");
        m.insert("justify-between", "justify-content: space-between");
        m.insert("justify-around", "justify-content: space-around");
        m.insert("justify-evenly", "justify-content: space-evenly");

        // Align items
        m.insert("items-start", "align-items: flex-start");
        m.insert("items-end", "align-items: flex-end");
        m.insert("items-center", "align-items: center");
        m.insert("items-baseline", "align-items: baseline");
        m.insert("items-stretch", "align-items: stretch");

        // Align self
        m.insert("self-auto", "align-self: auto");
        m.insert("self-start", "align-self: flex-start");
        m.insert("self-end", "align-self: flex-end");
        m.insert("self-center", "align-self: center");
        m.insert("self-stretch", "align-self: stretch");

        // Gap
        m.insert("gap-0", "gap: 0px");
        m.insert("gap-1", "gap: 0.25rem");
        m.insert("gap-2", "gap: 0.5rem");
        m.insert("gap-3", "gap: 0.75rem");
        m.insert("gap-4", "gap: 1rem");
        m.insert("gap-5", "gap: 1.25rem");
        m.insert("gap-6", "gap: 1.5rem");
        m.insert("gap-8", "gap: 2rem");
        m.insert("gap-10", "gap: 2.5rem");
        m.insert("gap-12", "gap: 3rem");

        // Width
        m.insert("w-full", "width: 100%");
        m.insert("w-auto", "width: auto");
        m.insert("w-screen", "width: 100vw");
        m.insert("w-fit", "width: fit-content");
        m.insert("w-min", "width: min-content");
        m.insert("w-max", "width: max-content");

        // Height
        m.insert("h-full", "height: 100%");
        m.insert("h-auto", "height: auto");
        m.insert("h-screen", "height: 100vh");
        m.insert("h-fit", "height: fit-content");
        m.insert("h-min", "height: min-content");
        m.insert("h-max", "height: max-content");

        // Position
        m.insert("relative", "position: relative");
        m.insert("absolute", "position: absolute");
        m.insert("fixed", "position: fixed");
        m.insert("sticky", "position: sticky");
        m.insert("static", "position: static");

        // Inset
        m.insert("inset-0", "inset: 0px");
        m.insert("top-0", "top: 0px");
        m.insert("right-0", "right: 0px");
        m.insert("bottom-0", "bottom: 0px");
        m.insert("left-0", "left: 0px");

        // Z-index
        m.insert("z-0", "z-index: 0");
        m.insert("z-10", "z-index: 10");
        m.insert("z-20", "z-index: 20");
        m.insert("z-30", "z-index: 30");
        m.insert("z-40", "z-index: 40");
        m.insert("z-50", "z-index: 50");
        m.insert("z-auto", "z-index: auto");

        // Overflow
        m.insert("overflow-auto", "overflow: auto");
        m.insert("overflow-hidden", "overflow: hidden");
        m.insert("overflow-visible", "overflow: visible");
        m.insert("overflow-scroll", "overflow: scroll");
        m.insert("overflow-x-auto", "overflow-x: auto");
        m.insert("overflow-y-auto", "overflow-y: auto");
        m.insert("overflow-x-hidden", "overflow-x: hidden");
        m.insert("overflow-y-hidden", "overflow-y: hidden");

        // Padding (common values)
        m.insert("p-0", "padding: 0px");
        m.insert("p-1", "padding: 0.25rem");
        m.insert("p-2", "padding: 0.5rem");
        m.insert("p-3", "padding: 0.75rem");
        m.insert("p-4", "padding: 1rem");
        m.insert("p-5", "padding: 1.25rem");
        m.insert("p-6", "padding: 1.5rem");
        m.insert("p-8", "padding: 2rem");
        m.insert("px-0", "padding-left: 0px; padding-right: 0px");
        m.insert("px-1", "padding-left: 0.25rem; padding-right: 0.25rem");
        m.insert("px-2", "padding-left: 0.5rem; padding-right: 0.5rem");
        m.insert("px-3", "padding-left: 0.75rem; padding-right: 0.75rem");
        m.insert("px-4", "padding-left: 1rem; padding-right: 1rem");
        m.insert("px-5", "padding-left: 1.25rem; padding-right: 1.25rem");
        m.insert("px-6", "padding-left: 1.5rem; padding-right: 1.5rem");
        m.insert("py-0", "padding-top: 0px; padding-bottom: 0px");
        m.insert("py-1", "padding-top: 0.25rem; padding-bottom: 0.25rem");
        m.insert("py-2", "padding-top: 0.5rem; padding-bottom: 0.5rem");
        m.insert("py-3", "padding-top: 0.75rem; padding-bottom: 0.75rem");
        m.insert("py-4", "padding-top: 1rem; padding-bottom: 1rem");
        m.insert("py-5", "padding-top: 1.25rem; padding-bottom: 1.25rem");
        m.insert("py-6", "padding-top: 1.5rem; padding-bottom: 1.5rem");

        // Margin (common values)
        m.insert("m-0", "margin: 0px");
        m.insert("m-1", "margin: 0.25rem");
        m.insert("m-2", "margin: 0.5rem");
        m.insert("m-3", "margin: 0.75rem");
        m.insert("m-4", "margin: 1rem");
        m.insert("m-auto", "margin: auto");
        m.insert("mx-auto", "margin-left: auto; margin-right: auto");

        // Text
        m.insert("text-left", "text-align: left");
        m.insert("text-center", "text-align: center");
        m.insert("text-right", "text-align: right");
        m.insert("text-justify", "text-align: justify");

        // Font size
        m.insert("text-xs", "font-size: 0.75rem; line-height: 1rem");
        m.insert("text-sm", "font-size: 0.875rem; line-height: 1.25rem");
        m.insert("text-base", "font-size: 1rem; line-height: 1.5rem");
        m.insert("text-lg", "font-size: 1.125rem; line-height: 1.75rem");
        m.insert("text-xl", "font-size: 1.25rem; line-height: 1.75rem");
        m.insert("text-2xl", "font-size: 1.5rem; line-height: 2rem");
        m.insert("text-3xl", "font-size: 1.875rem; line-height: 2.25rem");

        // Font weight
        m.insert("font-thin", "font-weight: 100");
        m.insert("font-light", "font-weight: 300");
        m.insert("font-normal", "font-weight: 400");
        m.insert("font-medium", "font-weight: 500");
        m.insert("font-semibold", "font-weight: 600");
        m.insert("font-bold", "font-weight: 700");
        m.insert("font-extrabold", "font-weight: 800");

        // Border radius
        m.insert("rounded", "border-radius: 0.25rem");
        m.insert("rounded-none", "border-radius: 0px");
        m.insert("rounded-sm", "border-radius: 0.125rem");
        m.insert("rounded-md", "border-radius: 0.375rem");
        m.insert("rounded-lg", "border-radius: 0.5rem");
        m.insert("rounded-xl", "border-radius: 0.75rem");
        m.insert("rounded-2xl", "border-radius: 1rem");
        m.insert("rounded-full", "border-radius: 9999px");

        // Cursor
        m.insert("cursor-pointer", "cursor: pointer");
        m.insert("cursor-default", "cursor: default");
        m.insert("cursor-not-allowed", "cursor: not-allowed");

        // Pointer events
        m.insert("pointer-events-none", "pointer-events: none");
        m.insert("pointer-events-auto", "pointer-events: auto");

        // User select
        m.insert("select-none", "user-select: none");
        m.insert("select-text", "user-select: text");
        m.insert("select-all", "user-select: all");
        m.insert("select-auto", "user-select: auto");

        // Opacity
        m.insert("opacity-0", "opacity: 0");
        m.insert("opacity-50", "opacity: 0.5");
        m.insert("opacity-75", "opacity: 0.75");
        m.insert("opacity-100", "opacity: 1");

        // Transition
        m.insert("transition", "transition-property: color, background-color, border-color, text-decoration-color, fill, stroke, opacity, box-shadow, transform, filter, backdrop-filter; transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1); transition-duration: 150ms");
        m.insert("transition-all", "transition-property: all; transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1); transition-duration: 150ms");
        m.insert("transition-none", "transition-property: none");

        // Duration
        m.insert("duration-75", "transition-duration: 75ms");
        m.insert("duration-100", "transition-duration: 100ms");
        m.insert("duration-150", "transition-duration: 150ms");
        m.insert("duration-200", "transition-duration: 200ms");
        m.insert("duration-300", "transition-duration: 300ms");
        m.insert("duration-500", "transition-duration: 500ms");

        // Border
        m.insert("border", "border-width: 1px");
        m.insert("border-0", "border-width: 0px");
        m.insert("border-2", "border-width: 2px");
        m.insert("border-4", "border-width: 4px");
        m.insert("border-solid", "border-style: solid");
        m.insert("border-dashed", "border-style: dashed");
        m.insert("border-dotted", "border-style: dotted");
        m.insert("border-none", "border-style: none");

        // Shadow
        m.insert("shadow", "box-shadow: 0 1px 3px 0 rgb(0 0 0 / 0.1), 0 1px 2px -1px rgb(0 0 0 / 0.1)");
        m.insert("shadow-sm", "box-shadow: 0 1px 2px 0 rgb(0 0 0 / 0.05)");
        m.insert("shadow-md", "box-shadow: 0 4px 6px -1px rgb(0 0 0 / 0.1), 0 2px 4px -2px rgb(0 0 0 / 0.1)");
        m.insert("shadow-lg", "box-shadow: 0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1)");
        m.insert("shadow-xl", "box-shadow: 0 20px 25px -5px rgb(0 0 0 / 0.1), 0 8px 10px -6px rgb(0 0 0 / 0.1)");
        m.insert("shadow-none", "box-shadow: 0 0 #0000");

        // Whitespace
        m.insert("whitespace-normal", "white-space: normal");
        m.insert("whitespace-nowrap", "white-space: nowrap");
        m.insert("whitespace-pre", "white-space: pre");
        m.insert("whitespace-pre-wrap", "white-space: pre-wrap");

        // Text overflow
        m.insert("truncate", "overflow: hidden; text-overflow: ellipsis; white-space: nowrap");
        m.insert("text-ellipsis", "text-overflow: ellipsis");
        m.insert("text-clip", "text-overflow: clip");

        // Line clamp
        m.insert("line-clamp-1", "overflow: hidden; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 1");
        m.insert("line-clamp-2", "overflow: hidden; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2");
        m.insert("line-clamp-3", "overflow: hidden; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3");

        // Visibility
        m.insert("visible", "visibility: visible");
        m.insert("invisible", "visibility: hidden");

        // Outline
        m.insert("outline-none", "outline: 2px solid transparent; outline-offset: 2px");
        m.insert("outline", "outline-style: solid");

        // Ring (focus ring)
        m.insert("ring", "box-shadow: var(--tw-ring-offset-shadow, 0 0 #0000), var(--tw-ring-shadow, 0 0 #0000), var(--tw-shadow, 0 0 #0000)");
        m.insert("ring-0", "box-shadow: var(--tw-ring-offset-shadow, 0 0 #0000), var(--tw-ring-shadow, 0 0 #0000), var(--tw-shadow, 0 0 #0000)");

        // Backdrop blur (used in glassmorphism)
        m.insert("backdrop-blur", "backdrop-filter: blur(8px)");
        m.insert("backdrop-blur-sm", "backdrop-filter: blur(4px)");
        m.insert("backdrop-blur-md", "backdrop-filter: blur(12px)");
        m.insert("backdrop-blur-lg", "backdrop-filter: blur(16px)");

        m
    };

    // Regex for parsing arbitrary values like p-[1.5rem], text-[#ff0000], etc.
    static ref RE_ARBITRARY: Regex = Regex::new(r"^([a-z-]+)-\[(.+)\]$").unwrap();
}

/// Generate CSS rules for the consolidated class mappings
pub fn generate_css(mappings: &[ClassMapping]) -> String {
    let mut css = String::new();

    css.push_str("/* Generated by gust - https://github.com/YOUR_USERNAME/gust */\n\n");

    for mapping in mappings {
        let declarations = generate_declarations(&mapping.classes);

        if !declarations.is_empty() {
            css.push_str(&format!(".{} {{\n", mapping.consolidated));
            for decl in declarations {
                css.push_str(&format!("  {};\n", decl));
            }
            css.push_str("}\n\n");
        }
    }

    css
}

/// Generate CSS declarations for a list of Tailwind classes
fn generate_declarations(classes: &[String]) -> Vec<String> {
    let mut declarations = Vec::new();

    for class in classes {
        // Skip responsive/state prefixes for now (we consolidate the base classes)
        let base_class = strip_prefix(class);

        if let Some(decl) = TAILWIND_UTILS.get(base_class.as_str()) {
            // Split compound declarations (e.g., "padding-left: 0.5rem; padding-right: 0.5rem")
            for d in decl.split(';') {
                let d = d.trim();
                if !d.is_empty() {
                    declarations.push(d.to_string());
                }
            }
        } else if let Some(caps) = RE_ARBITRARY.captures(&base_class) {
            // Handle arbitrary values like p-[1.5rem]
            if let (Some(prop), Some(value)) = (caps.get(1), caps.get(2)) {
                if let Some(decl) = arbitrary_to_css(prop.as_str(), value.as_str()) {
                    declarations.push(decl);
                }
            }
        }
        // For unrecognized classes, we'll need to extract from actual CSS later
    }

    declarations
}

/// Strip responsive/state prefixes from a class (md:flex -> flex)
fn strip_prefix(class: &str) -> String {
    // Common prefixes to strip
    let prefixes = [
        "sm:", "md:", "lg:", "xl:", "2xl:", "hover:", "focus:", "active:", "disabled:", "group-hover:",
        "dark:", "first:", "last:", "odd:", "even:", "focus-within:", "focus-visible:",
    ];

    let mut result = class.to_string();
    for prefix in prefixes {
        if result.starts_with(prefix) {
            result = result[prefix.len()..].to_string();
        }
    }
    result
}

/// Convert arbitrary value classes to CSS
fn arbitrary_to_css(prop: &str, value: &str) -> Option<String> {
    let css_prop = match prop {
        "p" => "padding",
        "px" => return Some(format!("padding-left: {}; padding-right: {}", value, value)),
        "py" => return Some(format!("padding-top: {}; padding-bottom: {}", value, value)),
        "pt" => "padding-top",
        "pr" => "padding-right",
        "pb" => "padding-bottom",
        "pl" => "padding-left",
        "m" => "margin",
        "mx" => return Some(format!("margin-left: {}; margin-right: {}", value, value)),
        "my" => return Some(format!("margin-top: {}; margin-bottom: {}", value, value)),
        "mt" => "margin-top",
        "mr" => "margin-right",
        "mb" => "margin-bottom",
        "ml" => "margin-left",
        "w" => "width",
        "h" => "height",
        "min-w" => "min-width",
        "min-h" => "min-height",
        "max-w" => "max-width",
        "max-h" => "max-height",
        "gap" => "gap",
        "text" => "font-size",
        "leading" => "line-height",
        "tracking" => "letter-spacing",
        "rounded" => "border-radius",
        "top" => "top",
        "right" => "right",
        "bottom" => "bottom",
        "left" => "left",
        "inset" => "inset",
        "z" => "z-index",
        "opacity" => "opacity",
        "bg" => "background-color",
        "border" => "border-color",
        _ => return None,
    };

    Some(format!("{}: {}", css_prop, value))
}

/// Find the main CSS file in the build directory and inject the consolidated styles
pub fn inject_css(config: &Config, css: &str) -> Result<()> {
    let build_path = Path::new(&config.build_dir);

    // Find the largest CSS file (likely the main stylesheet)
    let css_files: Vec<_> = WalkDir::new(build_path)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.path()
                .extension()
                .is_some_and(|ext| ext == "css")
        })
        .collect();

    if css_files.is_empty() {
        anyhow::bail!("No CSS files found in build directory");
    }

    // Find the largest CSS file
    let main_css = css_files
        .iter()
        .max_by_key(|e| e.metadata().map(|m| m.len()).unwrap_or(0))
        .expect("No CSS files found");

    let css_path = main_css.path();
    let existing_css = std::fs::read_to_string(css_path)
        .with_context(|| format!("Failed to read {}", css_path.display()))?;

    // Append our consolidated CSS
    let new_css = format!("{}\n\n{}", existing_css, css);

    std::fs::write(css_path, new_css)
        .with_context(|| format!("Failed to write {}", css_path.display()))?;

    Ok(())
}
