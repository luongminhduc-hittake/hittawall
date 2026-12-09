use std::{num::NonZeroU32, sync::Arc};

use egui::{Color32, Stroke, Style};
use egui_glow::glow::{self, HasContext as _};
use glutin::prelude::PossiblyCurrentGlContext;
use winit::platform::x11::{WindowAttributesExtX11, WindowType};

use crate::{font::Font, ui::color::Colors};

pub struct WindowContext {
    window: winit::window::Window,
    gl_context: glutin::context::PossiblyCurrentContext,
    _gl_display: glutin::display::Display,
    gl_surface: glutin::surface::Surface<glutin::surface::WindowSurface>,
    glow: Arc<glow::Context>,
    egui_glow: egui_glow::EguiGlow,
    clear_color: Color32,
}

impl WindowContext {
    pub fn new(
        event_loop: &winit::event_loop::ActiveEventLoop,
        overlay: bool,
        accent_color: egui::Color32,
    ) -> Self {
        use glutin::context::NotCurrentGlContext as _;
        use glutin::display::GetGlDisplay as _;
        use glutin::display::GlDisplay as _;
        use glutin::prelude::GlSurface as _;
        use winit::raw_window_handle::HasWindowHandle as _;

        let winit_window_builder = if overlay {
            winit::window::WindowAttributes::default()
                .with_decorations(false)
                .with_inner_size(winit::dpi::PhysicalSize::new(1, 1))
                .with_position(winit::dpi::PhysicalPosition::new(0, 0))
                .with_resizable(false)
                .with_transparent(true)
                .with_window_level(winit::window::WindowLevel::AlwaysOnTop)
                .with_override_redirect(true)
                .with_x11_window_type(vec![WindowType::Tooltip])
                .with_title("hittawall_overlay")
        } else {
            winit::window::WindowAttributes::default()
                .with_inner_size(winit::dpi::LogicalSize::new(750, 450))
                .with_visible(true)
                .with_title("hittawall")
        };

        let config_template_builder = if overlay {
            glutin::config::ConfigTemplateBuilder::new()
                .prefer_hardware_accelerated(Some(true))
                .with_transparency(true)
        } else {
            glutin::config::ConfigTemplateBuilder::new()
                .prefer_hardware_accelerated(Some(true))
                .with_transparency(false)
        };

        let (mut window, gl_config) =
            glutin_winit::DisplayBuilder::new() // let glutin-winit helper crate handle the complex parts of opengl context creation
                .with_preference(glutin_winit::ApiPreference::FallbackEgl) // https://github.com/emilk/egui/issues/2520#issuecomment-1367841150
                .with_window_attributes(Some(winit_window_builder.clone()))
                .build(
                    event_loop,
                    config_template_builder,
                    |mut config_iterator| {
                        config_iterator.next().expect(
                            "failed to find a matching configuration for creating glutin config",
                        )
                    },
                )
                .expect("failed to create gl_config");
        let gl_display = gl_config.display();

        let raw_window_handle = window.as_ref().map(|w| {
            w.window_handle()
                .expect("failed to get window handle")
                .as_raw()
        });
        let context_attributes =
            glutin::context::ContextAttributesBuilder::new().build(raw_window_handle);
        let fallback_context_attributes = glutin::context::ContextAttributesBuilder::new()
            .with_context_api(glutin::context::ContextApi::Gles(None))
            .build(raw_window_handle);
        let not_current_gl_context = unsafe {
            gl_display
                .create_context(&gl_config, &context_attributes)
                .unwrap_or_else(|_| {
                    gl_config
                        .display()
                        .create_context(&gl_config, &fallback_context_attributes)
                        .expect("failed to create context even with fallback attributes")
                })
        };

        // this is where the window is created, if it has not been created while searching for suitable gl_config
        let window = window.take().unwrap_or_else(|| {
            glutin_winit::finalize_window(event_loop, winit_window_builder.clone(), &gl_config)
                .expect("failed to finalize glutin window")
        });
        let (width, height): (u32, u32) = window.inner_size().into();
        let width = NonZeroU32::new(width).unwrap_or(NonZeroU32::MIN);
        let height = NonZeroU32::new(height).unwrap_or(NonZeroU32::MIN);
        let surface_attributes =
            glutin::surface::SurfaceAttributesBuilder::<glutin::surface::WindowSurface>::new()
                .build(
                    window
                        .window_handle()
                        .expect("failed to get window handle")
                        .as_raw(),
                    width,
                    height,
                );
        let gl_surface = unsafe {
            gl_display
                .create_window_surface(&gl_config, &surface_attributes)
                .unwrap()
        };
        let gl_context = not_current_gl_context.make_current(&gl_surface).unwrap();

        gl_surface
            .set_swap_interval(&gl_context, glutin::surface::SwapInterval::DontWait)
            .unwrap();

        if overlay {
            window.set_cursor_hittest(false).unwrap();
            window.set_outer_position(winit::dpi::PhysicalPosition::new(0, 0));
        }

        let glow = unsafe {
            glow::Context::from_loader_function(|s| {
                let s = std::ffi::CString::new(s)
                    .expect("failed to construct C string from string for gl proc address");

                gl_display.get_proc_address(&s)
            })
        };

        let glow = Arc::new(glow);
        let egui_glow = egui_glow::EguiGlow::new(event_loop, glow.clone(), None, None, true);
        prep_ctx(&egui_glow.egui_ctx, accent_color);

        let clear_color = if overlay {
            Color32::TRANSPARENT
        } else {
            Color32::BLACK
        };

        Self {
            window,
            gl_context,
            _gl_display: gl_display,
            gl_surface,
            glow,
            egui_glow,
            clear_color,
        }
    }

    pub fn window(&self) -> &winit::window::Window {
        &self.window
    }

    pub fn resize(&self, physical_size: winit::dpi::PhysicalSize<u32>) {
        use glutin::surface::GlSurface as _;
        let width = NonZeroU32::new(physical_size.width).unwrap_or(NonZeroU32::MIN);
        let height = NonZeroU32::new(physical_size.height).unwrap_or(NonZeroU32::MIN);
        self.gl_surface.resize(&self.gl_context, width, height);
    }

    pub fn swap_buffers(&self) -> glutin::error::Result<()> {
        use glutin::surface::GlSurface as _;
        self.gl_surface.swap_buffers(&self.gl_context)
    }

    pub fn make_current(&self) -> glutin::error::Result<()> {
        self.gl_context.make_current(&self.gl_surface)
    }

    pub fn process_event(&mut self, event: &winit::event::WindowEvent) -> egui_glow::EventResponse {
        self.egui_glow.on_window_event(&self.window, event)
    }

    pub fn process_modifier(&mut self, modifiers: egui::Modifiers, pressed: bool, repeat: bool) {
        self.egui_glow.egui_ctx.input_mut(|i| {
            i.events.push(egui::Event::Key {
                key: egui::Key::F35,
                physical_key: None,
                pressed,
                repeat,
                modifiers,
            });
        });
    }

    pub fn run(&mut self, func: impl FnMut(&mut egui::Ui)) {
        self.egui_glow.run(&self.window, func);
    }

    pub fn clear(&self) {
        let [r, g, b, a] = self.clear_color.to_normalized_gamma_f32();
        unsafe {
            self.glow.clear_color(r, g, b, a);
            self.glow.clear(glow::COLOR_BUFFER_BIT);
        }
    }

    pub fn paint(&mut self) {
        self.egui_glow.paint(&self.window);
    }

    pub fn egui(&self) -> &egui::Context {
        &self.egui_glow.egui_ctx
    }
}

impl Drop for WindowContext {
    fn drop(&mut self) {
        if self.make_current().is_ok() {
            self.egui_glow.destroy();
        }
    }
}

fn prep_ctx(ctx: &egui::Context, accent_color: egui::Color32) {
    Font::install(ctx);

    ctx.style_mut_of(egui::Theme::Dark, |style| {
        gui_style(style, accent_color);
    });
}

pub(crate) fn gui_style(style: &mut Style, accent_color: egui::Color32) {
    style.interaction.selectable_labels = false;
    // only the places with room grow: block titles, headings, mono text
    for (text_style, font) in style.text_styles.iter_mut() {
        font.size = match text_style {
            egui::TextStyle::Small => 13.0,
            egui::TextStyle::Heading => 19.0,
            egui::TextStyle::Monospace => 15.0,
            _ => 16.0,
        };
    }

    style.spacing.item_spacing = egui::vec2(8.0, 4.0);
    style.spacing.interact_size.y = 20.0;
    // one radius token for every widget, never set per widget
    style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(4);
    style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(4);
    style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(4);
    style.visuals.window_corner_radius = egui::CornerRadius::same(4);
    //style.visuals.override_text_color = Some(Color32::WHITE);

    style.visuals.window_fill = Colors::BASE;
    style.visuals.panel_fill = Colors::BASE;
    // text fields are the one inset that is lighter than the card they sit on
    // (`BASE` is above `BACKDROP`), and the stroke around them says "type here"
    style.visuals.extreme_bg_color = Colors::BASE;

    let bg_stroke = Stroke::new(1.0f32, Colors::SUBTEXT);
    let fg_stroke = Stroke::new(1.0f32, Colors::TEXT);
    let dark_stroke = Stroke::new(1.0f32, Colors::BASE);

    style.visuals.selection.bg_fill = accent_color;
    style.visuals.selection.stroke = dark_stroke;

    // one border in the whole gui, around the cards. A control separates itself
    // from the card by being lighter than it; a border on every widget is noise.
    style.visuals.widgets.active.bg_fill = Colors::HIGHLIGHT;
    style.visuals.widgets.active.bg_stroke = fg_stroke;
    style.visuals.widgets.active.fg_stroke = fg_stroke;
    style.visuals.widgets.active.weak_bg_fill = Colors::HIGHLIGHT;

    style.visuals.widgets.hovered.bg_fill = Colors::HIGHLIGHT;
    style.visuals.widgets.hovered.bg_stroke = bg_stroke;
    style.visuals.widgets.hovered.fg_stroke = fg_stroke;
    style.visuals.widgets.hovered.weak_bg_fill = Colors::HIGHLIGHT;

    style.visuals.widgets.inactive.bg_fill = Colors::HIGHLIGHT;
    style.visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    style.visuals.widgets.inactive.fg_stroke = fg_stroke;
    style.visuals.widgets.inactive.weak_bg_fill = Colors::HIGHLIGHT;

    // the card: darker than the panel, so 13pt hint text clears 4.5:1 on it
    style.visuals.widgets.noninteractive.bg_fill = Colors::BACKDROP;
    style.visuals.widgets.noninteractive.bg_stroke = bg_stroke;
    style.visuals.widgets.noninteractive.fg_stroke = fg_stroke;
    style.visuals.widgets.noninteractive.weak_bg_fill = Colors::BACKDROP;

    style.visuals.widgets.open.bg_fill = Colors::HIGHLIGHT;
    style.visuals.widgets.open.bg_stroke = bg_stroke;
    style.visuals.widgets.open.fg_stroke = fg_stroke;
    style.visuals.widgets.open.weak_bg_fill = Colors::HIGHLIGHT;
}

#[cfg(test)]
mod tests {
    use egui::{Style, TextStyle};

    use super::gui_style;
    use crate::ui::color::Colors;

    fn styled() -> Style {
        let mut style = Style::default();
        gui_style(&mut style, Colors::BLUE);
        style
    }

    fn size_of(style: &Style, text_style: TextStyle) -> f32 {
        style
            .text_styles
            .get(&text_style)
            .expect("style must exist")
            .size
    }

    #[test]
    fn text_sizes_grow_only_where_the_layout_has_room() {
        let style = styled();
        assert_eq!(size_of(&style, TextStyle::Small), 13.0);
        assert_eq!(size_of(&style, TextStyle::Body), 16.0);
        assert_eq!(size_of(&style, TextStyle::Button), 16.0);
        assert_eq!(size_of(&style, TextStyle::Heading), 19.0);
        assert_eq!(size_of(&style, TextStyle::Monospace), 15.0);
    }

    /// WCAG relative luminance, so "dim text" is a number instead of an opinion.
    fn contrast_ratio(a: egui::Color32, b: egui::Color32) -> f32 {
        fn channel(value: u8) -> f32 {
            let value = value as f32 / 255.0;
            if value <= 0.03928 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        }
        fn luminance(color: egui::Color32) -> f32 {
            0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
        }
        let (a, b) = (luminance(a), luminance(b));
        let (light, dark) = if a > b { (a, b) } else { (b, a) };
        (light + 0.05) / (dark + 0.05)
    }

    /// The hint and the card title are 13pt text, so they need 4.5:1 against the
    /// surface they sit on.
    #[test]
    fn hint_text_is_readable_on_a_card() {
        // `helpers::section` paints this fill under a card. The audit measured
        // 3.8:1 against HIGHLIGHT, a fill `Frame::group` never painted; the real
        // surface is checked here.
        let style = styled();
        assert_eq!(
            style.visuals.widgets.noninteractive.bg_fill,
            Colors::BACKDROP,
            "the card fill and the style must be the same colour"
        );
        let ratio = contrast_ratio(Colors::SUBTEXT, Colors::BACKDROP);
        assert!(
            ratio >= 4.5,
            "hint text on a card is {ratio:.2}:1, under the 4.5:1 a 13pt line needs"
        );
    }

    /// The card keeps the only border in the gui; every lower widget state drops
    /// it and separates itself by fill instead.
    #[test]
    fn only_the_card_keeps_a_border() {
        let style = styled();
        assert_ne!(
            style.visuals.widgets.noninteractive.bg_stroke,
            egui::Stroke::NONE,
            "the card still needs its edge"
        );
        assert_eq!(
            style.visuals.widgets.inactive.bg_stroke,
            egui::Stroke::NONE,
            "a resting control must not draw its own frame"
        );
        assert_ne!(
            style.visuals.widgets.inactive.bg_fill, style.visuals.widgets.noninteractive.bg_fill,
            "a control must stand out from the card by fill instead"
        );
    }

    #[test]
    fn spacing_and_one_corner_radius_come_from_the_style_tokens() {
        let style = styled();
        assert_eq!(style.spacing.item_spacing, egui::vec2(8.0, 4.0));
        assert_eq!(style.spacing.interact_size.y, 20.0);

        let widgets = &style.visuals.widgets;
        for corner in [
            widgets.inactive.corner_radius,
            widgets.hovered.corner_radius,
            widgets.active.corner_radius,
        ] {
            assert_eq!(corner, egui::CornerRadius::same(4));
        }
        assert_eq!(
            style.visuals.window_corner_radius,
            egui::CornerRadius::same(4)
        );
    }

    #[test]
    fn the_accent_colour_is_applied_to_the_selection() {
        let style = styled();
        assert_eq!(style.visuals.selection.bg_fill, Colors::BLUE);
    }
}
