use super::state::{App, Status, View};

impl App {
    pub fn open_command_bar(&mut self) {
        self.command_bar = Some(String::new());
    }

    pub fn command_bar_input(&mut self, ch: char) {
        if let Some(command) = &mut self.command_bar {
            command.push(ch);
        }
    }

    pub fn command_bar_backspace(&mut self) {
        if let Some(command) = &mut self.command_bar {
            command.pop();
        }
    }

    pub async fn submit_command_bar(&mut self) {
        let Some(command) = self.command_bar.take() else {
            return;
        };

        let command = command.trim();
        if command.is_empty() {
            return;
        }

        let mut parts = command.split_whitespace();
        match parts.next() {
            Some("n") => {
                let namespace = parts.next().map(normalize_namespace);

                if parts.next().is_some() {
                    self.status =
                        Status::Error("namespace command accepts a single value".to_string());
                    return;
                }

                self.change_namespace(namespace.unwrap_or_else(|| "all".to_string()))
                    .await;
            }
            Some(other) => {
                self.status = Status::Error(format!("unknown command: {other}"));
            }
            None => {}
        }
    }

    async fn change_namespace(&mut self, namespace: String) {
        self.stop_log_streaming();
        self.logs = None;
        self.describe = None;
        self.view = View::Pods;

        let Some(kube) = &mut self.kube else {
            self.status = Status::Error("kubernetes client unavailable".to_string());
            return;
        };

        kube.set_namespace(namespace.clone());
        self.cluster.namespace = namespace;
        self.selected = 0;
        self.pod_scroll = 0;
        self.refresh().await;
    }
}

fn normalize_namespace(namespace: &str) -> String {
    match namespace {
        "*" | "all" | "all-namespaces" => "all".to_string(),
        _ => namespace.to_string(),
    }
}
