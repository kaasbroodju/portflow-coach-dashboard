//! Spec 085, F1: which module may use which. The table is the one of the spec.

use std::collections::BTreeSet;
use std::process::Command;

use serde_json::Value;

const SHARED: &[&str] = &[
    "domain",
    "local-repository",
    "login",
    "remote-repository",
    "sync",
    "ui",
];

/// Per module, the modules of ours that it may use.
const MODULES: &[(&str, &[&str])] = &[
    ("architecture", &[]),
    ("domain", &[]),
    ("login", &["domain"]),
    ("sync", &["domain"]),
    ("ui", &["domain"]),
    ("local-repository", &["domain"]),
    ("remote-repository", &["domain"]),
    ("ollama-agent", &["domain"]),
    ("dashboard-teacher", SHARED),
    ("dashboard-student", SHARED),
];

/// Libraries that only some modules may use.
const LIBRARIES: &[(&str, &[&str])] = &[
    ("gpui", &["ui", "dashboard-teacher", "dashboard-student"]),
    ("gpui_platform", &["dashboard-teacher", "dashboard-student"]),
    ("rusqlite", &["local-repository"]),
    ("reqwest", &["remote-repository", "ollama-agent"]),
    ("tungstenite", &["login"]),
];

fn may_use(module: &str, dependency: &str) -> bool {
    if let Some((_, users)) = LIBRARIES.iter().find(|(name, _)| *name == dependency) {
        return users.contains(&module);
    }
    if !MODULES.iter().any(|(name, _)| *name == dependency) {
        return true;
    }
    let allowed = MODULES.iter().find(|(name, _)| *name == module);
    allowed.is_some_and(|(_, allowed)| allowed.contains(&dependency))
        || (module, dependency) == ("dashboard-teacher", "ollama-agent")
}

fn packages() -> Vec<Value> {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--no-deps", "--offline", "--format-version=1"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert!(output.status.success(), "cargo metadata failed");
    let metadata: Value = serde_json::from_slice(&output.stdout).unwrap();
    metadata["packages"].as_array().unwrap().clone()
}

#[test]
fn every_module_is_in_the_table() {
    let packages = packages();
    let found: BTreeSet<_> = packages
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    let expected: BTreeSet<_> = MODULES.iter().map(|(name, _)| *name).collect();
    assert_eq!(found, expected);
}

#[test]
fn modules_only_use_what_they_may() {
    for package in packages() {
        let module = package["name"].as_str().unwrap();
        for dependency in package["dependencies"].as_array().unwrap() {
            let dependency = dependency["name"].as_str().unwrap();
            assert!(
                may_use(module, dependency),
                "{module} may not use {dependency}"
            );
        }
    }
}

#[test]
fn the_rules_refuse_what_the_spec_forbids() {
    assert!(!may_use("domain", "gpui"));
    assert!(!may_use("local-repository", "gpui"));
    assert!(!may_use("dashboard-teacher", "rusqlite"));
    assert!(!may_use("dashboard-teacher", "reqwest"));
    assert!(!may_use("dashboard-student", "ollama-agent"));
    assert!(!may_use("dashboard-student", "dashboard-teacher"));
    assert!(may_use("dashboard-teacher", "ollama-agent"));
}
