use super::state::{max_document_scroll, max_log_scroll, App};

impl App {
    pub fn select_next(&mut self) {
        if self.pods.is_empty() {
            return;
        }
        self.selected = (self.selected + 1).min(self.pods.len() - 1);
        self.sync_pod_scroll();
    }

    pub fn select_previous(&mut self) {
        if self.pods.is_empty() {
            return;
        }
        self.selected = self.selected.saturating_sub(1);
        self.sync_pod_scroll();
    }

    pub fn select_first(&mut self) {
        self.selected = 0;
        self.sync_pod_scroll();
    }

    pub fn select_last(&mut self) {
        if !self.pods.is_empty() {
            self.selected = self.pods.len() - 1;
            self.sync_pod_scroll();
        }
    }

    pub fn scroll_logs_down(&mut self) {
        let Some(logs) = &mut self.logs else {
            return;
        };

        let max_scroll = max_log_scroll(&logs.lines, self.content_viewport_height);
        logs.scroll = logs.scroll.saturating_add(1).min(max_scroll);
    }

    pub fn scroll_logs_up(&mut self) {
        let Some(logs) = &mut self.logs else {
            return;
        };

        logs.scroll = logs.scroll.saturating_sub(1);
    }

    pub fn scroll_describe_down(&mut self) {
        let Some(describe) = &mut self.describe else {
            return;
        };

        let max_scroll = max_document_scroll(&describe.lines, self.content_viewport_height);
        describe.scroll = describe.scroll.saturating_add(1).min(max_scroll);
    }

    pub fn scroll_describe_up(&mut self) {
        let Some(describe) = &mut self.describe else {
            return;
        };

        describe.scroll = describe.scroll.saturating_sub(1);
    }
}
