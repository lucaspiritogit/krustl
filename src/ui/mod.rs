mod chrome;
mod screens;

use ratatui::Frame;

use crate::app::App;

pub fn render(frame: &mut Frame, app: &App) {
    screens::render(frame, app);

    if app.command_bar.is_some() {
        chrome::render_command_bar(frame, app);
    }
}
