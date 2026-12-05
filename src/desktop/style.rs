use egui::{
    Color32, Context, FontFamily, FontId, Frame, RichText, Stroke, TextStyle, Ui, Vec2, Visuals,
};

pub const BACKGROUND: Color32 = Color32::from_rgb(15, 23, 31);
pub const PANEL: Color32 = Color32::from_rgb(22, 33, 43);
pub const INPUT: Color32 = Color32::from_rgb(16, 26, 35);
pub const LINE: Color32 = Color32::from_rgb(48, 65, 77);
pub const TEXT: Color32 = Color32::from_rgb(230, 238, 242);
pub const MUTED: Color32 = Color32::from_rgb(156, 176, 187);
pub const ACCENT: Color32 = Color32::from_rgb(131, 224, 196);
pub const WARM: Color32 = Color32::from_rgb(242, 174, 121);
pub const COOL: Color32 = Color32::from_rgb(138, 187, 241);
pub const ERROR: Color32 = Color32::from_rgb(255, 159, 146);

pub fn install(context: &Context) {
    let mut style = (*context.style()).clone();
    style.visuals = Visuals::dark();
    style.animation_time = 0.0;
    let visuals = &mut style.visuals;
    visuals.panel_fill = BACKGROUND;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = INPUT;
    visuals.faint_bg_color = Color32::from_rgb(28, 42, 53);
    visuals.override_text_color = Some(TEXT);
    visuals.weak_text_color = Some(MUTED);
    visuals.selection.bg_fill = Color32::from_rgb(45, 98, 89);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(31, 47, 59);
    visuals.widgets.inactive.weak_bg_fill = visuals.widgets.inactive.bg_fill;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, LINE);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(43, 64, 77);
    visuals.widgets.hovered.weak_bg_fill = visuals.widgets.hovered.bg_fill;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, MUTED);
    visuals.widgets.active.bg_fill = Color32::from_rgb(49, 83, 87);
    visuals.widgets.active.weak_bg_fill = visuals.widgets.active.bg_fill;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    visuals.hyperlink_color = ACCENT;
    visuals.warn_fg_color = WARM;
    visuals.error_fg_color = ERROR;
    style.spacing.item_spacing = Vec2::new(9.0, 7.0);
    style.spacing.interact_size = Vec2::new(40.0, 25.0);
    style.spacing.scroll.floating = false;
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(13.5, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(12.0, FontFamily::Proportional),
    );
    context.set_style(style);
}

pub fn card(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(10)
        .inner_margin(15)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            content(ui);
        });
}

pub fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(18.0).strong());
}

pub fn muted(ui: &mut Ui, text: impl Into<String>) {
    ui.label(RichText::new(text).color(MUTED).size(12.5));
}

pub fn error(ui: &mut Ui, message: impl Into<String>) {
    Frame::new()
        .fill(Color32::from_rgb(49, 35, 38))
        .stroke(Stroke::new(1.0, Color32::from_rgb(107, 60, 59)))
        .corner_radius(6)
        .inner_margin(9)
        .show(ui, |ui| {
            ui.label(RichText::new(message.into()).color(ERROR));
        });
}

pub fn action(ui: &mut Ui, label: &str, enabled: bool) -> bool {
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(label).strong().color(if enabled {
            BACKGROUND
        } else {
            MUTED
        }))
        .fill(if enabled { ACCENT } else { LINE })
        .min_size(egui::vec2(0.0, 30.0)),
    )
    .clicked()
}
