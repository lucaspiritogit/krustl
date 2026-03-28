use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

use crate::app::App;

pub fn render_header(frame: &mut Frame, app: &App, area: Rect) {
    let header = Line::from(vec![
        Span::styled(
            "context ",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(app.cluster.context.as_str()),
        Span::raw("   "),
        Span::styled(
            "cluster ",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(app.cluster.cluster.as_str()),
        Span::raw("   "),
        Span::styled(
            "namespace ",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(app.cluster.namespace.as_str()),
        Span::raw("   "),
        Span::styled(
            "server ",
            Style::default()
                .fg(Color::Gray)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(app.cluster.server.as_str()),
    ]);

    let block = Paragraph::new(header).block(
        Block::default()
            .title("krustl")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Blue)),
    );

    frame.render_widget(block, area);
}

pub fn render_command_bar(frame: &mut Frame, app: &App) {
    let area = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(3)])
        .split(frame.area())[1];

    let command = app.command_bar.as_deref().unwrap_or_default();
    let bar = Paragraph::new(format!(":{command}")).block(
        Block::default()
            .title("Command")
            .title_bottom("n [namespace]  :n all namespaces  enter execute  esc cancel")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Yellow)),
    );

    frame.render_widget(bar, area);
}
