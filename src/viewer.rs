use crate::{ops, theme};
use anyhow::{Result, ensure};
use ratatui::{
    crossterm::event::{self, Event, KeyCode as K, KeyEventKind, KeyModifiers},
    layout::{Constraint, Layout},
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
};
use std::io::IsTerminal;
const HELP: &str = "gt / gT   next or previous view\n1gt / 2gt / 3gt   open numbered view\nX   stop active run between steps in Activity\nj / k / arrows   scroll, optional count\ngg / G   first / last (3gg selects 3)\nCtrl-d / Ctrl-u   half page\n/   find, Enter to finish, n / N repeat\nCtrl-l   reload\n?   help\nq / Esc   close";
pub fn view(n: &str) -> Result<()> {
    ensure!(
        std::io::stdin().is_terminal() && std::io::stdout().is_terminal(),
        "view needs a terminal"
    );
    let (t, notice) = theme::load();
    let tools = ops::manifest();
    let page = |idx: usize| {
        if idx == 2 {
            return crate::activity::show(n).map(|s| s.0);
        }
        ops::execute(
            &tools[idx * 2],
            serde_json::json!({"target":n}),
            "tui",
            None,
            false,
        )
        .map(|v| crate::text(&v))
    };
    let mut idx = 0;
    let mut token = String::new();
    let mut tick = std::time::Instant::now();
    let mut body = page(idx)?;
    let (mut help, mut g, mut find) = (false, false, false);
    let mut query = String::new();
    let mut pos = 0usize;
    let mut count = 0usize;
    ratatui::run(|term| -> Result<()> {
        loop {
            if idx == 2 && !help {
                (body, token) = crate::activity::show(n)?;
                tick = std::time::Instant::now();
            }
            let lines: Vec<_> = if help { HELP } else { &body }.lines().collect();
            let len = lines.len();
            pos = pos.min(len - 1);
            let height = usize::from(term.size()?.height.saturating_sub(2)).max(1);
            term.draw(|f| {
                let [top, main, bottom] = Layout::vertical([
                    Constraint::Length(1),
                    Constraint::Min(1),
                    Constraint::Length(1),
                ])
                .areas(f.area());
                let mut tabs = vec![Span::styled(" webpnt ", t.badge(t.mauve))];
                for (i, title) in [" 1 Status ", " 2 Plan ", " 3 Activity "]
                    .into_iter()
                    .enumerate()
                {
                    tabs.push(Span::styled(
                        title,
                        if idx == i {
                            t.badge(t.teal)
                        } else {
                            Style::new().fg(t.text)
                        },
                    ));
                }
                tabs.push(Span::raw(format!("   {n}")));
                f.render_widget(Paragraph::new(Line::from(tabs)), top);
                let first = pos.saturating_sub(height - 1);
                let rows = lines
                    .iter()
                    .enumerate()
                    .skip(first)
                    .map(|(i, l)| {
                        Line::styled(
                            *l,
                            if pos == i {
                                t.cursor_style(true)
                            } else {
                                Style::new().fg(t.text)
                            },
                        )
                    })
                    .collect::<Vec<_>>();
                f.render_widget(Paragraph::new(rows), main);
                let footer = if find {
                    format!("/{query}")
                } else {
                    notice
                        .as_deref()
                        .unwrap_or("gt views   / find   ? help   q quit")
                        .to_owned()
                };
                f.render_widget(
                    Paragraph::new(footer).style(Style::new().fg(t.teal)),
                    bottom,
                );
            })?;
            if idx == 2
                && !help
                && !event::poll(std::time::Duration::from_secs(1).saturating_sub(tick.elapsed()))?
            {
                continue;
            }
            let Event::Key(k) = event::read()? else {
                continue;
            };
            if k.kind == KeyEventKind::Release {
                continue;
            }
            if find {
                match k.code {
                    K::Esc => {
                        find = false;
                        query.clear()
                    }
                    K::Backspace => {
                        query.pop();
                    }
                    K::Char(c) => query.push(c),
                    K::Enter => {
                        find = false;
                        pos = lines.iter().position(|l| l.contains(&query)).unwrap_or(pos)
                    }
                    _ => {}
                }
                continue;
            }
            let step = count.max(1);
            match k.code {
                K::Char('q') | K::Esc if help => {
                    help = false;
                    pos = 0
                }
                K::Char('q') | K::Esc => break,
                K::Char('?') => {
                    help = !help;
                    pos = 0
                }
                K::Char('0') if count == 0 => pos = 0,
                K::Char(c @ '0'..='9') => {
                    count = (count * 10 + c.to_digit(10).unwrap() as usize).min(9999);
                    continue;
                }
                K::Char('g') if !g => {
                    g = true;
                    continue;
                }
                K::Char('g') => pos = step - 1,
                K::Char('t' | 'T') if g => {
                    idx = match count {
                        1..=3 => count - 1,
                        _ => (idx + if k.code == K::Char('t') { 1 } else { 2 }) % 3,
                    };
                    body = page(idx)?;
                    pos = 0;
                    help = false
                }
                K::Char('X') if idx == 2 && !help => crate::activity::stop(n, &token)?,
                K::Char('l') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                    body = page(idx)?;
                    term.clear()?
                }
                K::Char('d') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                    pos += (height / 2).max(1)
                }
                K::Char('u') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                    pos = pos.saturating_sub((height / 2).max(1))
                }
                K::Char('j') | K::Down => pos += step,
                K::Char('k') | K::Up => pos = pos.saturating_sub(step),
                K::Char('G') => pos = len - 1,
                K::Char('/') => {
                    find = true;
                    query.clear()
                }
                K::Char(c @ ('n' | 'N')) if !query.is_empty() => {
                    for i in 1..=len {
                        let j = if c == 'n' {
                            (pos + i) % len
                        } else {
                            (pos + len - i) % len
                        };
                        if lines[j].contains(&query) {
                            pos = j;
                            break;
                        }
                    }
                }
                _ => {}
            }
            count = 0;
            g = false;
        }
        Ok(())
    })
}
