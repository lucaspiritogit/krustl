use chrono::Utc;
use k8s_openapi::api::core::v1::Pod;

#[derive(Clone)]
pub struct ClusterMetadata {
    pub context: String,
    pub cluster: String,
    pub namespace: String,
    pub server: String,
}

impl ClusterMetadata {
    pub fn disconnected() -> Self {
        Self {
            context: "unavailable".to_string(),
            cluster: "unavailable".to_string(),
            namespace: "default".to_string(),
            server: "unavailable".to_string(),
        }
    }
}

#[derive(Clone)]
pub struct PodRow {
    pub name: String,
    pub namespace: String,
    pub ready: String,
    pub status: String,
    pub restarts: String,
    pub age: String,
}

impl From<&Pod> for PodRow {
    fn from(pod: &Pod) -> Self {
        let container_statuses = pod
            .status
            .as_ref()
            .and_then(|status| status.container_statuses.as_ref());

        let ready_count = container_statuses
            .map(|statuses| statuses.iter().filter(|status| status.ready).count())
            .unwrap_or(0);

        let total_count = container_statuses.map(Vec::len).unwrap_or(0);

        let restart_count: i32 = container_statuses
            .map(|statuses| statuses.iter().map(|status| status.restart_count).sum())
            .unwrap_or(0);

        let phase = pod_display_status(pod);

        let created_at = pod
            .metadata
            .creation_timestamp
            .as_ref()
            .map(|timestamp| timestamp.0);

        Self {
            name: pod
                .metadata
                .name
                .clone()
                .unwrap_or_else(|| "<unknown>".to_string()),
            namespace: pod
                .metadata
                .namespace
                .clone()
                .unwrap_or_else(|| "default".to_string()),
            ready: format!("{ready_count}/{total_count}"),
            status: phase,
            restarts: restart_count.to_string(),
            age: created_at
                .map(|timestamp| human_duration(Utc::now() - timestamp))
                .unwrap_or_else(|| "-".to_string()),
        }
    }
}

fn pod_display_status(pod: &Pod) -> String {
    if pod.metadata.deletion_timestamp.is_some() {
        return "Terminating".to_string();
    }

    let Some(status) = &pod.status else {
        return "Unknown".to_string();
    };

    if let Some(container_statuses) = &status.container_statuses {
        for container_status in container_statuses {
            if let Some(state) = &container_status.state {
                if let Some(waiting) = &state.waiting
                    && let Some(reason) = &waiting.reason
                {
                    return reason.clone();
                }

                if let Some(terminated) = &state.terminated
                    && let Some(reason) = &terminated.reason
                {
                    return reason.clone();
                }
            }
        }
    }

    status.phase.clone().unwrap_or_else(|| "Unknown".to_string())
}

fn human_duration(duration: chrono::Duration) -> String {
    if duration.num_days() > 0 {
        return format!("{}d", duration.num_days());
    }

    if duration.num_hours() > 0 {
        return format!("{}h", duration.num_hours());
    }

    if duration.num_minutes() > 0 {
        return format!("{}m", duration.num_minutes());
    }

    format!("{}s", duration.num_seconds().max(0))
}
