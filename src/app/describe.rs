use super::state::{
    App, DescribeState, Status, View, collect_output_lines, max_document_scroll,
};

impl App {
    pub async fn open_selected_pod_describe(&mut self) {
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

        match kube.fetch_pod_yaml(&pod.namespace, &pod.name).await {
            Ok(output) => {
                let lines = collect_output_lines(&output, "<no describe output>");

                self.describe = Some(DescribeState {
                    title: format!("describe: {}/{}", pod.namespace, pod.name),
                    lines,
                    scroll: 0,
                    namespace: pod.namespace,
                    pod_name: pod.name,
                });
                self.logs = None;
                self.view = View::Describe;
                self.status = Status::Ready;
            }
            Err(error) => {
                self.status = Status::Error(error.to_string());
            }
        }
    }

    pub async fn reload_describe(&mut self) {
        let Some(describe) = &self.describe else {
            return;
        };

        let namespace = describe.namespace.clone();
        let pod_name = describe.pod_name.clone();
        self.status = Status::Loading;

        let Some(kube) = &self.kube else {
            self.status = Status::Error("kubernetes client unavailable".to_string());
            return;
        };

        match kube.fetch_pod_yaml(&namespace, &pod_name).await {
            Ok(output) => {
                let lines = collect_output_lines(&output, "<no describe output>");
                if let Some(describe) = &mut self.describe {
                    describe.lines = lines;
                    describe.scroll = describe
                        .scroll
                        .min(max_document_scroll(&describe.lines, self.content_viewport_height));
                }
                self.status = Status::Ready;
            }
            Err(error) => {
                self.status = Status::Error(error.to_string());
            }
        }
    }
}
