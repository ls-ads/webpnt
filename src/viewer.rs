use crate::{ops, theme};
use anyhow::{Result, ensure};
use ratatui::crossterm::event::{self, Event};
use std::io::IsTerminal;
mod screen;
use screen::{Action, Screen};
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
    let mut state = Screen::default();
    let mut body = page(0)?;
    let mut token = String::new();
    ratatui::run(|term| -> Result<()> {
        loop {
            let tick = std::time::Instant::now();
            if state.idx == 2 && !state.help {
                (body, token) = crate::activity::show(n)?
            }
            term.draw(|f| state.draw(f, &t, n, &body, notice.as_deref()))?;
            if state.idx == 2
                && !state.help
                && !event::poll(std::time::Duration::from_secs(1).saturating_sub(tick.elapsed()))?
            {
                continue;
            }
            let Event::Key(k) = event::read()? else {
                continue;
            };
            match state.press(k, term.size()?.height, &body) {
                Action::Quit => break,
                Action::Stop => crate::activity::stop(n, &token)?,
                Action::Reload => body = page(state.idx)?,
                Action::Redraw => {
                    body = page(state.idx)?;
                    term.clear()?
                }
                Action::None => {}
            }
        }
        Ok(())
    })
}
