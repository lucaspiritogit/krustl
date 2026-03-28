mod app;
mod controller;
mod kube;
mod terminal;
mod ui;

use std::time::{Duration, Instant};

use anyhow::Result;
use app::{App, View};
use controller::{ControlFlow, handle_key_batch};
use crossterm::event::{self, Event, KeyEvent, KeyEventKind};
use terminal::{TerminalGuard, build_terminal};

const TICK_RATE: Duration = Duration::from_millis(33);
const AUTO_REFRESH_INTERVAL: Duration = Duration::from_secs(15);
const AUTO_REFRESH_IDLE_DELAY: Duration = Duration::from_secs(2);
const MAX_KEY_EVENTS_PER_BATCH: usize = 128;

#[tokio::main]
async fn main() -> Result<()> {
    let _terminal = TerminalGuard::enter()?;
    let mut terminal = build_terminal()?;
    let mut app = App::new().await;
    let mut last_tick = Instant::now();

    loop {
        app.update_terminal_height(terminal.size()?.height);

        let timeout = TICK_RATE.saturating_sub(last_tick.elapsed());
        if event::poll(timeout)? {
            let keys = read_key_batch()?;
            if !keys.is_empty() {
                app.mark_input();
            }
            if let ControlFlow::Exit = handle_key_batch(&mut app, keys).await? {
                break;
            }
        }

        app.drain_log_events();
        terminal.draw(|frame| ui::render(frame, &app))?;

        if app.view == View::Pods
            && app.should_refresh(AUTO_REFRESH_INTERVAL)
            && app.is_idle_for(AUTO_REFRESH_IDLE_DELAY)
        {
            app.refresh().await;
        }

        if last_tick.elapsed() >= TICK_RATE {
            last_tick = Instant::now();
        }
    }

    Ok(())
}

fn read_key_batch() -> Result<Vec<KeyEvent>> {
    let mut keys = Vec::new();

    while keys.len() < MAX_KEY_EVENTS_PER_BATCH {
        if let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
        {
            keys.push(key);
        }

        if !event::poll(Duration::from_millis(0))? {
            break;
        }
    }

    Ok(keys)
}
