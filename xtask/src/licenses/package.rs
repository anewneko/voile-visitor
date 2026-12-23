use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use serde_json::Value;

const SHIPPED: [&str; 2] = ["voile-app", "voile-mcp"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Package {
    pub(super) name: String,
    pub(super) version: String,
    pub(super) license: String,
    pub(super) repository: String,
    pub(super) authors: Vec<String>,
    pub(super) dir: PathBuf,
}

impl Package {
    pub(super) fn label(&self) -> String {
        format!("{} {}", self.name, self.version)
    }
}

pub(super) fn shipped_packages(metadata: &Value) -> Vec<Package> {
    let nodes: HashMap<&str, &Value> = array(&metadata["resolve"]["nodes"])
        .iter()
        .filter_map(|node| Some((node["id"].as_str()?, node)))
        .collect();
    let mut pending: Vec<&str> = array(&metadata["packages"])
        .iter()
        .filter(|package| {
            package["name"]
                .as_str()
                .is_some_and(|name| SHIPPED.contains(&name))
        })
        .filter_map(|package| package["id"].as_str())
        .collect();
    let mut reached = HashSet::new();
    while let Some(id) = pending.pop() {
        if !reached.insert(id) {
            continue;
        }
        let Some(node) = nodes.get(id) else {
            continue;
        };
        pending.extend(
            array(&node["deps"])
                .iter()
                .filter(|dependency| is_normal(dependency))
                .filter_map(|dependency| dependency["pkg"].as_str()),
        );
    }

    let mut packages: Vec<Package> = array(&metadata["packages"])
        .iter()
        .filter(|package| package["source"].is_string())
        .filter(|package| {
            package["id"]
                .as_str()
                .is_some_and(|id| reached.contains(id))
        })
        .map(read_package)
        .collect();
    packages.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    packages
}

fn is_normal(dependency: &Value) -> bool {
    array(&dependency["dep_kinds"])
        .iter()
        .any(|kind| kind["kind"].is_null())
}

fn read_package(package: &Value) -> Package {
    let text = |key: &str| package[key].as_str().unwrap_or_default().to_owned();
    let mut dir = PathBuf::from(text("manifest_path"));
    dir.pop();
    Package {
        name: text("name"),
        version: text("version"),
        license: text("license"),
        repository: text("repository"),
        authors: array(&package["authors"])
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        dir,
    }
}

fn array(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}
