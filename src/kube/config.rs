use std::env;
use std::fs;
use std::path::PathBuf;

use anyhow::{anyhow, Context, Result};
use dirs::home_dir;
use kube::Config;
use serde::Deserialize;

use crate::kube::model::ClusterMetadata;

#[derive(Debug, Deserialize)]
struct RawKubeconfig {
    #[serde(rename = "current-context")]
    current_context: Option<String>,
    contexts: Option<Vec<NamedContext>>,
    clusters: Option<Vec<NamedCluster>>,
}

#[derive(Debug, Deserialize)]
struct NamedContext {
    name: String,
    context: ContextEntry,
}

#[derive(Debug, Deserialize)]
struct ContextEntry {
    cluster: String,
    namespace: Option<String>,
}

#[derive(Debug, Deserialize)]
struct NamedCluster {
    name: String,
    cluster: ClusterEntry,
}

#[derive(Debug, Deserialize)]
struct ClusterEntry {
    server: Option<String>,
}

pub fn load_cluster_metadata(config: &Config) -> Result<ClusterMetadata> {
    if let Ok(metadata) = load_from_kubeconfig(config.default_namespace.clone()) {
        return Ok(metadata);
    }

    Ok(ClusterMetadata {
        context: "in-cluster".to_string(),
        cluster: "in-cluster".to_string(),
        namespace: config.default_namespace.clone(),
        server: config.cluster_url.to_string(),
    })
}

fn load_from_kubeconfig(default_namespace: String) -> Result<ClusterMetadata> {
    let path = kubeconfig_path()?;
    let raw = fs::read_to_string(&path)
        .with_context(|| format!("failed to read kubeconfig at {}", path.display()))?;
    let kubeconfig: RawKubeconfig =
        serde_yaml::from_str(&raw).context("failed to parse kubeconfig")?;
    let current_context_name = kubeconfig
        .current_context
        .ok_or_else(|| anyhow!("missing current-context in kubeconfig"))?;

    let context = kubeconfig
        .contexts
        .unwrap_or_default()
        .into_iter()
        .find(|entry| entry.name == current_context_name)
        .ok_or_else(|| anyhow!("current context not found in kubeconfig"))?;

    let cluster_name = context.context.cluster.clone();
    let namespace = context.context.namespace.unwrap_or(default_namespace);

    let server = kubeconfig
        .clusters
        .unwrap_or_default()
        .into_iter()
        .find(|entry| entry.name == cluster_name)
        .and_then(|entry| entry.cluster.server)
        .unwrap_or_else(|| "unknown".to_string());

    Ok(ClusterMetadata {
        context: current_context_name,
        cluster: cluster_name,
        namespace,
        server,
    })
}

fn kubeconfig_path() -> Result<PathBuf> {
    if let Some(path) = env::var_os("KUBECONFIG")
        && let Some(first_path) = env::split_paths(&path).next()
    {
        return Ok(first_path);
    }

    let home = home_dir().ok_or_else(|| anyhow!("failed to resolve home directory"))?;
    Ok(home.join(".kube/config"))
}
