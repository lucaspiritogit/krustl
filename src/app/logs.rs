use tokio::sync::{mpsc, oneshot};

use super::state::{
    App, LogEvent, LogsState, MAX_LOG_EVENTS_PER_TICK, MAX_LOG_LINES, Status, View,
    collect_output_lines, max_log_scroll, sanitize_display_line,
};

impl App {
    pub async fn open_selected_pod_logs(&mut self) {
        let Some(pod) = self.pods.get(self.selected).cloned() else {
            self.status = Status::Error("no pod selected".to_string());
            return;
        };

        self.stop_log_streaming();
        self.status = Status::Loading;

        let Some(kube) = &self.kube else {
            self.status = Status::Error("kubernetes client unavailable".to_string());
            return;
        };

        match kube.fetch_pod_logs(&pod.namespace, &pod.name).await {
            Ok(output) => {
                let lines = collect_output_lines(&output, "<no logs>");
                let scroll = max_log_scroll(&lines, self.content_viewport_height);

                self.logs = Some(LogsState {
                    title: format!("logs: {}/{}", pod.namespace, pod.name),
                    lines,
                    scroll,
                    namespace: pod.namespace,
                    pod_name: pod.name,
                    streaming: false,
                    rx: None,
                    stop_tx: None,
                    task: None,
                });
                self.view = View::Logs;
                self.describe = None;
                self.status = Status::Ready;
            }
            Err(error) => {
                self.status = Status::Error(error.to_string());
            }
        }
    }

    pub async fn reload_logs(&mut self) {
        let Some(logs) = &self.logs else {
            return;
        };

        let namespace = logs.namespace.clone();
        let pod_name = logs.pod_name.clone();
        self.stop_log_streaming();
        self.status = Status::Loading;

        let Some(kube) = &self.kube else {
            self.status = Status::Error("kubernetes client unavailable".to_string());
            return;
        };

        match kube.fetch_pod_logs(&namespace, &pod_name).await {
            Ok(output) => {
                let lines = collect_output_lines(&output, "<no logs>");
                if let Some(logs) = &mut self.logs {
                    logs.lines = lines;
                    logs.scroll = max_log_scroll(&logs.lines, self.content_viewport_height);
                }
                self.status = Status::Ready;
            }
            Err(error) => {
                self.status = Status::Error(error.to_string());
            }
        }
    }

    pub fn toggle_log_streaming(&mut self) {
        let Some(kube) = &self.kube else {
            self.status = Status::Error("kubernetes client unavailable".to_string());
            return;
        };

        if self.logs.as_ref().is_some_and(|logs| logs.streaming) {
            self.stop_log_streaming();
            self.status = Status::Ready;
            return;
        }

        let Some(logs) = &mut self.logs else {
            self.status = Status::Error("no logs view open".to_string());
            return;
        };

        let namespace = logs.namespace.clone();
        let pod_name = logs.pod_name.clone();
        let (tx, rx) = mpsc::unbounded_channel();
        let (stop_tx, stop_rx) = oneshot::channel();
        let kube = kube.clone();

        let task = tokio::spawn(async move {
            let _ = kube.stream_pod_logs(namespace, pod_name, tx, stop_rx).await;
        });

        logs.rx = Some(rx);
        logs.stop_tx = Some(stop_tx);
        logs.task = Some(task);
        logs.streaming = true;
        self.status = Status::Ready;
    }

    pub fn drain_log_events(&mut self) {
        let mut pending_events = Vec::new();

        {
            let Some(logs) = &mut self.logs else {
                return;
            };

            let Some(rx) = &mut logs.rx else {
                return;
            };

            while pending_events.len() < MAX_LOG_EVENTS_PER_TICK {
                let Ok(event) = rx.try_recv() else {
                    break;
                };

                pending_events.push(event);
            }
        }

        for event in pending_events {
            match event {
                LogEvent::Line(line) => {
                    if let Some(logs) = &mut self.logs {
                        if logs.lines.len() == 1 && logs.lines[0] == "<no logs>" {
                            logs.lines.clear();
                        }
                        logs.lines.push(sanitize_display_line(&line));
                        if logs.lines.len() > MAX_LOG_LINES {
                            let overflow = logs.lines.len() - MAX_LOG_LINES;
                            logs.lines.drain(..overflow);
                        }
                        logs.scroll = logs
                            .scroll
                            .min(max_log_scroll(&logs.lines, self.content_viewport_height));
                    }
                }
                LogEvent::Error(message) => {
                    self.stop_log_streaming();
                    self.status = Status::Error(message);
                }
                LogEvent::Ended => {
                    self.stop_log_streaming();
                    self.status = Status::Ready;
                }
            }
        }
    }

    pub(super) fn stop_log_streaming(&mut self) {
        let Some(logs) = &mut self.logs else {
            return;
        };

        if let Some(stop_tx) = logs.stop_tx.take() {
            let _ = stop_tx.send(());
        }

        if let Some(task) = logs.task.take() {
            task.abort();
        }

        logs.rx = None;
        logs.streaming = false;
    }
}
