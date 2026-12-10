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
                app_path: dir.join("application.toml"),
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
        draw: impl FnMut(&mut AppState, &mut egui::Ui),
    ) -> egui::FullOutput {
        // tall on purpose: nothing may be culled just because the test is short
        self.frame_in(egui::vec2(750.0, 2000.0), events, draw)
    }

    /// The same, at a window size a test picks: a popup that must fit the real
    /// 750x450 window can only be measured against that window.
    pub fn frame_in(
        &mut self,
        screen: egui::Vec2,
        events: Vec<egui::Event>,
        mut draw: impl FnMut(&mut AppState, &mut egui::Ui),
    ) -> egui::FullOutput {
        let Self { state, ctx, .. } = self;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, screen)),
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

/// The widest rect painted with one fill colour: how a test measures a surface
/// (a card, a panel) instead of the union of everything painted, which is always
/// the window.
pub fn painted_fill_rect(output: &egui::FullOutput, fill: egui::Color32) -> Option<egui::Rect> {
    fn walk(shape: &Shape, fill: egui::Color32, found: &mut Option<egui::Rect>) {
        match shape {
            Shape::Rect(rect) if rect.fill == fill => {
                let wider = found.is_none_or(|best: egui::Rect| rect.rect.width() > best.width());
                if wider {
                    *found = Some(rect.rect);
                }
            }
            Shape::Vec(shapes) => {
                for shape in shapes {
                    walk(shape, fill, found);
                }
            }
            _ => {}
        }
    }

    let mut found = None;
    for ClippedShape { shape, .. } in &output.shapes {
        walk(shape, fill, &mut found);
    }
    found
}

/// The stroke of every rect one frame painted. A hover answering only with a
/// border is invisible to any other assertion.
pub fn painted_rect_strokes(output: &egui::FullOutput) -> Vec<egui::Stroke> {
    fn walk(shape: &Shape, out: &mut Vec<egui::Stroke>) {
        match shape {
            Shape::Rect(rect) => out.push(rect.stroke),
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

/// Every fill one frame painted. Lets a test tell two states of the same widget
/// apart when only the surface changes (a resting chip against a capturing one).
pub fn painted_rect_fills(output: &egui::FullOutput) -> Vec<egui::Color32> {
    fn walk(shape: &Shape, out: &mut Vec<egui::Color32>) {
        match shape {
            Shape::Rect(rect) => out.push(rect.fill),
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

/// How many three point paths one frame painted: what a checked checkbox draws,
/// and nothing else in this gui draws one.
pub fn painted_check_marks(output: &egui::FullOutput) -> usize {
    fn walk(shape: &Shape, count: &mut usize) {
        match shape {
            Shape::Path(path) if path.points.len() == 3 => *count += 1,
            Shape::Vec(shapes) => {
                for shape in shapes {
                    walk(shape, count);
                }
            }
            _ => {}
        }
    }

    let mut count = 0;
    for ClippedShape { shape, .. } in &output.shapes {
        walk(shape, &mut count);
    }
    count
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

/// The colour one text was painted with: lets a test prove a destructive action
/// is not painted like an ordinary note.
pub fn painted_text_color(output: &egui::FullOutput, needle: &str) -> Option<egui::Color32> {
    fn walk(shape: &Shape, needle: &str, found: &mut Option<egui::Color32>) {
        match shape {
            Shape::Text(text) if text.galley.text() == needle => {
                let color = text
                    .galley
                    .job
                    .sections
                    .first()
                    .map(|section| section.format.color)
                    .filter(|color| *color != egui::Color32::PLACEHOLDER)
                    .unwrap_or(text.fallback_color);
                found.get_or_insert(color);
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
