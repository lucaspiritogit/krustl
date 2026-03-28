use std::time::{Duration, Instant};

use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

use crate::kube::{ClusterMetadata, KubeService, PodRow};

pub(super) const MAX_LOG_LINES: usize = 2_000;
pub(super) const MAX_LOG_EVENTS_PER_TICK: usize = 200;

pub struct App {
    pub cluster: ClusterMetadata,
    pub pods: Vec<PodRow>,
    pub selected: usize,
    pub pod_scroll: usize,
    pub status: Status,
    pub last_refresh: Option<Instant>,
    pub last_input: Option<Instant>,
    pub view: View,
    pub logs: Option<LogsState>,
    pub describe: Option<DescribeState>,
    pub command_bar: Option<String>,
    pub(super) content_viewport_height: u16,
    pub(super) kube: Option<KubeService>,
}

pub enum Status {
    Loading,
    Ready,
    Error(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Pods,
    Logs,
    Describe,
}

pub struct DescribeState {
    pub title: String,
    pub lines: Vec<String>,
    pub scroll: u16,
    pub namespace: String,
    pub pod_name: String,
}

pub struct LogsState {
    pub title: String,
    pub lines: Vec<String>,
    pub scroll: u16,
    pub namespace: String,
    pub pod_name: String,
    pub streaming: bool,
    pub(super) rx: Option<mpsc::UnboundedReceiver<LogEvent>>,
    pub(super) stop_tx: Option<oneshot::Sender<()>>,
    pub(super) task: Option<JoinHandle<()>>,
}

pub enum LogEvent {
    Line(String),
    Error(String),
    Ended,
}

impl App {
    pub async fn new() -> Self {
        match KubeService::new().await {
            Ok(mut kube) => {
                kube.set_namespace("all".to_string());
                let cluster = kube.cluster_metadata().clone();
                let mut app = Self {
                    cluster,
                    pods: Vec::new(),
                    selected: 0,
                    pod_scroll: 0,
                    status: Status::Loading,
                    last_refresh: None,
                    last_input: None,
                    view: View::Pods,
                    logs: None,
                    describe: None,
                    command_bar: None,
                    content_viewport_height: 0,
                    kube: Some(kube),
                };
                app.refresh().await;
                app
            }
            Err(error) => Self {
                cluster: ClusterMetadata::disconnected(),
                pods: Vec::new(),
                selected: 0,
                pod_scroll: 0,
                status: Status::Error(error.to_string()),
                last_refresh: None,
                last_input: None,
                view: View::Pods,
                logs: None,
                describe: None,
                command_bar: None,
                content_viewport_height: 0,
                kube: None,
            },
        }
    }

    pub fn update_terminal_height(&mut self, terminal_height: u16) {
        let command_bar_height = if self.command_bar.is_some() { 3 } else { 0 };
        self.content_viewport_height = terminal_height
            .saturating_sub(3)
            .saturating_sub(2)
            .saturating_sub(command_bar_height)
            .max(1);

        if let Some(logs) = &mut self.logs {
            logs.scroll = logs
                .scroll
                .min(max_log_scroll(&logs.lines, self.content_viewport_height));
        }

        self.sync_pod_scroll();

        if let Some(describe) = &mut self.describe {
            describe.scroll = describe
                .scroll
                .min(max_document_scroll(&describe.lines, self.content_viewport_height));
        }
    }

    pub async fn refresh(&mut self) {
        self.status = Status::Loading;

        let Some(kube) = &self.kube else {
            return;
        };

        match kube.fetch_pods().await {
            Ok(pods) => {
                self.pods = pods;
                if self.selected >= self.pods.len() {
                    self.selected = self.pods.len().saturating_sub(1);
                }
                self.sync_pod_scroll();
                self.status = Status::Ready;
                self.last_refresh = Some(Instant::now());
            }
            Err(error) => {
                self.status = Status::Error(error.to_string());
                self.last_refresh = Some(Instant::now());
            }
        }
    }

    pub fn close_current_view(&mut self) {
        if self.command_bar.is_some() {
            self.command_bar = None;
            return;
        }

        if self.view == View::Logs {
            self.stop_log_streaming();
            self.view = View::Pods;
            self.logs = None;
            return;
        }

        if self.view == View::Describe {
            self.view = View::Pods;
            self.describe = None;
        }
    }

    pub fn should_refresh(&self, interval: Duration) -> bool {
        match self.last_refresh {
            Some(last_refresh) => last_refresh.elapsed() >= interval,
            None => self.kube.is_some(),
        }
    }

    pub fn is_idle_for(&self, duration: Duration) -> bool {
        match self.last_input {
            Some(last_input) => last_input.elapsed() >= duration,
            None => true,
        }
    }

    pub fn mark_input(&mut self) {
        self.last_input = Some(Instant::now());
    }

    pub fn status_line(&self) -> String {
        match &self.status {
            Status::Loading => "refreshing...".to_string(),
            Status::Ready => match &self.logs {
                Some(logs) if self.view == View::Logs && logs.streaming => {
                    format!("streaming {} lines", logs.lines.len())
                }
                _ => format!("{} pods loaded", self.pods.len()),
            },
            Status::Error(message) => format!("error: {message}"),
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.stop_log_streaming();
    }
}

impl App {
    pub fn visible_pod_rows(&self) -> usize {
        self.content_viewport_height.saturating_sub(1).max(1) as usize
    }

    pub fn visible_pod_range(&self) -> std::ops::Range<usize> {
        let start = self.pod_scroll.min(self.pods.len());
        let end = (start + self.visible_pod_rows()).min(self.pods.len());
        start..end
    }

    pub(super) fn sync_pod_scroll(&mut self) {
        if self.pods.is_empty() {
            self.pod_scroll = 0;
            self.selected = 0;
            return;
        }

        let max_scroll = max_pod_scroll(self.pods.len(), self.visible_pod_rows());
        self.pod_scroll = self.pod_scroll.min(max_scroll);

        if self.selected < self.pod_scroll {
            self.pod_scroll = self.selected;
        }

        let visible_rows = self.visible_pod_rows();
        let bottom = self.pod_scroll.saturating_add(visible_rows);
        if self.selected >= bottom {
            self.pod_scroll = self.selected.saturating_add(1).saturating_sub(visible_rows);
        }

        self.pod_scroll = self.pod_scroll.min(max_scroll);
    }
}

pub(super) fn max_log_scroll(lines: &[String], viewport_height: u16) -> u16 {
    rendered_log_height(lines)
        .saturating_sub(viewport_height as usize)
        .min(u16::MAX as usize) as u16
}

pub(super) fn max_document_scroll(lines: &[String], viewport_height: u16) -> u16 {
    lines.len()
        .saturating_sub(viewport_height as usize)
        .min(u16::MAX as usize) as u16
}

fn max_pod_scroll(total_rows: usize, viewport_rows: usize) -> usize {
    total_rows.saturating_sub(viewport_rows.max(1))
}

fn rendered_log_height(lines: &[String]) -> usize {
    if lines.is_empty() {
        return 1;
    }

    lines.len().saturating_mul(2).saturating_sub(1)
}

pub(super) fn collect_output_lines(output: &str, empty_placeholder: &str) -> Vec<String> {
    let mut lines: Vec<String> = output.lines().map(sanitize_display_line).collect();

    if lines.is_empty() {
        lines.push(empty_placeholder.to_string());
    }

    lines
}

pub(super) fn sanitize_display_line(line: &str) -> String {
    line.chars()
        .map(|ch| if ch == '\t' || ch.is_control() { ' ' } else { ch })
        .collect()
}
