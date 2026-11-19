//! Local development environment diagnostics (`just doctor`).
//!
//! Missing required tools fail the command. Version drift from the pinned
//! versions is reported as a warning: CI always uses the pinned versions.

use std::fmt;
use std::path::Path;
use std::process::Command;

use crate::version::{find_version, major};

/// Cargo-installable tools that `just bootstrap` installs. Versions come from
/// the Justfile (`crate@version` arguments), which is the single source.
struct Tool {
    krate: &'static str,
    program: &'static str,
    args: &'static [&'static str],
    required: bool,
    needed_for: &'static str,
}

const KNOWN_TOOLS: &[Tool] = &[
    Tool {
        krate: "just",
        program: "just",
        args: &["--version"],
        required: true,
        needed_for: "every recipe",
    },
    Tool {
        krate: "cargo-nextest",
        program: "cargo",
        args: &["nextest", "--version"],
        required: true,
        needed_for: "just test",
    },
    Tool {
        krate: "cargo-llvm-cov",
        program: "cargo",
        args: &["llvm-cov", "--version"],
        required: false,
        needed_for: "just coverage",
    },
    Tool {
        krate: "cargo-deny",
        program: "cargo",
        args: &["deny", "--version"],
        required: false,
        needed_for: "just security",
    },
    Tool {
        krate: "cargo-audit",
        program: "cargo",
        args: &["audit", "--version"],
        required: false,
        needed_for: "just security",
    },
    Tool {
        krate: "zizmor",
        program: "zizmor",
        args: &["--version"],
        required: false,
        needed_for: "just security",
    },
    Tool {
        krate: "wasm-bindgen-cli",
        program: "wasm-bindgen",
        args: &["--version"],
        required: false,
        needed_for: "just wasm",
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    Ok,
    Warn,
    Fail,
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Ok => "[ ok ]",
            Self::Warn => "[warn]",
            Self::Fail => "[FAIL]",
        })
    }
}

struct Check {
    label: String,
    status: Status,
    detail: String,
}

/// Runs every check, prints a report and fails if a required tool is missing.
pub(crate) fn run(root: &Path, tool_specs: &[String]) -> Result<(), String> {
    let mut checks = vec![check_rust(root), check_wasm_target(root)];

    for spec in tool_specs {
        let (krate, version) = parse_spec(spec)?;
        let tool = KNOWN_TOOLS
            .iter()
            .find(|t| t.krate == krate)
            .ok_or_else(|| format!("doctor does not know how to check `{krate}`"))?;
        checks.push(check_tool(root, tool, version));
    }

    checks.push(check_node(root));
    checks.push(check_pnpm(root));
    checks.push(check_optional_binary(
        root,
        "gitleaks",
        &["version"],
        "just security (secret scan); see docs/engineering/development.md",
    ));

    println!("Lyrust environment check");
    for check in &checks {
        println!("  {} {:<16} {}", check.status, check.label, check.detail);
    }

    let failures = checks.iter().filter(|c| c.status == Status::Fail).count();
    if failures == 0 {
        Ok(())
    } else {
        Err(format!(
            "{failures} required prerequisite(s) missing; run `just bootstrap` or see \
             docs/engineering/development.md"
        ))
    }
}

/// Splits `crate@version`.
fn parse_spec(spec: &str) -> Result<(&str, &str), String> {
    match spec.split_once('@') {
        Some((krate, version)) if !krate.is_empty() && find_version(version) == Some(version) => {
            Ok((krate, version))
        }
        _ => Err(format!(
            "invalid tool spec `{spec}`; expected `crate@MAJOR.MINOR.PATCH`"
        )),
    }
}

/// Reads `channel = "..."` from `rust-toolchain.toml` without a TOML parser.
fn pinned_rust_channel(contents: &str) -> Option<&str> {
    contents.lines().find_map(|line| {
        let value = line.trim().strip_prefix("channel")?.trim_start();
        let value = value.strip_prefix('=')?.trim();
        value.strip_prefix('"')?.strip_suffix('"')
    })
}

/// Reads the pnpm version from the `packageManager` field (`pnpm@X.Y.Z[+hash]`).
fn pinned_pnpm(package_json: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(package_json).ok()?;
    let field = value.get("packageManager")?.as_str()?;
    let version = field.strip_prefix("pnpm@")?;
    let version = version.split('+').next()?;
    find_version(version).map(str::to_owned)
}

/// Compares an installed version with a pinned one.
fn compare(installed: &str, pinned: &str) -> (Status, String) {
    if installed == pinned {
        (Status::Ok, installed.to_owned())
    } else if major(installed) == major(pinned) {
        (
            Status::Warn,
            format!("{installed} (pinned {pinned}; minor or patch drift)"),
        )
    } else {
        (
            Status::Warn,
            format!("{installed} (pinned {pinned}; different major version)"),
        )
    }
}

fn run_version(root: &Path, program: &str, args: &[&str]) -> Option<String> {
    let mut candidates = vec![program.to_owned()];
    if cfg!(windows) {
        // npm-installed tools are `.cmd` shims, which Command does not resolve.
        candidates.push(format!("{program}.cmd"));
    }
    candidates.into_iter().find_map(|candidate| {
        let output = Command::new(candidate)
            .current_dir(root)
            .args(args)
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        find_version(&text).map(str::to_owned)
    })
}

fn missing(label: &str, required: bool, hint: &str) -> Check {
    Check {
        label: label.to_owned(),
        status: if required { Status::Fail } else { Status::Warn },
        detail: format!("not found; {hint}"),
    }
}

fn check_rust(root: &Path) -> Check {
    let label = "rust toolchain";
    let pinned = std::fs::read_to_string(root.join("rust-toolchain.toml"))
        .ok()
        .and_then(|c| pinned_rust_channel(&c).map(str::to_owned));
    let Some(pinned) = pinned else {
        return Check {
            label: label.to_owned(),
            status: Status::Fail,
            detail: "rust-toolchain.toml has no `channel`".to_owned(),
        };
    };
    if run_version(root, "rustup", &["--version"]).is_none() {
        return missing(label, true, "install rustup from https://rustup.rs");
    }
    match run_version(root, "rustc", &["--version"]) {
        Some(installed) => {
            let (status, detail) = compare(&installed, &pinned);
            Check {
                label: label.to_owned(),
                status,
                detail,
            }
        }
        None => missing(label, true, "run `rustup toolchain install`"),
    }
}

fn check_wasm_target(root: &Path) -> Check {
    let label = "wasm32 target";
    let output = Command::new("rustup")
        .current_dir(root)
        .args(["target", "list", "--installed"])
        .output();
    match output {
        Ok(out)
            if String::from_utf8_lossy(&out.stdout)
                .lines()
                .any(|l| l.trim() == "wasm32-unknown-unknown") =>
        {
            Check {
                label: label.to_owned(),
                status: Status::Ok,
                detail: "wasm32-unknown-unknown installed".to_owned(),
            }
        }
        _ => missing(label, true, "run `rustup toolchain install`"),
    }
}

fn check_tool(root: &Path, tool: &Tool, pinned: &str) -> Check {
    match run_version(root, tool.program, tool.args) {
        Some(installed) => {
            let (status, detail) = compare(&installed, pinned);
            Check {
                label: tool.krate.to_owned(),
                status,
                detail,
            }
        }
        None => missing(
            tool.krate,
            tool.required,
            &format!(
                "needed for {}; install with `cargo install --locked {}@{pinned}`",
                tool.needed_for, tool.krate
            ),
        ),
    }
}

fn check_node(root: &Path) -> Check {
    let label = "node";
    let pinned = std::fs::read_to_string(root.join(".node-version"))
        .ok()
        .and_then(|c| find_version(c.trim()).map(str::to_owned));
    match (run_version(root, "node", &["--version"]), pinned) {
        (Some(installed), Some(pinned)) => {
            let (status, detail) = compare(&installed, &pinned);
            Check {
                label: label.to_owned(),
                status,
                detail,
            }
        }
        (Some(installed), None) => Check {
            label: label.to_owned(),
            status: Status::Warn,
            detail: format!("{installed} (.node-version is missing or invalid)"),
        },
        (None, _) => missing(label, true, "install Node.js LTS from https://nodejs.org"),
    }
}

fn check_pnpm(root: &Path) -> Check {
    let label = "pnpm";
    let pinned = std::fs::read_to_string(root.join("package.json"))
        .ok()
        .and_then(|c| pinned_pnpm(&c));
    match (run_version(root, "pnpm", &["--version"]), pinned) {
        (Some(installed), Some(pinned)) => {
            let (status, detail) = compare(&installed, &pinned);
            Check {
                label: label.to_owned(),
                status,
                detail,
            }
        }
        (Some(installed), None) => Check {
            label: label.to_owned(),
            status: Status::Warn,
            detail: format!("{installed} (package.json has no pnpm `packageManager` pin)"),
        },
        (None, _) => missing(
            label,
            true,
            "install pnpm from https://pnpm.io/installation",
        ),
    }
}

fn check_optional_binary(root: &Path, program: &str, args: &[&str], needed_for: &str) -> Check {
    match run_version(root, program, args) {
        Some(installed) => Check {
            label: program.to_owned(),
            status: Status::Ok,
            detail: installed,
        },
        None => missing(program, false, &format!("needed for {needed_for}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tool_specs() {
        assert_eq!(parse_spec("just@1.59.0"), Ok(("just", "1.59.0")));
        for bad in ["just", "@1.0.0", "just@", "just@1.0", "just@latest"] {
            assert!(parse_spec(bad).is_err(), "spec: {bad}");
        }
    }

    #[test]
    fn every_known_tool_has_a_unique_crate_name() {
        for (i, tool) in KNOWN_TOOLS.iter().enumerate() {
            assert!(
                KNOWN_TOOLS[i + 1..].iter().all(|t| t.krate != tool.krate),
                "duplicate {}",
                tool.krate
            );
        }
    }

    #[test]
    fn reads_pinned_rust_channel() {
        let toml = "[toolchain]\nchannel = \"1.100.1\"\nprofile = \"minimal\"\n";
        assert_eq!(pinned_rust_channel(toml), Some("1.100.1"));
        assert_eq!(pinned_rust_channel("[toolchain]\n"), None);
    }

    #[test]
    fn reads_pinned_pnpm() {
        assert_eq!(
            pinned_pnpm(r#"{"packageManager":"pnpm@11.29.0+sha512.abc"}"#),
            Some("11.29.0".to_owned())
        );
        assert_eq!(pinned_pnpm(r#"{"packageManager":"yarn@4.0.0"}"#), None);
        assert_eq!(pinned_pnpm("not json"), None);
    }

    #[test]
    fn compares_versions() {
        assert_eq!(compare("1.2.3", "1.2.3").0, Status::Ok);
        assert_eq!(compare("1.2.4", "1.2.3").0, Status::Warn);
        assert!(compare("2.0.0", "1.2.3").1.contains("different major"));
    }

    #[test]
    fn missing_required_tool_fails_and_optional_warns() {
        assert_eq!(missing("x", true, "hint").status, Status::Fail);
        assert_eq!(missing("x", false, "hint").status, Status::Warn);
    }
}
