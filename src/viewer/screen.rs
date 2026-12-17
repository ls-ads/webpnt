use crate::theme::Theme;
use ratatui::{
    Frame,
    crossterm::event::{KeyCode as K, KeyEvent, KeyEventKind, KeyModifiers},
    layout::{Constraint, Layout},
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
};
const HELP: &str = "gt / gT   next or previous view\n1gt / 2gt / 3gt   open numbered view\nX   stop active run between steps in Activity\nj / k / arrows   scroll, optional count\ngg / G   first / last (3gg selects 3)\nCtrl-d / Ctrl-u   half page\n/   find, Enter to finish, n / N repeat\nCtrl-l   reload\n?   help\nq / Esc   close";

#[derive(Default)]
pub struct Screen {
    pub idx: usize,
    pub help: bool,
    find: bool,
    query: String,
    pos: usize,
    count: usize,
    g: bool,
}
#[derive(PartialEq)]
pub enum Action {
    None,
    Quit,
    Stop,
    Reload,
    Redraw,
}
impl Screen {
    pub fn draw(&mut self, f: &mut Frame, t: &Theme, n: &str, body: &str, notice: Option<&str>) {
        let height = usize::from(f.area().height.saturating_sub(2)).max(1);
        let lines: Vec<_> = if self.help { HELP } else { body }.lines().collect();
        self.pos = self.pos.min(lines.len().saturating_sub(1));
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
                if self.idx == i {
                    t.badge(t.teal)
                } else {
                    Style::new().fg(t.text)
                },
            ));
        }
        tabs.push(Span::raw(format!("   {n}")));
        f.render_widget(Paragraph::new(Line::from(tabs)), top);
        let first = self.pos.saturating_sub(height - 1);
        let rows = lines
            .iter()
            .enumerate()
            .skip(first)
            .map(|(i, l)| {
                Line::styled(
                    *l,
                    if self.pos == i {
                        t.cursor_style(true)
                    } else {
                        Style::new().fg(t.text)
                    },
                )
            })
            .collect::<Vec<_>>();
        f.render_widget(Paragraph::new(rows), main);
        let footer = if self.find {
            format!("/{}", self.query)
        } else {
            notice
                .unwrap_or("gt views   / find   ? help   q quit")
                .to_owned()
        };
        f.render_widget(
            Paragraph::new(footer).style(Style::new().fg(t.teal)),
            bottom,
        );
    }
    pub fn press(&mut self, k: KeyEvent, rows: u16, body: &str) -> Action {
        let height = usize::from(rows.saturating_sub(2)).max(1);
        let lines: Vec<_> = if self.help { HELP } else { body }.lines().collect();
        let len = lines.len().max(1);
        let mut action = Action::None;
        if k.kind == KeyEventKind::Release {
            return Action::None;
        }
        if self.find {
            match k.code {
                K::Esc => {
                    self.find = false;
                    self.query.clear()
                }
                K::Backspace => {
                    self.query.pop();
                }
                K::Char(c) => self.query.push(c),
                K::Enter => {
                    self.find = false;
                    self.pos = lines
                        .iter()
                        .position(|l| l.contains(&self.query))
                        .unwrap_or(self.pos)
                }
                _ => {}
            }
            return Action::None;
        }
        let step = self.count.max(1);
        match k.code {
            K::Char('q') | K::Esc if self.help => {
                self.help = false;
                self.pos = 0
            }
            K::Char('q') | K::Esc => return Action::Quit,
            K::Char('?') => {
                self.help = !self.help;
                self.pos = 0
            }
            K::Char('0') if self.count == 0 => self.pos = 0,
            K::Char(c @ '0'..='9') => {
                self.count = (self.count * 10 + c.to_digit(10).unwrap() as usize).min(9999);
                return Action::None;
            }
            K::Char('g') if !self.g => {
                self.g = true;
                return Action::None;
            }
            K::Char('g') => self.pos = step - 1,
            K::Char('t' | 'T') if self.g => {
                self.idx = match self.count {
                    1..=3 => self.count - 1,
                    _ => (self.idx + if k.code == K::Char('t') { 1 } else { 2 }) % 3,
                };
                action = Action::Reload;
                self.pos = 0;
                self.help = false
            }
            K::Char('X') if self.idx == 2 && !self.help => return Action::Stop,
            K::Char('l') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                action = Action::Redraw;
            }
            K::Char('d') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                self.pos += (height / 2).max(1)
            }
            K::Char('u') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                self.pos = self.pos.saturating_sub((height / 2).max(1))
            }
            K::Char('j') | K::Down => self.pos += step,
            K::Char('k') | K::Up => self.pos = self.pos.saturating_sub(step),
            K::Char('G') => self.pos = len - 1,
            K::Char('/') => {
                self.find = true;
                self.query.clear()
            }
            K::Char(c @ ('n' | 'N')) if !self.query.is_empty() => {
                for i in 1..=len {
                    let j = if c == 'n' {
                        (self.pos + i) % len
                    } else {
                        (self.pos + len - i) % len
                    };
                    if lines[j].contains(&self.query) {
                        self.pos = j;
                        break;
                    }
                }
            }
            _ => {}
        }
        self.count = 0;
        self.g = false;

        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewer_navigation_search_and_stop_match_the_browser() {
        let mut state = Screen::default();
        let body = "Overview\nLine 50\nLine 54";
        let press = |s: &mut Screen, code| s.press(KeyEvent::new(code, KeyModifiers::NONE), 12, body);
        for c in "/Line 50".chars() {
            press(&mut state, K::Char(c));
        }
        press(&mut state, K::Enter);
        assert_eq!(state.pos, 1);
        for c in "gg".chars() {
            press(&mut state, K::Char(c));
        }
        assert_eq!(state.pos, 0);
        press(&mut state, K::Char('G'));
        assert_eq!(state.pos, 2);
        assert!(press(&mut state, K::Char('X')) == Action::None);
        for c in "3gt".chars() {
            press(&mut state, K::Char(c));
        }
        assert_eq!(state.idx, 2);
        assert!(press(&mut state, K::Char('X')) == Action::Stop);
        press(&mut state, K::Char('?'));
        assert!(state.help);
        assert!(press(&mut state, K::Char('X')) == Action::None);
        assert!(press(&mut state, K::Esc) == Action::None);
        assert!(press(&mut state, K::Char('q')) == Action::Quit);
    }
}
