//! Test-only harness: an `AppState` that never reads or writes the real config
//! folder, plus helpers to render frames headlessly and read what got painted.

use std::{collections::VecDeque, path::PathBuf, sync::Arc};

use egui::epaint::{ClippedShape, Shape};
use shared::Data;
use utils::{Channel, Mutex};

use crate::{
    config::{Config, application::ApplicationConfig},
    message::{GameMessage, GameStatus, UiMessage},
    ui::{
        app::AppState,
        state::{ConfigFiles, GuiState, Popups},
    },
};

pub struct Harness {
    pub state: AppState,
    pub ctx: egui::Context,
    pub dir: PathBuf,
    /// keeps the game side alive: `send` exits the process when the peer is gone
    _game_side: Channel<UiMessage, GameMessage>,
}

impl Harness {
    pub fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("hittawall-gui-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch folder");
        let (channel_game, game_side) = Channel::new();
        let state = AppState {
            channel_game,
            data: Arc::new(Mutex::new(Data::default())),
            game_status: GameStatus::NotStarted,
            frame_times: VecDeque::new(),
            config: Config::default(),
            config_files: ConfigFiles {
                app_config: ApplicationConfig::default(),
                current: dir.join("hittawall.toml"),
                available: Vec::new(),
                new_name: String::new(),
                rename_to: None,
                confirm: None,
            },
            gui_state: GuiState::new(),
            popups: Popups {
                debug: false,
                errors: Vec::new(),
            },
            overlay_enabled: false,
            overlay_egui: None,
        };
        Self {
            state,
            ctx: egui::Context::default(),
            dir,
            _game_side: game_side,
        }
    }

    /// Render one frame with the given input events, running `draw` in the root ui.
    pub fn frame(
        &mut self,
        events: Vec<egui::Event>,
        mut draw: impl FnMut(&mut AppState, &mut egui::Ui),
    ) -> egui::FullOutput {
        let Self { state, ctx, .. } = self;
        let input = egui::RawInput {
            // tall on purpose: nothing may be culled just because the test is short
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(750.0, 2000.0),
            )),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| draw(state, ui));
        // nothing paints in a test: drop the font atlas deltas on purpose
        output.textures_delta.clear();
        output
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The box every painted shape covers in one frame. Used to prove nothing hangs
/// off the side of the window.
pub fn painted_bounds(output: &egui::FullOutput) -> egui::Rect {
    output
        .shapes
        .iter()
        .map(|clipped| clipped.shape.visual_bounding_rect())
        .reduce(|a, b| a.union(b))
        .unwrap_or(egui::Rect::ZERO)
}

/// Where one exact text was painted in one frame. Lets a test click a button the
/// way a user does, instead of calling the handler behind it.
pub fn painted_text_rect(output: &egui::FullOutput, needle: &str) -> Option<egui::Rect> {
    fn walk(shape: &Shape, needle: &str, found: &mut Option<egui::Rect>) {
        match shape {
            Shape::Text(text) if text.galley.text() == needle => {
                found.get_or_insert_with(|| shape.visual_bounding_rect());
            }
            Shape::Vec(shapes) => {
                for shape in shapes {
                    walk(shape, needle, found);
                }
            }
            _ => {}
        }
    }

    let mut found = None;
    for ClippedShape { shape, .. } in &output.shapes {
        walk(shape, needle, &mut found);
    }
    found
}

/// Every text egui painted in one frame. Nothing else observes a widget being drawn.
pub fn painted_texts(output: &egui::FullOutput) -> Vec<String> {
    fn walk(shape: &Shape, out: &mut Vec<String>) {
        match shape {
            Shape::Text(text) => out.push(text.galley.text().to_owned()),
            Shape::Vec(shapes) => {
                for shape in shapes {
                    walk(shape, out);
                }
            }
            _ => {}
        }
    }

    let mut out = Vec::new();
    for ClippedShape { shape, .. } in &output.shapes {
        walk(shape, &mut out);
    }
    out
}
