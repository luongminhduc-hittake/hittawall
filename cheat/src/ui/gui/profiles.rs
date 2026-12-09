use std::path::{Path, PathBuf};

use egui::{Button, Ui};

use crate::{
    config::{
        BASE_PATH, CONFIG_PATH, Config, NameError, application::write_app_config_to,
        available_configs, check_available, delete_config, normalize_name, parse_config,
        write_config,
    },
    error::AppError,
    ui::{
        app::AppState,
        color::{Colors, apply_accent},
        gui::helpers::{
            card, open_url, own_line, row, scroll, section, section_hint, text_field, wide_row,
        },
        state::Confirm,
    },
};

/// Trim and check a name against the profiles on disk. `ignore` is the profile
/// being renamed: keeping its own name must not count as a clash.
pub fn validate_name(
    input: &str,
    existing: &[PathBuf],
    ignore: Option<&Path>,
) -> Result<String, NameError> {
    let name = normalize_name(input)?;
    let others: Vec<PathBuf> = existing
        .iter()
        .filter(|path| Some(path.as_path()) != ignore)
        .cloned()
        .collect();
    check_available(&others, &name)?;
    Ok(name)
}

/// The line under the name field, or `None` while it is acceptable (or empty:
/// an empty field is not an error, it is just empty).
pub fn name_problem(
    input: &str,
    existing: &[PathBuf],
    ignore: Option<&Path>,
) -> Option<&'static str> {
    if input.trim().is_empty() {
        return None;
    }
    validate_name(input, existing, ignore)
        .err()
        .map(|err| err.message())
}

/// Which profile to load after `deleted` is gone: the first one left, but only
/// when the deleted profile was the loaded one.
pub fn load_after_delete(
    deleted: &Path,
    current: &Path,
    available_after: &[PathBuf],
) -> Option<PathBuf> {
    if deleted != current {
        return None;
    }
    available_after
        .iter()
        .find(|path| path.as_path() != deleted)
        .cloned()
}

impl AppState {
    fn profile_name(&self) -> &'static str {
        "profile"
    }

    /// Point the app at `path` and remember it for the next launch.
    fn use_profile(&mut self, path: PathBuf) {
        self.config_files.app_config.config_name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.config_files.current = path;
        write_app_config_to(&self.config_files.app_path, &self.config_files.app_config);
    }

    fn refresh_profiles(&mut self) {
        self.config_files.available = available_configs();
    }

    /// Take `path` as the loaded profile. Deliberately does not write the
    /// remembered-profile file, so a test can call it on a scratch folder.
    fn load_profile_from(&mut self, ctx: &egui::Context, path: &Path) {
        self.adopt_config(ctx, parse_config(path));
    }

    /// Replace the config and repaint the ui with its accent. Every path that
    /// swaps the config goes through here: a style that outlives its config shows
    /// the old accent until the next launch.
    fn adopt_config(&mut self, ctx: &egui::Context, config: Config) {
        self.config = config;
        apply_accent(ctx, self.config.accent_color);
    }

    /// Write the config as a new profile in `dir`. Refuses to touch a file that is
    /// already there: the list in memory can be stale (a second instance, a hand
    /// edit), and replacing someone's profile is not recoverable.
    fn create_at(&mut self, dir: &Path, name: &str) -> Result<PathBuf, AppError> {
        let path = dir.join(name);
        if path.try_exists().unwrap_or(false) {
            return Err(AppError::new(
                "profile-create",
                "Profile already exists",
                format!("{name} is already on disk"),
            )
            .fix("Press Refresh and pick another name."));
        }
        write_config(&self.config, &path);
        Ok(path)
    }

    /// Rename a profile in `dir`, refusing to replace whatever is at the target.
    fn rename_at(&mut self, dir: &Path, from: &Path, name: &str) -> Result<PathBuf, AppError> {
        let to = dir.join(name);
        if to == from {
            return Ok(to);
        }
        if !from.try_exists().unwrap_or(false) {
            return Err(AppError::new(
                "profile-rename",
                "Profile is gone",
                format!("{} is no longer on disk", from.display()),
            )
            .fix("Press Refresh to see the profiles that are left."));
        }
        if to.try_exists().unwrap_or(false) {
            return Err(AppError::new(
                "profile-rename",
                "Profile already exists",
                format!("{name} is already on disk"),
            )
            .fix("Press Refresh and pick another name."));
        }
        std::fs::rename(from, &to).map_err(|err| {
            AppError::new(
                "profile-rename",
                "Could not rename the profile",
                err.to_string(),
            )
        })?;
        Ok(to)
    }

    fn create_profile(&mut self) {
        let Ok(name) = validate_name(
            &self.config_files.new_name,
            &self.config_files.available,
            None,
        ) else {
            return;
        };
        match self.create_at(&CONFIG_PATH, &name) {
            Ok(path) => {
                self.config_files.new_name.clear();
                self.use_profile(path);
                self.refresh_profiles();
                self.send_config_game();
            }
            Err(error) => {
                // the list in memory was wrong: show what is really there
                self.refresh_profiles();
                self.popups.errors.push(error);
            }
        }
    }

    fn duplicate_profile(&mut self) {
        let stem = self
            .config_files
            .current
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_else(|| "profile".to_owned());
        let mut candidate = format!("{stem} copy");
        let mut index = 2;
        while validate_name(&candidate, &self.config_files.available, None).is_err() {
            candidate = format!("{stem} copy {index}");
            index += 1;
            if index > 20 {
                return;
            }
        }
        self.config_files.new_name = candidate;
        self.create_profile();
    }

    fn rename_profile(&mut self) {
        let Some(input) = self.config_files.rename_to.clone() else {
            return;
        };
        let current = self.config_files.current.clone();
        let Ok(name) = validate_name(&input, &self.config_files.available, Some(&current)) else {
            return;
        };
        match self.rename_at(&CONFIG_PATH, &current, &name) {
            Ok(path) => {
                self.config_files.rename_to = None;
                self.use_profile(path);
                self.refresh_profiles();
                // the file contents did not change, so the game needs nothing
            }
            Err(error) => {
                self.refresh_profiles();
                self.popups.errors.push(error);
            }
        }
    }

    fn reload_profile(&mut self, ctx: &egui::Context) {
        let config = parse_config(&self.config_files.current);
        self.adopt_config(ctx, config);
        self.send_config_game();
        utils::info!("reloaded {}", self.profile_name());
    }

    fn reset_profile(&mut self, ctx: &egui::Context) {
        self.adopt_config(ctx, Config::default());
        self.send_config_game();
        utils::info!("reset to defaults");
    }

    fn delete_profile(&mut self, ctx: &egui::Context, path: PathBuf) {
        delete_config(&path);
        self.refresh_profiles();
        let Some(next) = load_after_delete(
            &path,
            &self.config_files.current,
            &self.config_files.available,
        ) else {
            return;
        };
        // the loaded profile is gone: the overlay must not keep running it
        self.load_profile_from(ctx, &next);
        self.use_profile(next);
        self.send_config_game();
    }

    pub fn config_tab(&mut self, ui: &mut Ui) {
        scroll(ui, "profiles", |ui| {
            card(ui, |ui| {
                // a text field is wider than half a card, and the name is
                // followed by its own problem note: it owns the line
                wide_row(ui, "Name", |ui| {
                    text_field(ui, &mut self.config_files.new_name)
                });
                if let Some(problem) = name_problem(
                    &self.config_files.new_name,
                    &self.config_files.available,
                    None,
                ) {
                    section_hint(ui, problem);
                }

                // wraps: eight buttons do not fit one 750pt window at this font
                own_line(ui);
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Create").clicked() {
                        self.create_profile();
                    }
                    if ui.button("Duplicate").clicked() {
                        self.duplicate_profile();
                    }
                    if ui.button("Rename").clicked() {
                        let stem = self
                            .config_files
                            .current
                            .file_stem()
                            .map(|stem| stem.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        self.config_files.rename_to = Some(stem);
                    }
                    if ui.button("Reload").clicked() {
                        self.reload_profile(ui.ctx());
                    }
                    if ui.button("Reset").clicked() {
                        self.config_files.confirm = Some(Confirm::Reset);
                    }
                    if ui.button("Open folder").clicked() {
                        open_url(&format!("file://{}", BASE_PATH.display()));
                    }
                    if ui.button("Refresh").clicked() {
                        self.refresh_profiles();
                    }
                });

                if self.config_files.rename_to.is_some() {
                    wide_row(ui, "Rename to", |ui| {
                        let mut input = self.config_files.rename_to.clone().unwrap_or_default();
                        let response = text_field(ui, &mut input);
                        self.config_files.rename_to = Some(input);
                        response
                    });
                    if let Some(problem) =
                        self.config_files.rename_to.as_deref().and_then(|input| {
                            name_problem(
                                input,
                                &self.config_files.available,
                                Some(&self.config_files.current),
                            )
                        })
                    {
                        section_hint(ui, problem);
                    }
                    if ui.button("Rename now").clicked() {
                        self.rename_profile();
                    }
                }

                let mut load = None;
                let mut ask_delete = None;
                own_line(ui);
                for path in &self.config_files.available {
                    let name = path
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    ui.horizontal(|ui| {
                        if ui
                            .add(Button::selectable(path == &self.config_files.current, name))
                            .clicked()
                        {
                            load = Some(path.clone());
                        }
                        if ui
                            .add(egui::Button::new(
                                egui::RichText::new("Delete").color(Colors::ORANGE),
                            ))
                            .clicked()
                        {
                            ask_delete = Some(path.clone());
                        }
                    });
                }

                if let Some(path) = load
                    && path != self.config_files.current
                {
                    self.load_profile_from(ui.ctx(), &path);
                    self.use_profile(path);
                    self.send_config_game();
                }
                if let Some(path) = ask_delete {
                    self.config_files.confirm = Some(Confirm::Delete(path));
                }

                if let Some(confirm) = self.config_files.confirm.clone() {
                    own_line(ui);
                    let question = match &confirm {
                        Confirm::Delete(path) => format!(
                            "delete {}?",
                            path.file_name()
                                .map(|name| name.to_string_lossy().into_owned())
                                .unwrap_or_default()
                        ),
                        Confirm::Reset => "reset this profile to defaults?".to_owned(),
                    };
                    // a delete cannot be undone: it may not read like a footnote
                    ui.label(
                        egui::RichText::new(&question)
                            .size(13.0)
                            .color(Colors::ORANGE),
                    );
                    ui.horizontal(|ui| {
                        if ui
                            .add(egui::Button::new(
                                egui::RichText::new("Yes").color(Colors::ORANGE),
                            ))
                            .clicked()
                        {
                            self.config_files.confirm = None;
                            match confirm {
                                Confirm::Delete(path) => self.delete_profile(ui.ctx(), path),
                                Confirm::Reset => self.reset_profile(ui.ctx()),
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            self.config_files.confirm = None;
                        }
                    });
                }
            });

            section(ui, "app", |ui| {
                if row(ui, "Show overlay", |ui| {
                    ui.checkbox(&mut self.overlay_enabled, "")
                })
                .changed()
                {
                    self.set_overlay(self.overlay_enabled);
                }
                if row(ui, "Debug overlay", |ui| {
                    ui.checkbox(&mut self.config.hud.debug, "")
                })
                .changed()
                {
                    self.send_config_game();
                }
                if row(ui, "FPS cap", |ui| {
                    ui.add(egui::DragValue::new(&mut self.config.fps).range(30..=500))
                })
                .changed()
                {
                    self.send_config_game();
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    /// Same rule as the esp tab: the sidebar names the tab, the card does not.
    #[test]
    fn the_first_card_does_not_repeat_the_tab_name() {
        let mut harness = Harness::new("profiles-title");
        let output = harness.frame(vec![], |state, ui| state.config_tab(ui));
        let texts = painted_texts(&output);
        assert!(
            !texts.iter().any(|text| text == "PROFILES"),
            "the tab name must not be repeated as a card title; painted: {texts:?}"
        );
    }

    /// A delete is not undoable: neither the button nor the question may look
    /// like an ordinary note.
    #[test]
    fn the_delete_button_and_its_question_use_the_warning_colour() {
        let mut harness = Harness::new("profiles-danger");
        harness.state.config_files.available = vec![harness.state.config_files.current.clone()];
        let path = harness.state.config_files.current.clone();
        harness.state.config_files.confirm = Some(Confirm::Delete(path));

        let output = harness.frame(vec![], |state, ui| state.config_tab(ui));

        assert_eq!(
            painted_text_color(&output, "Delete"),
            Some(Colors::ORANGE),
            "the delete button must not look like Refresh"
        );
        let question = painted_texts(&output)
            .into_iter()
            .find(|text| text.starts_with("delete "))
            .expect("the confirm question must be painted");
        assert_eq!(
            painted_text_color(&output, &question),
            Some(Colors::ORANGE),
            "the confirm question must not look like a hint"
        );
        assert_eq!(
            painted_text_color(&output, "Yes"),
            Some(Colors::ORANGE),
            "the confirming button is the destructive one"
        );
    }

    use std::path::{Path, PathBuf};

    use crate::{
        config::{Config, NameError, write_config},
        ui::{
            color::Colors,
            gui::profiles::{load_after_delete, name_problem, validate_name},
            state::Confirm,
            test_support::{Harness, painted_text_color, painted_texts},
        },
    };

    fn existing() -> Vec<PathBuf> {
        vec![
            PathBuf::from("/cfg/hittawall.toml"),
            PathBuf::from("/cfg/mains.toml"),
        ]
    }

    #[test]
    fn a_name_is_accepted_once_it_is_free() {
        assert_eq!(
            validate_name(" fresh ", &existing(), None),
            Ok("fresh.toml".to_owned())
        );
        assert_eq!(
            validate_name("mains", &existing(), None),
            Err(NameError::Exists),
            "a taken name must be refused, not overwritten"
        );
        assert_eq!(
            validate_name("../evil", &existing(), None),
            Err(NameError::InvalidCharacter)
        );
    }

    #[test]
    fn renaming_a_profile_to_its_own_name_is_allowed() {
        let own = PathBuf::from("/cfg/mains.toml");
        assert_eq!(
            validate_name("mains", &existing(), Some(&own)),
            Ok("mains.toml".to_owned())
        );
    }

    #[test]
    fn the_name_field_stays_quiet_while_empty() {
        assert_eq!(name_problem("", &existing(), None), None);
        assert_eq!(name_problem("  ", &existing(), None), None);
        assert_eq!(name_problem("free", &existing(), None), None);
        assert_eq!(
            name_problem("mains", &existing(), None),
            Some(NameError::Exists.message())
        );
    }

    #[test]
    fn deleting_the_loaded_profile_moves_to_another_one() {
        let current = PathBuf::from("/cfg/mains.toml");
        let left = existing();

        assert_eq!(
            load_after_delete(&current, &current, &left),
            Some(PathBuf::from("/cfg/hittawall.toml")),
            "the loaded profile is gone, so load what is left"
        );
        assert_eq!(
            load_after_delete(Path::new("/cfg/hittawall.toml"), &current, &left),
            None,
            "deleting another profile must not reload anything"
        );
        assert_eq!(
            load_after_delete(&current, &current, std::slice::from_ref(&current)),
            None,
            "nothing left to load: the caller re-reads the folder, which recreates a default"
        );
    }

    #[test]
    fn loading_a_profile_brings_its_accent_colour_with_it() {
        let mut harness = Harness::new("accent-load");
        let config = Config {
            accent_color: Colors::RED,
            ..Config::default()
        };
        let path = harness.dir.join("red.toml");
        write_config(&config, &path);

        let ctx = harness.ctx.clone();
        harness.state.load_profile_from(&ctx, &path);

        assert_eq!(harness.state.config.accent_color, Colors::RED);
        assert_eq!(
            ctx.global_style().visuals.selection.bg_fill,
            Colors::RED,
            "the ui must repaint with the accent of the profile it just loaded"
        );
    }

    #[test]
    fn resetting_the_profile_puts_the_default_accent_back() {
        let mut harness = Harness::new("accent-reset");
        harness.state.config.accent_color = Colors::RED;
        let ctx = harness.ctx.clone();

        harness.state.reset_profile(&ctx);

        assert_eq!(
            ctx.global_style().visuals.selection.bg_fill,
            harness.state.config.accent_color,
            "the style must always follow the loaded config"
        );
    }

    #[test]
    fn a_profile_that_appeared_on_disk_is_never_overwritten() {
        let mut harness = Harness::new("create-clash");
        let dir = harness.dir.clone();
        // made outside the app: the list in memory knows nothing about it
        let taken = dir.join("taken.toml");
        std::fs::write(&taken, "hand written\n").expect("scratch profile");

        let error = harness
            .state
            .create_at(&dir, "taken.toml")
            .expect_err("creating over a file that is there must be refused");

        assert!(
            error.message.contains("already"),
            "the user must learn why nothing happened: {}",
            error.message
        );
        assert_eq!(
            std::fs::read_to_string(&taken).expect("scratch profile"),
            "hand written\n",
            "the other profile must keep its bytes"
        );
    }

    #[test]
    fn creating_a_profile_writes_it_when_the_disk_is_free() {
        let mut harness = Harness::new("create-ok");
        let dir = harness.dir.clone();

        let path = match harness.state.create_at(&dir, "fresh.toml") {
            Ok(path) => path,
            Err(error) => panic!("a free name must be created: {}", error.message),
        };

        assert_eq!(path, dir.join("fresh.toml"));
        assert!(path.try_exists().expect("the file system must answer"));
    }

    #[test]
    fn renaming_never_replaces_a_profile_that_appeared_on_disk() {
        let mut harness = Harness::new("rename-clash");
        let dir = harness.dir.clone();
        let from = dir.join("mine.toml");
        let taken = dir.join("taken.toml");
        write_config(&Config::default(), &from);
        std::fs::write(&taken, "hand written\n").expect("scratch profile");

        let error = harness
            .state
            .rename_at(&dir, &from, "taken.toml")
            .expect_err("renaming onto a file that is there must be refused");

        assert!(error.message.contains("already"), "{}", error.message);
        assert!(from.try_exists().expect("the file system must answer"));
        assert_eq!(
            std::fs::read_to_string(&taken).expect("scratch profile"),
            "hand written\n"
        );
    }

    #[test]
    fn renaming_a_profile_to_its_own_name_is_a_no_op() {
        let mut harness = Harness::new("rename-self");
        let dir = harness.dir.clone();
        let mine = dir.join("mine.toml");
        write_config(&Config::default(), &mine);

        match harness.state.rename_at(&dir, &mine, "mine.toml") {
            Ok(path) => assert_eq!(path, mine),
            Err(error) => panic!(
                "renaming to its own name must be a no-op: {}",
                error.message
            ),
        }
        assert!(mine.try_exists().expect("the file system must answer"));
    }

    #[test]
    fn renaming_a_profile_that_vanished_says_so() {
        let mut harness = Harness::new("rename-gone");
        let dir = harness.dir.clone();
        let gone = dir.join("gone.toml");

        let error = harness
            .state
            .rename_at(&dir, &gone, "new.toml")
            .expect_err("a file that is not there cannot be renamed");

        assert!(
            error.message.contains("no longer"),
            "the user must learn what happened: {}",
            error.message
        );
    }

    #[test]
    fn every_profile_control_and_app_setting_is_on_the_tab() {
        let mut harness = Harness::new("profiles");
        harness.state.config_files.available = existing();
        harness.state.config_files.current = PathBuf::from("/cfg/mains.toml");
        harness.state.config_files.confirm = Some(Confirm::Reset);

        let output = harness.frame(vec![], |state, ui| state.config_tab(ui));
        let texts = painted_texts(&output);

        for label in [
            "Name",
            "Create",
            "Duplicate",
            "Rename",
            "Reload",
            "Reset",
            "Open folder",
            "Refresh",
            "Delete",
            "Show overlay",
            "Debug overlay",
            "FPS cap",
        ] {
            assert!(
                texts.iter().any(|text| text == label),
                "control {label:?} is missing; painted: {texts:?}"
            );
        }
        assert!(
            texts.iter().any(|text| text.contains("mains.toml")),
            "the profile list must show the profiles it has"
        );
    }
}
