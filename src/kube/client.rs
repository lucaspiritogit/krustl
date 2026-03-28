use anyhow::{Context, Result};
use futures_util::io::AsyncBufReadExt;
use futures_util::stream::StreamExt;
use k8s_openapi::api::core::v1::Pod;
use kube::api::{ListParams, LogParams};
use kube::{Api, Client, Config};
use tokio::sync::{mpsc, oneshot};

use crate::app::LogEvent;
use crate::kube::config::load_cluster_metadata;
use crate::kube::model::{ClusterMetadata, PodRow};

#[derive(Clone)]
pub struct KubeService {
    client: Client,
    cluster: ClusterMetadata,
}

impl KubeService {
    pub async fn new() -> Result<Self> {
        let config = Config::infer()
            .await
            .context("failed to load Kubernetes config")?;
        let metadata = load_cluster_metadata(&config)?;
        let client = Client::try_from(config).context("failed to create Kubernetes client")?;

        Ok(Self {
            client,
            cluster: metadata,
        })
    }

    pub fn cluster_metadata(&self) -> &ClusterMetadata {
        &self.cluster
    }

    pub fn set_namespace(&mut self, namespace: String) {
        self.cluster.namespace = namespace;
    }

    pub async fn fetch_pods(&self) -> Result<Vec<PodRow>> {
        let pods = if self.cluster.namespace == "all" {
            let api: Api<Pod> = Api::all(self.client.clone());
            api.list(&ListParams::default())
                .await
                .context("failed to list pods in all namespaces")?
        } else {
            let api: Api<Pod> = Api::namespaced(self.client.clone(), &self.cluster.namespace);
            api.list(&ListParams::default()).await.with_context(|| {
                format!(
                    "failed to list pods in namespace {}",
                    self.cluster.namespace
                )
            })?
        };

        let mut rows: Vec<PodRow> = pods.items.iter().map(PodRow::from).collect();
        rows.sort_by(|left, right| left.name.cmp(&right.name));
        Ok(rows)
    }

    pub async fn fetch_pod_logs(&self, namespace: &str, pod_name: &str) -> Result<String> {
        let pods: Api<Pod> = Api::namespaced(self.client.clone(), namespace);
        let logs = pods
            .logs(
                pod_name,
                &LogParams {
                    tail_lines: Some(200),
                    follow: false,
                    ..LogParams::default()
                },
            )
            .await
            .with_context(|| format!("failed to fetch logs for pod {namespace}/{pod_name}"))?;
        Ok(logs)
    }

    pub async fn fetch_pod_yaml(&self, namespace: &str, pod_name: &str) -> Result<String> {
        let pods: Api<Pod> = Api::namespaced(self.client.clone(), namespace);
        let pod = pods
            .get(pod_name)
            .await
            .with_context(|| format!("failed to fetch pod {namespace}/{pod_name}"))?;

        serde_yaml::to_string(&pod)
            .with_context(|| format!("failed to serialize pod {namespace}/{pod_name} as yaml"))
    }

    pub async fn stream_pod_logs(
        &self,
        namespace: String,
        pod_name: String,
        tx: mpsc::UnboundedSender<LogEvent>,
        mut stop_rx: oneshot::Receiver<()>,
    ) -> Result<()> {
        let pods: Api<Pod> = Api::namespaced(self.client.clone(), &namespace);
        let mut stream = pods
            .log_stream(
                &pod_name,
                &LogParams {
                    follow: true,
                    tail_lines: Some(20),
                    ..LogParams::default()
                },
            )
            .await
            .with_context(|| format!("failed to stream logs for pod {namespace}/{pod_name}"))?
            .lines();

        loop {
            tokio::select! {
                _ = &mut stop_rx => {
                    let _ = tx.send(LogEvent::Ended);
                    break;
                }
                line = stream.next() => {
                    match line {
                        Some(Ok(line)) => {
                            let _ = tx.send(LogEvent::Line(line));
                        }
                        Some(Err(error)) => {
                            let _ = tx.send(LogEvent::Error(error.to_string()));
                            break;
                        }
                        None => {
                            let _ = tx.send(LogEvent::Ended);
                            break;
                        }
                    }
                }
            }
        }

        Ok(())
    }
}
