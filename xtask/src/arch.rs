//! Architecture dependency rules for workspace crates.
//!
//! The human-readable specification is `docs/architecture/dependency-rules.md`.
//! Keep both in sync: every workspace crate must have exactly one rule here,
//! and adding a crate without a rule fails `just lint`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;
use std::process::Command;

use serde::Deserialize;

/// Architectural layer of a workspace crate, from innermost to outermost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(
    dead_code,
    reason = "the full layer model is defined before every layer has a crate"
)]
pub(crate) enum Layer {
    /// Pure domain model and algorithms (no I/O, no platform).
    Domain,
    /// Port traits that describe external capabilities.
    Ports,
    /// Use-case orchestration through ports.
    Application,
    /// Implementations of ports (providers, storage, transport, protocol DTOs).
    Adapter,
    /// Composition roots and platform harnesses (for example the WASM boundary).
    Harness,
    /// Repository tooling; never part of a shipped artifact.
    Tooling,
}

impl Layer {
    /// Whether a crate in `self` may have a normal or build dependency on a
    /// workspace crate in `target`.
    fn may_depend_on(self, target: Self) -> bool {
        use Layer::{Adapter, Application, Domain, Harness, Ports, Tooling};
        match self {
            Domain | Ports => target == Domain,
            Application | Adapter => matches!(target, Domain | Ports),
            Harness => matches!(target, Domain | Ports | Application | Adapter),
            Tooling => false,
        }
    }

    /// Pure layers must declare an explicit allowlist of external crates.
    fn is_pure(self) -> bool {
        matches!(self, Self::Domain | Self::Ports | Self::Application)
    }
}

impl fmt::Display for Layer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Domain => "domain",
            Self::Ports => "ports",
            Self::Application => "application",
            Self::Adapter => "adapter",
            Self::Harness => "harness",
            Self::Tooling => "tooling",
        })
    }
}

/// Dependency rule for one workspace crate.
#[derive(Debug)]
pub(crate) struct CrateRule {
    pub(crate) name: &'static str,
    pub(crate) layer: Layer,
    /// External crates allowed as normal or build dependencies.
    /// `None` allows any external crate (only for non-pure layers).
    pub(crate) external_allowlist: Option<&'static [&'static str]>,
}

/// The rule set for this repository.
pub(crate) const RULES: &[CrateRule] = &[
    CrateRule {
        name: "lyrust-domain",
        layer: Layer::Domain,
        external_allowlist: Some(&["thiserror"]),
    },
    CrateRule {
        name: "lyrust-lyrics",
        layer: Layer::Domain,
        external_allowlist: Some(&["thiserror"]),
    },
    CrateRule {
        name: "lyrust-sync",
        layer: Layer::Domain,
        external_allowlist: Some(&["thiserror"]),
    },
    CrateRule {
        name: "lyrust-wasm",
        layer: Layer::Harness,
        external_allowlist: None,
    },
    CrateRule {
        name: "xtask",
        layer: Layer::Tooling,
        external_allowlist: None,
    },
];

/// Subset of `cargo metadata --format-version 1 --no-deps` output.
#[derive(Debug, Deserialize)]
pub(crate) struct Metadata {
    packages: Vec<Package>,
    workspace_members: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Package {
    id: String,
    name: String,
    dependencies: Vec<Dependency>,
}

#[derive(Debug, Deserialize)]
struct Dependency {
    name: String,
    /// `None` for normal dependencies, `"dev"` or `"build"` otherwise.
    kind: Option<String>,
}

/// A broken rule, attributed to a crate.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Violation {
    pub(crate) krate: String,
    pub(crate) message: String,
}

/// Runs `cargo metadata` in `root` and checks it against [`RULES`].
pub(crate) fn run(root: &Path) -> Result<(), String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let output = Command::new(cargo)
        .current_dir(root)
        .args(["metadata", "--format-version", "1", "--no-deps", "--locked"])
        .output()
        .map_err(|e| format!("failed to run `cargo metadata`: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "`cargo metadata` failed:\n{}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let metadata: Metadata = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("unexpected `cargo metadata` output: {e}"))?;

    let violations = check(&metadata, RULES);
    if violations.is_empty() {
        println!(
            "architecture: {} workspace crates checked, no violations",
            metadata.workspace_members.len()
        );
        return Ok(());
    }
    for violation in &violations {
        eprintln!("  {}: {}", violation.krate, violation.message);
    }
    Err(format!(
        "{} architecture violation(s); see docs/architecture/dependency-rules.md",
        violations.len()
    ))
}

/// Checks workspace metadata against a rule set. Dev-dependencies are exempt.
pub(crate) fn check(metadata: &Metadata, rules: &[CrateRule]) -> Vec<Violation> {
    let members: BTreeSet<&str> = metadata
        .workspace_members
        .iter()
        .map(String::as_str)
        .collect();
    let packages: Vec<&Package> = metadata
        .packages
        .iter()
        .filter(|p| members.contains(p.id.as_str()))
        .collect();
    let workspace_names: BTreeSet<&str> = packages.iter().map(|p| p.name.as_str()).collect();
    let rules_by_name: BTreeMap<&str, &CrateRule> = rules.iter().map(|r| (r.name, r)).collect();

    let mut violations = Vec::new();
    let mut report = |krate: &str, message: String| {
        violations.push(Violation {
            krate: krate.to_owned(),
            message,
        });
    };

    for rule in rules {
        if !workspace_names.contains(rule.name) {
            report(
                rule.name,
                "rule refers to a crate that is not a workspace member".to_owned(),
            );
        }
        if rule.layer.is_pure() && rule.external_allowlist.is_none() {
            report(
                rule.name,
                format!(
                    "{} crates must declare an explicit external allowlist",
                    rule.layer
                ),
            );
        }
    }

    for package in packages {
        let Some(rule) = rules_by_name.get(package.name.as_str()) else {
            report(
                &package.name,
                "workspace crate has no architecture rule; add one to xtask/src/arch.rs \
                 and docs/architecture/dependency-rules.md"
                    .to_owned(),
            );
            continue;
        };

        let shipped_deps = package
            .dependencies
            .iter()
            .filter(|d| d.kind.as_deref() != Some("dev"));
        for dep in shipped_deps {
            if workspace_names.contains(dep.name.as_str()) {
                // A workspace dependency without a rule is reported for that crate.
                if let Some(target) = rules_by_name.get(dep.name.as_str())
                    && !rule.layer.may_depend_on(target.layer)
                {
                    report(
                        &package.name,
                        format!(
                            "{} crate must not depend on {} crate `{}`",
                            rule.layer, target.layer, dep.name
                        ),
                    );
                }
            } else if let Some(allowlist) = rule.external_allowlist
                && !allowlist.contains(&dep.name.as_str())
            {
                report(
                    &package.name,
                    format!(
                        "external dependency `{}` is not in the allowlist for this {} crate",
                        dep.name, rule.layer
                    ),
                );
            }
        }
    }

    violations
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const TEST_RULES: &[CrateRule] = &[
        CrateRule {
            name: "core",
            layer: Layer::Domain,
            external_allowlist: Some(&["thiserror"]),
        },
        CrateRule {
            name: "ports",
            layer: Layer::Ports,
            external_allowlist: Some(&[]),
        },
        CrateRule {
            name: "app",
            layer: Layer::Application,
            external_allowlist: Some(&["tracing"]),
        },
        CrateRule {
            name: "web-adapter",
            layer: Layer::Adapter,
            external_allowlist: None,
        },
        CrateRule {
            name: "wasm",
            layer: Layer::Harness,
            external_allowlist: None,
        },
    ];

    fn dep(name: &str, kind: Option<&str>) -> serde_json::Value {
        json!({ "name": name, "kind": kind })
    }

    fn metadata(packages: &[(&str, Vec<serde_json::Value>)]) -> Metadata {
        let packages: Vec<_> = packages
            .iter()
            .map(|(name, deps)| json!({ "id": format!("{name}-id"), "name": name, "dependencies": deps }))
            .collect();
        let members: Vec<_> = packages.iter().map(|p| p["id"].clone()).collect();
        serde_json::from_value(json!({ "packages": packages, "workspace_members": members }))
            .unwrap()
    }

    fn valid_graph() -> Vec<(&'static str, Vec<serde_json::Value>)> {
        vec![
            (
                "core",
                vec![dep("thiserror", None), dep("proptest", Some("dev"))],
            ),
            ("ports", vec![dep("core", None)]),
            (
                "app",
                vec![dep("core", None), dep("ports", None), dep("tracing", None)],
            ),
            (
                "web-adapter",
                vec![dep("ports", None), dep("wasm-bindgen", None)],
            ),
            (
                "wasm",
                vec![
                    dep("app", None),
                    dep("web-adapter", None),
                    dep("js-sys", None),
                ],
            ),
        ]
    }

    fn messages(violations: &[Violation]) -> Vec<String> {
        violations
            .iter()
            .map(|v| format!("{}: {}", v.krate, v.message))
            .collect()
    }

    #[test]
    fn valid_graph_has_no_violations() {
        assert_eq!(check(&metadata(&valid_graph()), TEST_RULES), vec![]);
    }

    #[test]
    fn domain_must_not_use_platform_crates() {
        let mut graph = valid_graph();
        graph[0].1.push(dep("wasm-bindgen", None));
        assert_eq!(
            messages(&check(&metadata(&graph), TEST_RULES)),
            vec![
                "core: external dependency `wasm-bindgen` is not in the allowlist for this domain crate"
            ]
        );
    }

    #[test]
    fn build_dependencies_are_checked_but_dev_dependencies_are_not() {
        let mut graph = valid_graph();
        graph[0].1.push(dep("cc", Some("build")));
        graph[0].1.push(dep("criterion", Some("dev")));
        let found = messages(&check(&metadata(&graph), TEST_RULES));
        assert_eq!(found.len(), 1);
        assert!(found[0].contains("`cc`"));
    }

    #[test]
    fn inner_layers_must_not_depend_on_outer_layers() {
        let mut graph = valid_graph();
        graph[2].1.push(dep("web-adapter", None));
        graph[1].1.push(dep("app", None));
        assert_eq!(
            messages(&check(&metadata(&graph), TEST_RULES)),
            vec![
                "ports: ports crate must not depend on application crate `app`",
                "app: application crate must not depend on adapter crate `web-adapter`",
            ]
        );
    }

    #[test]
    fn adapters_must_not_depend_on_application() {
        let mut graph = valid_graph();
        graph[3].1.push(dep("app", None));
        assert_eq!(
            messages(&check(&metadata(&graph), TEST_RULES)),
            vec!["web-adapter: adapter crate must not depend on application crate `app`"]
        );
    }

    #[test]
    fn crates_without_rules_and_stale_rules_are_reported() {
        let mut graph = valid_graph();
        graph.retain(|(name, _)| *name != "wasm");
        graph.push(("new-crate", vec![]));
        let found = messages(&check(&metadata(&graph), TEST_RULES));
        assert_eq!(found.len(), 2);
        assert!(
            found[0].starts_with("wasm: rule refers to a crate that is not a workspace member")
        );
        assert!(found[1].starts_with("new-crate: workspace crate has no architecture rule"));
    }

    #[test]
    fn pure_layers_require_an_allowlist() {
        let rules = [CrateRule {
            name: "core",
            layer: Layer::Domain,
            external_allowlist: None,
        }];
        let graph = vec![("core", vec![])];
        assert_eq!(
            messages(&check(&metadata(&graph), &rules)),
            vec!["core: domain crates must declare an explicit external allowlist"]
        );
    }

    #[test]
    fn repository_rules_are_well_formed() {
        let names: BTreeSet<&str> = RULES.iter().map(|r| r.name).collect();
        assert_eq!(names.len(), RULES.len(), "duplicate rule names");
        for rule in RULES {
            assert!(
                !rule.layer.is_pure() || rule.external_allowlist.is_some(),
                "{} needs an allowlist",
                rule.name
            );
        }
    }
}
