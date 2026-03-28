use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, Borders, Cell, Padding, Paragraph, Row, Table, Wrap};
use ratatui::Frame;

use crate::app::{App, View};
use crate::ui::chrome::render_header;

pub fn render(frame: &mut Frame, app: &App) {
    match app.view {
        View::Pods => render_pods_screen(frame, app),
        View::Logs => render_logs_screen(frame, app),
        View::Describe => render_describe_screen(frame, app),
    }
}

fn render_pods_screen(frame: &mut Frame, app: &App) {
    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(10)])
        .split(frame.area());

    render_header(frame, app, layout[0]);
    render_pods(frame, app, layout[1]);
}

fn render_logs_screen(frame: &mut Frame, app: &App) {
    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(10)])
        .split(frame.area());

    render_header(frame, app, layout[0]);

    let Some(logs_state) = &app.logs else {
        let placeholder = Paragraph::new("No logs loaded")
            .block(Block::default().title("Logs").borders(Borders::ALL));
        frame.render_widget(placeholder, layout[1]);
        return;
    };

    let log_title = if logs_state.streaming {
        format!("{} [streaming]", logs_state.title)
    } else {
        format!("{} [paused]", logs_state.title)
    };

    let log_lines = build_log_lines(&logs_state.lines);

    let logs = Paragraph::new(Text::from(log_lines))
        .block(
            Block::default()
                .title(log_title)
                .title_bottom(
                    "j/k scroll  s start-stop stream  r reload  : command  esc back  q quit",
                )
                .padding(Padding::horizontal(1))
                .borders(Borders::ALL),
        )
        .wrap(Wrap { trim: false })
        .scroll((logs_state.scroll, 0));

    frame.render_widget(logs, layout[1]);
}

fn render_describe_screen(frame: &mut Frame, app: &App) {
    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(10)])
        .split(frame.area());

    render_header(frame, app, layout[0]);

    let Some(describe_state) = &app.describe else {
        let placeholder = Paragraph::new("No describe output loaded")
            .block(Block::default().title("Describe").borders(Borders::ALL));
        frame.render_widget(placeholder, layout[1]);
        return;
    };

    let yaml_lines = build_yaml_lines(&describe_state.lines);

    let describe = Paragraph::new(Text::from(yaml_lines))
        .block(
            Block::default()
                .title(describe_state.title.as_str())
                .title_bottom("j/k scroll  r reload  : command  esc back  q quit")
                .padding(Padding::horizontal(1))
                .borders(Borders::ALL),
        )
        .wrap(Wrap { trim: false })
        .scroll((describe_state.scroll, 0));

    frame.render_widget(describe, layout[1]);
}

fn render_pods(frame: &mut Frame, app: &App, area: Rect) {
    if app.pods.is_empty() {
        let empty = Paragraph::new(app.status_line())
            .block(Block::default().title("Pods").borders(Borders::ALL));
        frame.render_widget(empty, area);
        return;
    }

    let rows = app.visible_pod_range().map(|index| {
        let pod = &app.pods[index];
        let style = pod_row_style(&pod.status, index == app.selected);

        Row::new(vec![
            Cell::from(pod.name.clone()),
            Cell::from(pod.namespace.clone()),
            Cell::from(pod.ready.clone()),
            Cell::from(pod.status.clone()),
            Cell::from(pod.restarts.clone()),
            Cell::from(pod.age.clone()),
        ])
        .style(style)
    });

    let table = Table::new(
        rows,
        [
            Constraint::Percentage(38),
            Constraint::Percentage(18),
            Constraint::Length(10),
            Constraint::Length(14),
            Constraint::Length(10),
            Constraint::Length(8),
        ],
    )
    .header(
        Row::new(vec![
            "Name",
            "Namespace",
            "Ready",
            "Status",
            "Restarts",
            "Age",
        ])
        .style(
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
    )
    .block(
        Block::default()
            .title(format!(
                "Pods  |  {}  |  l logs  d describe  r refresh  : command  q quit",
                app.status_line()
            ))
            .title_bottom("j/k move  g/G jump")
            .borders(Borders::ALL),
    )
    .column_spacing(1);

    frame.render_widget(table, area);
}

fn pod_row_style(status: &str, selected: bool) -> Style {
    let lower = status.to_ascii_lowercase();
    let foreground = if lower == "running" {
        Color::Rgb(126, 211, 122)
    } else if lower == "pending" || lower == "containercreating" {
        Color::Rgb(225, 193, 110)
    } else if lower == "succeeded" || lower == "completed" {
        Color::Rgb(124, 201, 176)
    } else if lower == "terminating" {
        Color::Rgb(214, 145, 74)
    } else if lower == "crashloopbackoff"
        || lower == "error"
        || lower == "failed"
        || lower == "imagepullbackoff"
        || lower == "errimagepull"
    {
        Color::Rgb(133, 58, 58)
    } else if lower == "unknown" {
        Color::Rgb(138, 145, 158)
    } else {
        Color::Rgb(198, 203, 214)
    };

    let mut style = Style::default().fg(foreground);

    if selected {
        style = style
            .bg(Color::Rgb(34, 44, 60))
            .add_modifier(Modifier::BOLD);
    }

    style
}

fn build_log_lines(lines: &[String]) -> Vec<Line<'static>> {
    if lines.is_empty() {
        return vec![Line::from("<no logs>")];
    }

    let mut rendered = Vec::with_capacity(lines.len().saturating_mul(2).saturating_sub(1));

    for (index, line) in lines.iter().enumerate() {
        rendered.push(style_log_line(line));

        if index + 1 != lines.len() {
            rendered.push(Line::from(""));
        }
    }

    rendered
}

fn style_log_line(line: &str) -> Line<'static> {
    let (timestamp, message) = split_log_timestamp(line);
    let level_style = detect_log_style(line);
    let mut spans = Vec::new();

    if let Some(timestamp) = timestamp {
        spans.push(Span::styled(
            timestamp.to_string(),
            Style::default().fg(Color::DarkGray),
        ));

        if !message.is_empty() {
            spans.push(Span::raw("  "));
        }
    }

    let content = if timestamp.is_some() { message } else { line };
    spans.push(Span::styled(content.to_string(), level_style));

    Line::from(spans)
}

fn split_log_timestamp(line: &str) -> (Option<&str>, &str) {
    let Some((token, rest)) = line.split_once(' ') else {
        return (None, line);
    };

    if looks_like_timestamp(token) {
        return (Some(token), rest.trim_start());
    }

    (None, line)
}

fn looks_like_timestamp(token: &str) -> bool {
    token.chars().any(|ch| ch.is_ascii_digit())
        && (token.contains('T')
            || token.contains(':')
            || token.contains('-')
            || token.contains('/'))
}

fn detect_log_style(line: &str) -> Style {
    let lower = line.to_ascii_lowercase();

    if lower.contains("error") || lower.contains("fatal") || lower.contains("panic") {
        return Style::default().fg(Color::Red).add_modifier(Modifier::BOLD);
    }

    if lower.contains("warn") {
        return Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD);
    }

    if lower.contains("info") {
        return Style::default().fg(Color::Cyan);
    }

    if lower.contains("debug") {
        return Style::default().fg(Color::Green);
    }

    if lower.contains("trace") {
        return Style::default().fg(Color::Magenta);
    }

    Style::default().fg(Color::White)
}

fn build_yaml_lines(lines: &[String]) -> Vec<Line<'static>> {
    if lines.is_empty() {
        return vec![Line::from("<no describe output>")];
    }

    lines.iter().map(|line| style_yaml_line(line)).collect()
}

fn style_yaml_line(line: &str) -> Line<'static> {
    let indent_len = line.chars().take_while(|ch| ch.is_whitespace()).count();
    let indent = &line[..indent_len];
    let content = &line[indent_len..];

    if content.is_empty() {
        return Line::from("");
    }

    if let Some((key, value)) = content.split_once(':') {
        return Line::from(vec![
            Span::raw(indent.to_string()),
            Span::styled(
                format!("{key}:"),
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(value.to_string(), Style::default().fg(Color::White)),
        ]);
    }

    if let Some(stripped) = content.strip_prefix("- ") {
        return Line::from(vec![
            Span::raw(indent.to_string()),
            Span::styled("- ", Style::default().fg(Color::Yellow)),
            Span::styled(stripped.to_string(), Style::default().fg(Color::White)),
        ]);
    }

    Line::from(vec![
        Span::raw(indent.to_string()),
        Span::styled(content.to_string(), Style::default().fg(Color::White)),
    ])
}
