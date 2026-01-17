use anyhow::Result;
use clap::{Parser, Subcommand};
use colored::Colorize;
use console::style;
use indicatif::{ProgressBar, ProgressStyle};
use std::time::Instant;

mod config;
mod css;
mod error;
mod pattern;
mod scanner;
mod transformer;

use config::Config;

const LOGO: &str = r#"
   ▄████  █    ██   ██████ ▄▄▄█████▓
  ██▒ ▀█▒ ██  ▓██▒▒██    ▒ ▓  ██▒ ▓▒
 ▒██░▄▄▄░▓██  ▒██░░ ▓██▄   ▒ ▓██░ ▒░
 ░▓█  ██▓▓▓█  ░██░  ▒   ██▒░ ▓██▓ ░
 ░▒▓███▀▒▒▒█████▓ ▒██████▒▒  ▒██▒ ░
  ░▒   ▒ ░▒▓▒ ▒ ▒ ▒ ▒▓▒ ▒ ░  ▒ ░░
   ░   ░ ░░▒░ ░ ░ ░ ░▒  ░ ░    ░
 ░ ░   ░  ░░░ ░ ░ ░  ░  ░    ░
       ░    ░           ░
"#;

#[derive(Parser)]
#[command(name = "gust")]
#[command(author, version, about = "A blazing-fast CSS class optimizer for Tailwind + Next.js")]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Enable verbose output
    #[arg(short, long, global = true)]
    verbose: bool,

    /// Enable debug output
    #[arg(long, global = true)]
    debug: bool,

    /// Suppress banner
    #[arg(long, global = true)]
    quiet: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Analyze build output and show potential savings (dry-run)
    Analyze {
        /// Build directory to analyze (default: .next)
        #[arg(short, long, default_value = ".next")]
        dir: String,

        /// Minimum occurrences for a pattern to be consolidated
        #[arg(long, default_value = "2")]
        min_occurrences: usize,

        /// Minimum number of classes in a pattern
        #[arg(long, default_value = "2")]
        min_classes: usize,

        /// Enable SSR-safe mode (only consolidate patterns in both server and client)
        #[arg(long)]
        ssr: bool,

        /// Output results as JSON
        #[arg(long)]
        json: bool,
    },

    /// Optimize build output by consolidating class patterns
    Optimize {
        /// Build directory to optimize (default: .next)
        #[arg(short, long, default_value = ".next")]
        dir: String,

        /// Minimum occurrences for a pattern to be consolidated
        #[arg(long, default_value = "2")]
        min_occurrences: usize,

        /// Minimum number of classes in a pattern
        #[arg(long, default_value = "2")]
        min_classes: usize,

        /// Enable SSR-safe mode (only consolidate patterns in both server and client)
        #[arg(long)]
        ssr: bool,

        /// Dry run - show what would be changed without modifying files
        #[arg(long)]
        dry_run: bool,

        /// Create backup of files before modifying
        #[arg(long)]
        backup: bool,

        /// Class name prefix (default: g-)
        #[arg(long, default_value = "g-")]
        prefix: String,
    },

    /// Show version and system info
    Info,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Analyze {
            dir,
            min_occurrences,
            min_classes,
            ssr,
            json,
        } => {
            let config = Config {
                build_dir: dir,
                min_occurrences,
                min_classes,
                ssr,
                ..Default::default()
            };
            run_analyze(config, json, !cli.quiet)?;
        }

        Commands::Optimize {
            dir,
            min_occurrences,
            min_classes,
            ssr,
            dry_run,
            backup,
            prefix,
        } => {
            let config = Config {
                build_dir: dir,
                min_occurrences,
                min_classes,
                ssr,
                dry_run,
                backup,
                prefix,
                ..Default::default()
            };
            run_optimize(config, !cli.quiet)?;
        }

        Commands::Info => {
            print_info();
        }
    }

    Ok(())
}

fn create_spinner(msg: &str) -> ProgressBar {
    let spinner = ProgressBar::new_spinner();
    spinner.set_style(
        ProgressStyle::with_template("{spinner:.cyan} {msg}")
            .unwrap()
            .tick_strings(&["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"]),
    );
    spinner.set_message(msg.to_string());
    spinner.enable_steady_tick(std::time::Duration::from_millis(80));
    spinner
}

fn run_analyze(config: Config, json_output: bool, show_banner: bool) -> Result<()> {
    if show_banner && !json_output {
        print_banner();
    }

    let start = Instant::now();

    // Scan phase
    let spinner = create_spinner("Scanning build directory...");
    let scan_result = scanner::scan_build_dir(&config)?;
    spinner.finish_and_clear();

    println!(
        "  {} Scanned {} files",
        "✓".green(),
        style(scan_result.scanned_files.len()).cyan()
    );

    // Detect phase
    let spinner = create_spinner("Detecting class patterns...");
    let patterns = pattern::detect_patterns(&scan_result, &config);
    spinner.finish_and_clear();

    println!(
        "  {} Found {} consolidatable patterns",
        "✓".green(),
        style(patterns.len()).cyan()
    );

    // Calculate stats
    let stats = pattern::calculate_stats(&patterns, &config);
    let duration = start.elapsed();

    if json_output {
        println!("{}", serde_json::to_string_pretty(&stats)?);
    } else {
        print_analysis_results(&patterns, &stats, duration);
    }

    Ok(())
}

fn run_optimize(config: Config, show_banner: bool) -> Result<()> {
    if show_banner {
        print_banner();
    }

    let start = Instant::now();
    let is_dry_run = config.dry_run;

    // Scan phase
    let spinner = create_spinner("Scanning build directory...");
    let scan_result = scanner::scan_build_dir(&config)?;
    spinner.finish_and_clear();

    println!(
        "  {} Scanned {} files",
        "✓".green(),
        style(scan_result.scanned_files.len()).cyan()
    );

    // Detect phase
    let spinner = create_spinner("Detecting class patterns...");
    let patterns = pattern::detect_patterns(&scan_result, &config);
    spinner.finish_and_clear();

    if patterns.is_empty() {
        println!();
        println!(
            "  {} No patterns found to consolidate.",
            "!".yellow()
        );
        println!(
            "    {}",
            "Try lowering --min-occurrences or --min-classes".dimmed()
        );
        println!();
        return Ok(());
    }

    println!(
        "  {} Found {} consolidatable patterns",
        "✓".green(),
        style(patterns.len()).cyan()
    );

    // Create mappings
    let mappings = pattern::create_mappings(&patterns, &config);

    // Generate CSS
    let spinner = create_spinner("Generating consolidated CSS...");
    let css = css::generate_css(&mappings);
    spinner.finish_and_clear();

    println!(
        "  {} Generated {} CSS rules",
        "✓".green(),
        style(mappings.len()).cyan()
    );

    // Transform files
    let action = if is_dry_run { "Analyzing" } else { "Transforming" };
    let spinner = create_spinner(&format!("{} files...", action));
    let transform_result = transformer::transform_files(&scan_result, &mappings, &config)?;
    spinner.finish_and_clear();

    let verb = if is_dry_run { "would modify" } else { "modified" };
    println!(
        "  {} {} {} files ({} replacements)",
        "✓".green(),
        style(transform_result.files_modified).cyan(),
        verb,
        style(transform_result.replacements_made).cyan()
    );

    // Inject CSS
    if !is_dry_run {
        let spinner = create_spinner("Injecting CSS into stylesheet...");
        css::inject_css(&config, &css)?;
        spinner.finish_and_clear();

        println!("  {} Injected CSS into main stylesheet", "✓".green());
    }

    let duration = start.elapsed();
    print_optimize_results(&transform_result, &mappings, &config, duration);

    Ok(())
}

fn print_banner() {
    println!("{}", LOGO.cyan());
    println!(
        "  {} {}\n",
        "v0.1.0".dimmed(),
        "· blazing-fast CSS class optimizer".dimmed()
    );
}

fn print_analysis_results(
    patterns: &[pattern::ConsolidatablePattern],
    stats: &pattern::Stats,
    duration: std::time::Duration,
) {
    println!();
    println!("  ┌─────────────────────────────────────────────────────┐");
    println!("  │                  {} {}                   │", "Analysis Results".bold(), "".dimmed());
    println!("  └─────────────────────────────────────────────────────┘");
    println!();

    // Summary stats
    println!(
        "    {} {}",
        "Patterns found:".dimmed(),
        style(patterns.len()).green().bold()
    );
    println!(
        "    {} {}",
        "Total occurrences:".dimmed(),
        style(stats.total_occurrences).cyan()
    );
    println!();

    // Savings breakdown
    println!("    ┌────────────────────────────────┐");
    println!(
        "    │  {} {:>12}  │",
        "Estimated savings:".dimmed(),
        format!("{:.2} KB", stats.estimated_savings_bytes as f64 / 1024.0)
            .green()
            .bold()
    );
    println!(
        "    │  {} {:>12}  │",
        "CSS overhead:     ".dimmed(),
        format!("-{:.2} KB", stats.css_overhead_bytes as f64 / 1024.0).yellow()
    );
    println!("    ├────────────────────────────────┤");

    let net = stats.net_savings_bytes as f64 / 1024.0;
    let net_display = if net >= 0.0 {
        format!("{:.2} KB", net).green().bold()
    } else {
        format!("{:.2} KB", net).red().bold()
    };
    println!(
        "    │  {} {:>12}  │",
        "Net savings:      ".dimmed(),
        net_display
    );
    println!("    └────────────────────────────────┘");
    println!();

    // Top patterns
    if !patterns.is_empty() {
        println!("    {} ", "Top patterns:".dimmed());
        println!();
        for (i, p) in patterns.iter().take(5).enumerate() {
            let rank = format!("{}.", i + 1).dimmed();
            let count = format!("{}×", p.occurrences).cyan();
            let classes = truncate_classes(&p.classes_display(), 42);
            println!("      {} {} {}", rank, count, classes.white());
        }

        if patterns.len() > 5 {
            println!(
                "      {} {} more patterns...",
                "".dimmed(),
                style(patterns.len() - 5).dim()
            );
        }
    }

    println!();
    println!(
        "    {} in {:.2?}",
        "Completed".green(),
        duration
    );
    println!();
    println!(
        "    Run {} to apply optimizations",
        "gust optimize".cyan().bold()
    );
    println!();
}

fn print_optimize_results(
    result: &transformer::TransformResult,
    mappings: &[pattern::ClassMapping],
    config: &Config,
    duration: std::time::Duration,
) {
    let title = if config.dry_run {
        "Optimization Preview (dry-run)"
    } else {
        "Optimization Complete"
    };

    println!();
    println!("  ┌─────────────────────────────────────────────────────┐");
    println!("  │                {}                │", title.bold());
    println!("  └─────────────────────────────────────────────────────┘");
    println!();

    // Summary
    println!(
        "    {} {}",
        "Patterns consolidated:".dimmed(),
        style(mappings.len()).green().bold()
    );
    println!(
        "    {} {}",
        "Files modified:".dimmed(),
        style(result.files_modified).cyan()
    );
    println!(
        "    {} {}",
        "Total replacements:".dimmed(),
        style(result.replacements_made).cyan()
    );
    println!();

    // Size impact
    let bytes_saved = result.bytes_saved as f64 / 1024.0;
    let css_added = result.css_bytes_added as f64 / 1024.0;
    let net = bytes_saved - css_added;

    println!("    ┌────────────────────────────────┐");
    println!(
        "    │  {} {:>12}  │",
        "HTML/JS reduced:  ".dimmed(),
        format!("-{:.2} KB", bytes_saved).green().bold()
    );
    println!(
        "    │  {} {:>12}  │",
        "CSS added:        ".dimmed(),
        format!("+{:.2} KB", css_added).yellow()
    );
    println!("    ├────────────────────────────────┤");

    let net_display = if net >= 0.0 {
        format!("-{:.2} KB", net).green().bold()
    } else {
        format!("+{:.2} KB", net.abs()).red().bold()
    };
    println!(
        "    │  {} {:>12}  │",
        "Net change:       ".dimmed(),
        net_display
    );
    println!("    └────────────────────────────────┘");
    println!();

    // Sample mappings
    if !mappings.is_empty() && !config.dry_run {
        println!("    {} ", "Sample mappings:".dimmed());
        println!();
        for m in mappings.iter().take(3) {
            println!(
                "      {} {} {}",
                m.consolidated.cyan().bold(),
                "←".dimmed(),
                truncate_classes(&m.classes.join(" "), 38).white()
            );
        }
        if mappings.len() > 3 {
            println!(
                "      {} {} more...",
                "".dimmed(),
                style(mappings.len() - 3).dim()
            );
        }
    }

    println!();
    println!(
        "    {} {} in {:.2?}",
        "✨".to_string(),
        if config.dry_run { "Analysis complete" } else { "Done" }.green(),
        duration
    );

    if config.dry_run {
        println!();
        println!(
            "    Run {} to apply changes",
            "gust optimize".cyan().bold()
        );
    }

    println!();
}

fn print_info() {
    print_banner();

    println!("    {} {}", "Version:".dimmed(), env!("CARGO_PKG_VERSION"));
    println!("    {} {}", "License:".dimmed(), "MIT");
    println!("    {} {}", "Repo:".dimmed(), env!("CARGO_PKG_REPOSITORY"));
    println!();
    println!(
        "    {}",
        "A blazing-fast CSS class optimizer for Tailwind + Next.js".dimmed()
    );
    println!();
}

fn truncate_classes(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        s.to_string()
    } else {
        format!("{}…", &s[..max_len - 1])
    }
}
