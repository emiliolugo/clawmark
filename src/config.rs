//! Optional `clawmark.toml` config file.
//!
//! If `clawmark.toml` exists in the current working directory it is parsed and
//! its values are used as defaults for every CLI subcommand. CLI flags always
//! take precedence; the config only fills in values that were not provided on
//! the command line.
//!
//! A missing file is fine. A malformed file is a hard error.
//!
//! Supported sections and keys:
//!
//! ```toml
//! [variants]
//! a = "variants/a.md"          # --a
//! b = "variants/b.md"          # --b
//! # label = "path"             # --variant label=path (repeatable)
//!
//! [run]
//! model = "sonnet"             # --model
//! model_a = "haiku"            # --model-a
//! model_b = "sonnet"           # --model-b
//! agent = "claude"             # --agent
//! agent_a = "claude"           # --agent-a
//! agent_b = "cursor"           # --agent-b
//! timeout_secs = 300           # --timeout-secs
//! out = "out"                  # --out
//! parallel = 1                 # --parallel
//!
//! [report]
//! out = "out"                  # --out
//! show_patches = false         # --show-patches
//! ```

use std::collections::HashMap;
use std::path::Path;
use std::{fs, path::PathBuf};

use crate::cli::{ReportArgs, RunArgs};

/// The filename clawmark looks for in the current working directory.
pub const CONFIG_FILE: &str = "clawmark.toml";

/// Parsed representation of `clawmark.toml`.
#[derive(Debug, Default)]
pub struct Config {
    pub variants: VariantsConfig,
    pub run: RunConfig,
    pub report: ReportConfig,
}

#[derive(Debug, Default)]
pub struct VariantsConfig {
    /// Value for `--a`.
    pub a: Option<PathBuf>,
    /// Value for `--b`.
    pub b: Option<PathBuf>,
    /// `label = "path"` entries that map to `--variant label=path`.
    pub extras: HashMap<String, String>,
}

#[derive(Debug, Default)]
pub struct RunConfig {
    pub model: Option<String>,
    pub model_a: Option<String>,
    pub model_b: Option<String>,
    pub agent: Option<String>,
    pub agent_a: Option<String>,
    pub agent_b: Option<String>,
    pub timeout_secs: Option<u64>,
    pub out: Option<PathBuf>,
    pub parallel: Option<u16>,
}

#[derive(Debug, Default)]
pub struct ReportConfig {
    pub out: Option<PathBuf>,
    pub show_patches: Option<bool>,
}

/// Load `clawmark.toml` from the given directory (normally the cwd).
///
/// Returns `Ok(None)` if the file does not exist, `Ok(Some(_))` if it was
/// parsed successfully, or `Err(_)` if the file exists but is malformed.
pub fn load(dir: &Path) -> Result<Option<Config>, String> {
    let path = dir.join(CONFIG_FILE);
    if !path.exists() {
        return Ok(None);
    }
    let text =
        fs::read_to_string(&path).map_err(|e| format!("failed to read {CONFIG_FILE}: {e}"))?;
    let table: toml::Table = text
        .parse()
        .map_err(|e| format!("{CONFIG_FILE} is invalid TOML: {e}"))?;
    parse_table(&table).map(Some)
}

fn parse_table(table: &toml::Table) -> Result<Config, String> {
    let mut config = Config::default();

    for (section, value) in table {
        match section.as_str() {
            "variants" => {
                let t = as_table(value, "variants")?;
                config.variants = parse_variants(t)?;
            }
            "run" => {
                let t = as_table(value, "run")?;
                config.run = parse_run(t)?;
            }
            "report" => {
                let t = as_table(value, "report")?;
                config.report = parse_report(t)?;
            }
            other => {
                return Err(format!(
                    "{CONFIG_FILE}: unknown section [{other}]; expected [variants], [run], or [report]"
                ));
            }
        }
    }

    Ok(config)
}

fn parse_variants(table: &toml::Table) -> Result<VariantsConfig, String> {
    let mut cfg = VariantsConfig::default();
    for (key, value) in table {
        match key.as_str() {
            "a" => cfg.a = Some(PathBuf::from(as_string(value, "[variants].a")?)),
            "b" => cfg.b = Some(PathBuf::from(as_string(value, "[variants].b")?)),
            label => {
                let path = as_string(value, &format!("[variants].{label}"))?;
                cfg.extras.insert(label.to_string(), path.to_string());
            }
        }
    }
    Ok(cfg)
}

fn parse_run(table: &toml::Table) -> Result<RunConfig, String> {
    let mut cfg = RunConfig::default();
    for (key, value) in table {
        match key.as_str() {
            "model" => cfg.model = Some(as_string(value, "[run].model")?.to_string()),
            "model_a" => cfg.model_a = Some(as_string(value, "[run].model_a")?.to_string()),
            "model_b" => cfg.model_b = Some(as_string(value, "[run].model_b")?.to_string()),
            "agent" => cfg.agent = Some(as_string(value, "[run].agent")?.to_string()),
            "agent_a" => cfg.agent_a = Some(as_string(value, "[run].agent_a")?.to_string()),
            "agent_b" => cfg.agent_b = Some(as_string(value, "[run].agent_b")?.to_string()),
            "timeout_secs" => cfg.timeout_secs = Some(as_u64(value, "[run].timeout_secs")?),
            "out" => cfg.out = Some(PathBuf::from(as_string(value, "[run].out")?)),
            "parallel" => cfg.parallel = Some(as_u16(value, "[run].parallel")?),
            other => {
                return Err(format!(
                    "{CONFIG_FILE}: unknown key [run].{other}; expected model, model_a, model_b, agent, agent_a, agent_b, timeout_secs, out, or parallel"
                ));
            }
        }
    }
    Ok(cfg)
}

fn parse_report(table: &toml::Table) -> Result<ReportConfig, String> {
    let mut cfg = ReportConfig::default();
    for (key, value) in table {
        match key.as_str() {
            "out" => cfg.out = Some(PathBuf::from(as_string(value, "[report].out")?)),
            "show_patches" => cfg.show_patches = Some(as_bool(value, "[report].show_patches")?),
            other => {
                return Err(format!(
                    "{CONFIG_FILE}: unknown key [report].{other}; expected out or show_patches"
                ));
            }
        }
    }
    Ok(cfg)
}

// --- TOML value extractors ---

fn as_table<'a>(value: &'a toml::Value, section: &str) -> Result<&'a toml::Table, String> {
    value
        .as_table()
        .ok_or_else(|| format!("{CONFIG_FILE}: [{section}] must be a table"))
}

fn as_string<'a>(value: &'a toml::Value, key: &str) -> Result<&'a str, String> {
    value
        .as_str()
        .ok_or_else(|| format!("{CONFIG_FILE}: {key} must be a string"))
}

fn as_u64(value: &toml::Value, key: &str) -> Result<u64, String> {
    value
        .as_integer()
        .and_then(|n| u64::try_from(n).ok())
        .ok_or_else(|| format!("{CONFIG_FILE}: {key} must be a non-negative integer"))
}

fn as_u16(value: &toml::Value, key: &str) -> Result<u16, String> {
    value
        .as_integer()
        .and_then(|n| u16::try_from(n).ok())
        .ok_or_else(|| format!("{CONFIG_FILE}: {key} must be a non-negative integer (0–65535)"))
}

fn as_bool(value: &toml::Value, key: &str) -> Result<bool, String> {
    value
        .as_bool()
        .ok_or_else(|| format!("{CONFIG_FILE}: {key} must be a boolean (true or false)"))
}

// --- Merge helpers ---

/// Apply config defaults to `RunArgs`. CLI-provided values take precedence;
/// config fills in anything left as `None`.
pub fn apply_run_defaults(args: &mut RunArgs, config: &Config) {
    let v = &config.variants;
    let r = &config.run;

    // --a / --b
    if args.a.is_none() {
        args.a.clone_from(&v.a);
    }
    if args.b.is_none() {
        args.b.clone_from(&v.b);
    }

    // Extra label=path variants from the [variants] section that are not "a"/"b".
    // These map to --variant label=path.  We only inject entries whose labels
    // are not already covered by an explicit --variant flag on the CLI.
    let existing_labels: std::collections::HashSet<String> = args
        .variants
        .iter()
        .filter_map(|s| s.split_once('=').map(|(l, _)| l.to_string()))
        .collect();
    for (label, path) in &v.extras {
        if !existing_labels.contains(label.as_str()) {
            args.variants.push(format!("{label}={path}"));
        }
    }

    // [run] scalars — only fill if the CLI left the field as None
    if args.model.is_none() {
        args.model.clone_from(&r.model);
    }
    if args.model_a.is_none() {
        args.model_a.clone_from(&r.model_a);
    }
    if args.model_b.is_none() {
        args.model_b.clone_from(&r.model_b);
    }
    if args.agent.is_none() {
        args.agent.clone_from(&r.agent);
    }
    if args.agent_a.is_none() {
        args.agent_a.clone_from(&r.agent_a);
    }
    if args.agent_b.is_none() {
        args.agent_b.clone_from(&r.agent_b);
    }
    if args.timeout_secs.is_none() {
        args.timeout_secs = r.timeout_secs;
    }
    if args.out.is_none() {
        args.out.clone_from(&r.out);
    }
    if args.parallel.is_none() {
        args.parallel = r.parallel;
    }
}

/// Apply config defaults to `ReportArgs`.
pub fn apply_report_defaults(args: &mut ReportArgs, config: &Config) {
    let r = &config.report;
    if args.out.is_none() {
        args.out.clone_from(&r.out);
    }
    // show_patches defaults to false from clap; only override if config says true
    // and CLI did not explicitly pass --show-patches.  Since we can't distinguish
    // "CLI passed false" from "clap default false", we apply the config value
    // only when it is Some(true) and the current value is false.
    if !args.show_patches {
        if let Some(sp) = r.show_patches {
            args.show_patches = sp;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write(dir: &Path, name: &str, contents: &str) {
        fs::write(dir.join(name), contents).expect("write test file");
    }

    // ---- load() ----

    #[test]
    fn absent_file_returns_none() {
        let dir = tempfile::tempdir().expect("tempdir");
        let result = load(dir.path()).expect("should not error on missing file");
        assert!(result.is_none());
    }

    #[test]
    fn malformed_toml_is_an_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(dir.path(), CONFIG_FILE, "not valid toml ][");
        let err = load(dir.path()).expect_err("should error on malformed TOML");
        assert!(err.contains("invalid TOML"), "unexpected error: {err}");
    }

    #[test]
    fn unknown_section_is_an_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(dir.path(), CONFIG_FILE, "[unknown]\nfoo = 1\n");
        let err = load(dir.path()).expect_err("should error on unknown section");
        assert!(err.contains("unknown section"), "unexpected error: {err}");
    }

    #[test]
    fn unknown_run_key_is_an_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(dir.path(), CONFIG_FILE, "[run]\nfoo_bar = 1\n");
        let err = load(dir.path()).expect_err("should error on unknown run key");
        assert!(err.contains("unknown key"), "unexpected error: {err}");
    }

    #[test]
    fn valid_variants_section_parsed() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            CONFIG_FILE,
            r#"
[variants]
a = "variants/a.md"
b = "variants/b.md"
gamma = "variants/c.md"
"#,
        );
        let cfg = load(dir.path()).expect("no error").expect("config present");
        assert_eq!(cfg.variants.a, Some(PathBuf::from("variants/a.md")));
        assert_eq!(cfg.variants.b, Some(PathBuf::from("variants/b.md")));
        assert_eq!(
            cfg.variants.extras.get("gamma"),
            Some(&"variants/c.md".to_string())
        );
    }

    #[test]
    fn valid_run_section_parsed() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            CONFIG_FILE,
            r#"
[run]
model = "sonnet"
model_a = "haiku"
model_b = "sonnet"
agent = "claude"
agent_a = "claude"
agent_b = "cursor"
timeout_secs = 300
out = "out"
parallel = 2
"#,
        );
        let cfg = load(dir.path()).expect("no error").expect("config present");
        let r = cfg.run;
        assert_eq!(r.model.as_deref(), Some("sonnet"));
        assert_eq!(r.model_a.as_deref(), Some("haiku"));
        assert_eq!(r.model_b.as_deref(), Some("sonnet"));
        assert_eq!(r.agent.as_deref(), Some("claude"));
        assert_eq!(r.agent_a.as_deref(), Some("claude"));
        assert_eq!(r.agent_b.as_deref(), Some("cursor"));
        assert_eq!(r.timeout_secs, Some(300));
        assert_eq!(r.out, Some(PathBuf::from("out")));
        assert_eq!(r.parallel, Some(2));
    }

    #[test]
    fn valid_report_section_parsed() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(
            dir.path(),
            CONFIG_FILE,
            r#"
[report]
out = "my-out"
show_patches = true
"#,
        );
        let cfg = load(dir.path()).expect("no error").expect("config present");
        let r = cfg.report;
        assert_eq!(r.out, Some(PathBuf::from("my-out")));
        assert_eq!(r.show_patches, Some(true));
    }

    // ---- apply_run_defaults() ----

    fn base_run_args() -> RunArgs {
        RunArgs {
            a: None,
            b: None,
            model: None,
            model_a: None,
            model_b: None,
            agent: None,
            agent_a: None,
            agent_b: None,
            variants: Vec::new(),
            variant_models: Vec::new(),
            variant_agents: Vec::new(),
            timeout_secs: None,
            out: None,
            parallel: None,
        }
    }

    #[test]
    fn config_only_values_applied_to_run_args() {
        let mut cfg = Config::default();
        cfg.variants.a = Some(PathBuf::from("variants/a.md"));
        cfg.variants.b = Some(PathBuf::from("variants/b.md"));
        cfg.run.model = Some("sonnet".to_string());
        cfg.run.timeout_secs = Some(300);
        cfg.run.out = Some(PathBuf::from("out"));
        cfg.run.parallel = Some(3);

        let mut args = base_run_args();
        apply_run_defaults(&mut args, &cfg);

        assert_eq!(args.a, Some(PathBuf::from("variants/a.md")));
        assert_eq!(args.b, Some(PathBuf::from("variants/b.md")));
        assert_eq!(args.model.as_deref(), Some("sonnet"));
        assert_eq!(args.timeout_secs, Some(300));
        assert_eq!(args.out, Some(PathBuf::from("out")));
        assert_eq!(args.parallel, Some(3));
    }

    #[test]
    fn cli_flags_override_config() {
        let mut cfg = Config::default();
        cfg.variants.a = Some(PathBuf::from("config/a.md"));
        cfg.variants.b = Some(PathBuf::from("config/b.md"));
        cfg.run.model = Some("haiku".to_string());
        cfg.run.timeout_secs = Some(60);
        cfg.run.out = Some(PathBuf::from("config-out"));

        let mut args = RunArgs {
            a: Some(PathBuf::from("cli/a.md")),
            b: Some(PathBuf::from("cli/b.md")),
            model: Some("sonnet".to_string()),
            timeout_secs: Some(300),
            out: Some(PathBuf::from("cli-out")),
            ..base_run_args()
        };
        apply_run_defaults(&mut args, &cfg);

        // CLI values must win
        assert_eq!(args.a, Some(PathBuf::from("cli/a.md")));
        assert_eq!(args.b, Some(PathBuf::from("cli/b.md")));
        assert_eq!(args.model.as_deref(), Some("sonnet"));
        assert_eq!(args.timeout_secs, Some(300));
        assert_eq!(args.out, Some(PathBuf::from("cli-out")));
    }

    #[test]
    fn extra_variant_labels_from_config_are_added() {
        let mut cfg = Config::default();
        cfg.variants
            .extras
            .insert("gamma".to_string(), "variants/c.md".to_string());

        let mut args = base_run_args();
        apply_run_defaults(&mut args, &cfg);

        assert!(
            args.variants.contains(&"gamma=variants/c.md".to_string()),
            "expected gamma variant to be injected"
        );
    }

    #[test]
    fn cli_variant_labels_not_overridden_by_config() {
        let mut cfg = Config::default();
        cfg.variants
            .extras
            .insert("gamma".to_string(), "config/c.md".to_string());

        let mut args = RunArgs {
            variants: vec!["gamma=cli/c.md".to_string()],
            ..base_run_args()
        };
        apply_run_defaults(&mut args, &cfg);

        // Should still have the CLI version, not a duplicate
        let gamma_entries: Vec<_> = args
            .variants
            .iter()
            .filter(|s| s.starts_with("gamma="))
            .collect();
        assert_eq!(gamma_entries.len(), 1);
        assert_eq!(gamma_entries[0], "gamma=cli/c.md");
    }

    // ---- apply_report_defaults() ----

    fn base_report_args() -> ReportArgs {
        ReportArgs {
            out: None,
            show_patches: false,
        }
    }

    #[test]
    fn config_only_values_applied_to_report_args() {
        let mut cfg = Config::default();
        cfg.report.out = Some(PathBuf::from("out"));
        cfg.report.show_patches = Some(true);

        let mut args = base_report_args();
        apply_report_defaults(&mut args, &cfg);

        assert_eq!(args.out, Some(PathBuf::from("out")));
        assert!(args.show_patches);
    }

    #[test]
    fn cli_report_flags_override_config() {
        let mut cfg = Config::default();
        cfg.report.out = Some(PathBuf::from("config-out"));
        cfg.report.show_patches = Some(false);

        let mut args = ReportArgs {
            out: Some(PathBuf::from("cli-out")),
            show_patches: true,
        };
        apply_report_defaults(&mut args, &cfg);

        assert_eq!(args.out, Some(PathBuf::from("cli-out")));
        assert!(args.show_patches);
    }
}
