use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent};

use crate::app::{App, View};

pub enum ControlFlow {
    Continue,
    Exit,
}

pub async fn handle_key_batch(app: &mut App, keys: Vec<KeyEvent>) -> Result<ControlFlow> {
    if keys.is_empty() {
        return Ok(ControlFlow::Continue);
    }

    if let Some(key) = keys.iter().rev().find(|key| key.code == KeyCode::Esc) {
        return handle_key(app, *key).await;
    }

    if let Some(key) = keys
        .iter()
        .rev()
        .find(|key| key.code == KeyCode::Char('q'))
    {
        return handle_key(app, *key).await;
    }

    if app.command_bar.is_some() {
        for key in keys {
            if let ControlFlow::Exit = handle_key(app, key).await? {
                return Ok(ControlFlow::Exit);
            }
        }
        return Ok(ControlFlow::Continue);
    }

    if let Some(index) = keys.iter().rposition(|key| key.code == KeyCode::Char(':')) {
        for key in keys.into_iter().skip(index) {
            if let ControlFlow::Exit = handle_key(app, key).await? {
                return Ok(ControlFlow::Exit);
            }
        }

        return Ok(ControlFlow::Continue);
    }

    if let Some(key) = keys.last().copied() {
        return handle_key(app, key).await;
    }

    Ok(ControlFlow::Continue)
}

pub async fn handle_key(app: &mut App, key: KeyEvent) -> Result<ControlFlow> {
    if key.code == KeyCode::Esc {
        app.close_current_view();
        return Ok(ControlFlow::Continue);
    }

    if app.command_bar.is_some() {
        handle_command_bar_key(app, key).await;
        return Ok(ControlFlow::Continue);
    }

    let flow = match app.view {
        View::Pods => handle_pod_key(app, key).await,
        View::Logs => handle_log_key(app, key).await,
        View::Describe => handle_describe_key(app, key).await,
    };

    Ok(flow)
}

async fn handle_command_bar_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Enter => app.submit_command_bar().await,
        KeyCode::Backspace => app.command_bar_backspace(),
        KeyCode::Char(ch) => app.command_bar_input(ch),
        _ => {}
    }
}

async fn handle_pod_key(app: &mut App, key: KeyEvent) -> ControlFlow {
    match key.code {
        KeyCode::Char('q') => ControlFlow::Exit,
        KeyCode::Char(':') => {
            app.open_command_bar();
            ControlFlow::Continue
        }
        KeyCode::Down | KeyCode::Char('j') => {
            app.select_next();
            ControlFlow::Continue
        }
        KeyCode::Up | KeyCode::Char('k') => {
            app.select_previous();
            ControlFlow::Continue
        }
        KeyCode::Char('g') => {
            app.select_first();
            ControlFlow::Continue
        }
        KeyCode::Char('G') => {
            app.select_last();
            ControlFlow::Continue
        }
        KeyCode::Char('r') => {
            app.refresh().await;
            ControlFlow::Continue
        }
        KeyCode::Char('l') => {
            app.open_selected_pod_logs().await;
            ControlFlow::Continue
        }
        KeyCode::Char('d') => {
            app.open_selected_pod_describe().await;
            ControlFlow::Continue
        }
        _ => ControlFlow::Continue,
    }
}

async fn handle_log_key(app: &mut App, key: KeyEvent) -> ControlFlow {
    match key.code {
        KeyCode::Char('q') => ControlFlow::Exit,
        KeyCode::Char(':') => {
            app.open_command_bar();
            ControlFlow::Continue
        }
        KeyCode::Down | KeyCode::Char('j') => {
            app.scroll_logs_down();
            ControlFlow::Continue
        }
        KeyCode::Up | KeyCode::Char('k') => {
            app.scroll_logs_up();
            ControlFlow::Continue
        }
        KeyCode::Char('r') => {
            app.reload_logs().await;
            ControlFlow::Continue
        }
        KeyCode::Char('s') => {
            app.toggle_log_streaming();
            ControlFlow::Continue
        }
        _ => ControlFlow::Continue,
    }
}

async fn handle_describe_key(app: &mut App, key: KeyEvent) -> ControlFlow {
    match key.code {
        KeyCode::Char('q') => ControlFlow::Exit,
        KeyCode::Char(':') => {
            app.open_command_bar();
            ControlFlow::Continue
        }
        KeyCode::Down | KeyCode::Char('j') => {
            app.scroll_describe_down();
            ControlFlow::Continue
        }
        KeyCode::Up | KeyCode::Char('k') => {
            app.scroll_describe_up();
            ControlFlow::Continue
        }
        KeyCode::Char('r') => {
            app.reload_describe().await;
            ControlFlow::Continue
        }
        _ => ControlFlow::Continue,
    }
}
