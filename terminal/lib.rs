include!("runtime.rs");

#[path = "../src/viewer/screen.rs"]
mod screen;
#[allow(dead_code)]
#[path = "../src/theme.rs"]
mod theme;
mod folders {
    pub fn config_dir() -> Option<std::path::PathBuf> {
        None
    }
}
struct Browser {
    state: screen::Screen,
    pages: [String; 3],
    name: String,
    notice: Option<String>,
}
impl Browser {
    fn new(v: serde_json::Value) -> Self {
        Self {
            state: screen::Screen::default(),
            name: v["name"].as_str().unwrap_or("browser").into(),
            pages: std::array::from_fn(|i| {
                v["pages"][i]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("No local data")
                    .to_owned()
            }),
            notice: None,
        }
    }
    fn draw(&mut self, f: &mut ui::Frame) {
        self.state.draw(
            f,
            &theme::Theme::catppuccin_mocha(),
            &self.name,
            &self.pages[self.state.idx],
            self.notice.as_deref(),
        )
    }
    fn key(&mut self, k: crossterm::event::KeyEvent, h: u16) -> bool {
        let action = self.state.press(k, h, &self.pages[self.state.idx]);
        self.notice = if action == screen::Action::Stop {
            Some("Local snapshot · no active run".into())
        } else {
            None
        };
        action == screen::Action::Quit
    }
    fn effect(&mut self) -> serde_json::Value {
        serde_json::Value::Null
    }
    fn update(&mut self, v: serde_json::Value) {
        self.pages = Self::new(v).pages
    }
}
