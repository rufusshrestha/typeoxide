//! The settings window (`typeoxide --settings`, or click the tray icon).
//!
//! Runs as its own short-lived process: it edits `config.toml`, the daemon picks
//! changes up instantly via inotify, and closing the window frees all GUI memory.
//! egui only redraws on input, so an open-but-idle window uses no CPU.

use crate::app::xdg_open;
use crate::config::{Config, Theme};
use crate::paths::Paths;
use crate::soundpack::manage::{self, AUDIO_EXTENSIONS};
use crate::soundpack::{BUILTIN_ID, PackInfo};
use crate::uninstall;
use anyhow::Result;
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use std::fs::{File, OpenOptions};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

pub fn run() -> Result<()> {
    let paths = Paths::system();
    // Only one window. If one is open, replace it: a newly created window (with the
    // launcher's activation token) is what Wayland lets come to the front.
    let Some(_lock) = take_over_window_lock(&paths.settings_lock()) else {
        log::warn!("couldn't take over the open settings window");
        return Ok(());
    };
    let cfg = Config::load_from(&paths.config_file())?;
    // The window's app id ("typeoxide") is matched to the menu entry, which gives it
    // its name and icon in the dash/taskbar; make sure that entry exists.
    if let Err(e) = crate::autostart::install_launcher(&paths) {
        log::warn!("app menu entry: {e:#}");
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("TypeOxide")
        .with_app_id("typeoxide")
        .with_inner_size([
            if cfg!(debug_assertions) && std::env::var_os("TYPEOXIDE_SCREENSHOT_NARROW").is_some() { 500.0 } else { 560.0 },
            if cfg!(debug_assertions) && std::env::var_os("TYPEOXIDE_SCREENSHOT_TALL").is_some() { 1080.0 } else { 820.0 },
        ])
        .with_min_inner_size([500.0, 520.0])
        // Our own title bar: just maximize and close (closing returns to the tray).
        .with_decorations(false);
    if let Ok(img) = image::load_from_memory(crate::icon::APP_PNG) {
        let img = img.to_rgba8();
        let (width, height) = img.dimensions();
        viewport = viewport.with_icon(egui::IconData { rgba: img.into_raw(), width, height });
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "TypeOxide",
        options,
        Box::new(move |cc| {
            install_style(&cc.egui_ctx);
            apply_theme(&cc.egui_ctx, cfg.theme);
            Ok(Box::new(SettingsApp::new(&cc.egui_ctx, paths, cfg)))
        }),
    )
    .map_err(|e| anyhow::anyhow!("settings window: {e}"))
}

/// Take the settings-window lock, closing the window that holds it (if any).
/// The lock file holds the window process's PID. Returns the held lock.
fn take_over_window_lock(path: &std::path::Path) -> Option<File> {
    use std::io::{Read, Seek, Write};
    let mut f = OpenOptions::new().create(true).truncate(false).read(true).write(true).open(path).ok()?;
    if f.try_lock().is_err() {
        let mut pid = String::new();
        let _ = f.read_to_string(&mut pid);
        if let Ok(pid) = pid.trim().parse::<i32>()
            && uninstall::is_typeoxide(pid)
        {
            // SAFETY: plain syscall; the PID was checked to be a TypeOxide process.
            unsafe { libc::kill(pid, libc::SIGTERM) };
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while f.try_lock().is_err() {
            if std::time::Instant::now() > deadline {
                return None;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    f.set_len(0).ok()?;
    f.rewind().ok()?;
    write!(f, "{}", std::process::id()).ok()?;
    Some(f)
}

/// Is the background daemon running? (Its lock is held.)
pub fn daemon_running(paths: &Paths) -> bool {
    let Ok(f) = OpenOptions::new().write(true).open(paths.daemon_lock()) else { return false };
    matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock))
}

// --- Look and feel ---------------------------------------------------------------

/// Colours for one theme.
struct Palette {
    accent: Color32,
    accent_text: Color32,
    window: Color32,
    card: Color32,
    card_border: Color32,
    row_hover: Color32,
    text: Color32,
    weak: Color32,
    danger: Color32,
    warning: Color32,
    success: Color32,
}

const LIGHT: Palette = Palette {
    accent: Color32::from_rgb(0xc8, 0x53, 0x1e),
    accent_text: Color32::WHITE,
    window: Color32::from_rgb(0xf4, 0xf2, 0xef),
    card: Color32::WHITE,
    card_border: Color32::from_rgb(0xe4, 0xe0, 0xda),
    row_hover: Color32::from_rgb(0xf7, 0xee, 0xe7),
    text: Color32::from_rgb(0x24, 0x22, 0x20),
    weak: Color32::from_rgb(0x78, 0x72, 0x6b),
    danger: Color32::from_rgb(0xc4, 0x2b, 0x1c),
    warning: Color32::from_rgb(0xb0, 0x6a, 0x00),
    success: Color32::from_rgb(0x2e, 0x8b, 0x57),
};

const DARK: Palette = Palette {
    accent: Color32::from_rgb(0xf0, 0x89, 0x4b),
    accent_text: Color32::from_rgb(0x1f, 0x14, 0x0e),
    window: Color32::from_rgb(0x1b, 0x1b, 0x1d),
    card: Color32::from_rgb(0x26, 0x26, 0x29),
    card_border: Color32::from_rgb(0x33, 0x33, 0x37),
    row_hover: Color32::from_rgb(0x30, 0x2c, 0x2a),
    text: Color32::from_rgb(0xec, 0xea, 0xe7),
    weak: Color32::from_rgb(0x9a, 0x96, 0x91),
    danger: Color32::from_rgb(0xff, 0x6b, 0x5e),
    warning: Color32::from_rgb(0xf0, 0xb0, 0x4b),
    success: Color32::from_rgb(0x5c, 0xc4, 0x8a),
};

fn palette(ui: &egui::Ui) -> &'static Palette {
    if ui.visuals().dark_mode { &DARK } else { &LIGHT }
}

fn install_style(ctx: &egui::Context) {
    for (theme, p) in [(egui::Theme::Light, &LIGHT), (egui::Theme::Dark, &DARK)] {
        ctx.style_mut_of(theme, |style| {
            use egui::{FontId, TextStyle};
            style.text_styles = [
                (TextStyle::Heading, FontId::proportional(22.0)),
                (TextStyle::Body, FontId::proportional(14.5)),
                (TextStyle::Button, FontId::proportional(14.0)),
                (TextStyle::Small, FontId::proportional(12.0)),
                (TextStyle::Monospace, FontId::monospace(13.0)),
            ]
            .into();
            style.spacing.item_spacing = Vec2::new(10.0, 8.0);
            style.spacing.button_padding = Vec2::new(12.0, 6.0);
            style.spacing.slider_width = 230.0;
            style.spacing.interact_size.y = 28.0;

            let v = &mut style.visuals;
            v.panel_fill = p.window;
            v.window_fill = p.card;
            v.extreme_bg_color = p.window;
            v.override_text_color = Some(p.text);
            v.hyperlink_color = p.accent;
            v.selection.bg_fill = p.accent;
            v.selection.stroke = Stroke::new(1.5, p.accent_text);
            v.slider_trailing_fill = true;
            v.window_corner_radius = CornerRadius::same(14);
            v.window_stroke = Stroke::new(1.0, p.card_border);
            for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
                w.corner_radius = CornerRadius::same(8);
            }
            v.widgets.inactive.weak_bg_fill = p.window;
            v.widgets.inactive.bg_fill = p.card_border;
            v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.card_border);
            v.widgets.hovered.weak_bg_fill = p.row_hover;
            v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent);
            v.widgets.active.weak_bg_fill = p.row_hover;
            v.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
            v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.card_border);
        });
    }
}

fn apply_theme(ctx: &egui::Context, theme: Theme) {
    let pref = match theme {
        Theme::Light => egui::ThemePreference::Light,
        Theme::Dark => egui::ThemePreference::Dark,
        Theme::System => match system_prefers_dark() {
            Some(true) => egui::ThemePreference::Dark,
            Some(false) => egui::ThemePreference::Light,
            None => egui::ThemePreference::System,
        },
    };
    ctx.set_theme(pref);
}

/// The desktop's light/dark preference from the XDG settings portal
/// (GNOME, KDE and others implement it).
fn system_prefers_dark() -> Option<bool> {
    let conn = zbus::blocking::Connection::session().ok()?;
    let reply = conn
        .call_method(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.portal.Settings"),
            "ReadOne",
            &("org.freedesktop.appearance", "color-scheme"),
        )
        .ok()?;
    let value: zbus::zvariant::OwnedValue = reply.body().deserialize().ok()?;
    match u32::try_from(value).ok()? {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

/// A rounded card with a title.
fn card<R>(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let p = palette(ui);
    egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.card_border))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin { left: 18, right: 18, top: 14, bottom: 14 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title.to_uppercase()).small().strong().color(p.weak));
            ui.add_space(8.0);
            add(ui)
        })
        .inner
}

/// An iOS-style switch named `label` for screen readers. Returns a response that
/// is `changed()` when toggled.
fn switch(ui: &mut egui::Ui, on: &mut bool, label: &str) -> egui::Response {
    let size = Vec2::new(40.0, 22.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let state = *on;
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, true, state, label));
    if ui.is_rect_visible(rect) {
        let p = palette(ui);
        let t = ui.ctx().animate_bool_responsive(resp.id, *on);
        let off_bg = if ui.visuals().dark_mode { Color32::from_gray(0x4a) } else { Color32::from_gray(0xc9) };
        let bg = off_bg.lerp_to_gamma(p.accent, t);
        let bg = if ui.is_enabled() { bg } else { bg.gamma_multiply(0.4) };
        let r = rect.height() / 2.0;
        ui.painter().rect_filled(rect, r, bg);
        let x = egui::lerp((rect.left() + r)..=(rect.right() - r), t);
        ui.painter().circle_filled(egui::pos2(x, rect.center().y), r - 3.0, Color32::WHITE);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A settings row: title and description on the left, a switch on the right.
/// Vertical padding above and below each settings row.
const ROW_PAD: f32 = 6.0;
/// Gap kept between a row's text and its control.
const CONTROL_GAP: f32 = 20.0;
/// Width reserved for a switch.
const SWITCH_W: f32 = 40.0;

/// A settings row: title and wrapped description on the left, a switch on the right
/// (vertically centred). The text never runs under the switch.
fn switch_row(ui: &mut egui::Ui, on: &mut bool, title: &str, detail: &str) -> bool {
    let p = palette(ui);
    ui.add_space(ROW_PAD);
    let changed = ui
        .horizontal(|ui| {
            let text_w = (ui.available_width() - SWITCH_W - CONTROL_GAP).max(160.0);
            ui.vertical(|ui| {
                ui.set_width(text_w);
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add(egui::Label::new(title).wrap());
                ui.add(egui::Label::new(RichText::new(detail).small().color(p.weak)).wrap());
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| switch(ui, on, title).changed()).inner
        })
        .inner;
    ui.add_space(ROW_PAD);
    changed
}

/// A subtle divider between rows inside a card.
fn row_divider(ui: &mut egui::Ui) {
    let p = palette(ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, p.card_border));
}

/// Segmented control. Returns true if the value changed.
fn segmented<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let p = palette(ui);
    let mut changed = false;
    egui::Frame::new()
        .fill(p.window)
        .stroke(Stroke::new(1.0, p.card_border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for &(v, label) in options {
                    let selected = *value == v;
                    let text = if selected { RichText::new(label).color(p.accent_text) } else { RichText::new(label) };
                    let button = egui::Button::new(text)
                        .fill(if selected { p.accent } else { Color32::TRANSPARENT })
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(78.0, 26.0));
                    if ui.add(button).clicked() && !selected {
                        *value = v;
                        changed = true;
                    }
                }
            });
        });
    changed
}

fn primary_button(ui: &mut egui::Ui, text: &str, enabled: bool) -> egui::Response {
    let p = palette(ui);
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(text).color(p.accent_text)).fill(p.accent).stroke(Stroke::NONE),
    )
}

// --- Window chrome (borderless window) ------------------------------------------------

/// Which window edge (if any) a pointer position is on, for resizing.
fn resize_direction(pos: egui::Pos2, rect: egui::Rect, grip: f32) -> Option<egui::ResizeDirection> {
    use egui::ResizeDirection::*;
    if !rect.expand(0.5).contains(pos) {
        return None;
    }
    let (l, r) = (pos.x - rect.left() < grip, rect.right() - pos.x < grip);
    let (t, b) = (pos.y - rect.top() < grip, rect.bottom() - pos.y < grip);
    Some(match (l, r, t, b) {
        (true, _, true, _) => NorthWest,
        (_, true, true, _) => NorthEast,
        (true, _, _, true) => SouthWest,
        (_, true, _, true) => SouthEast,
        (true, ..) => West,
        (_, true, ..) => East,
        (_, _, true, _) => North,
        (_, _, _, true) => South,
        _ => return None,
    })
}

fn resize_cursor(dir: egui::ResizeDirection) -> egui::CursorIcon {
    use egui::{CursorIcon as C, ResizeDirection as D};
    match dir {
        D::North | D::South => C::ResizeVertical,
        D::East | D::West => C::ResizeHorizontal,
        D::NorthWest | D::SouthEast => C::ResizeNwSe,
        D::NorthEast | D::SouthWest => C::ResizeNeSw,
    }
}

/// Resize from the window edges (the window has no system frame).
fn edge_resize(ctx: &egui::Context) {
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let rect = ctx.content_rect();
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
    let Some(dir) = resize_direction(pos, rect, 6.0) else { return };
    ctx.set_cursor_icon(resize_cursor(dir));
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
    }
}

#[derive(Clone, Copy)]
enum ChromeButton {
    Maximize,
    Close,
}

/// A round title-bar button with a drawn glyph.
fn chrome_button(ui: &mut egui::Ui, kind: ChromeButton, maximized: bool) -> egui::Response {
    let p = palette(ui);
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::click());
    let hovered = resp.hovered();
    let (bg, fg) = match (kind, hovered) {
        (ChromeButton::Close, true) => (p.danger, Color32::WHITE),
        (_, true) => (p.card_border, p.text),
        _ => (p.card_border.gamma_multiply(0.55), p.text),
    };
    let painter = ui.painter();
    painter.circle_filled(rect.center(), 13.0, bg);
    let c = rect.center();
    let stroke = Stroke::new(1.5, fg);
    match kind {
        ChromeButton::Close => {
            let d = 4.5;
            painter.line_segment([c + Vec2::new(-d, -d), c + Vec2::new(d, d)], stroke);
            painter.line_segment([c + Vec2::new(-d, d), c + Vec2::new(d, -d)], stroke);
        }
        ChromeButton::Maximize if maximized => {
            // Restore: two overlapping squares.
            let back = egui::Rect::from_center_size(c + Vec2::new(1.5, -1.5), Vec2::splat(7.0));
            let front = egui::Rect::from_center_size(c + Vec2::new(-1.5, 1.5), Vec2::splat(7.0));
            painter.rect_stroke(back, 1.0, stroke, egui::StrokeKind::Middle);
            painter.rect_filled(front, 1.0, bg);
            painter.rect_stroke(front, 1.0, stroke, egui::StrokeKind::Middle);
        }
        ChromeButton::Maximize => {
            let sq = egui::Rect::from_center_size(c, Vec2::splat(9.0));
            painter.rect_stroke(sq, 1.5, stroke, egui::StrokeKind::Middle);
        }
    }
    let tip = match kind {
        ChromeButton::Close => "Close (TypeOxide keeps running in the tray)",
        ChromeButton::Maximize if maximized => "Restore",
        ChromeButton::Maximize => "Maximize",
    };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[derive(Clone, Copy)]
enum Glyph {
    Rename,
    Import,
    Delete,
    Reset,
}

/// A small round icon button; the label shows on hover.
/// `a11y` is the accessible name (e.g. "Rename Office click").
fn icon_button(ui: &mut egui::Ui, glyph: Glyph, label: &str, a11y: &str, enabled: bool) -> egui::Response {
    let p = palette(ui);
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(30.0), sense);
    let hovered = enabled && resp.hovered();
    let fg = match (glyph, hovered, enabled) {
        (_, _, false) => p.weak.gamma_multiply(0.5),
        (Glyph::Delete, true, _) => p.danger,
        (_, true, _) => p.accent,
        _ => p.weak,
    };
    let painter = ui.painter();
    if hovered {
        painter.circle_filled(rect.center(), 14.0, p.row_hover.gamma_multiply(1.6));
    }
    let c = rect.center();
    let st = Stroke::new(1.6, fg);
    let v = |x: f32, y: f32| c + Vec2::new(x, y);
    match glyph {
        Glyph::Rename => {
            // Pencil: a slanted body with a tip.
            painter.line_segment([v(-5.0, 5.0), v(4.0, -4.0)], Stroke::new(3.2, fg));
            painter.line_segment([v(2.2, -6.0), v(6.0, -2.2)], st);
            painter.add(egui::Shape::convex_polygon(vec![v(-6.5, 6.5), v(-6.0, 3.6), v(-3.6, 6.0)], fg, Stroke::NONE));
        }
        Glyph::Import => {
            // Arrow down into a tray.
            painter.line_segment([v(0.0, -6.5), v(0.0, 2.5)], st);
            painter.line_segment([v(-3.5, -1.0), v(0.0, 2.5)], st);
            painter.line_segment([v(3.5, -1.0), v(0.0, 2.5)], st);
            painter.line_segment([v(-6.0, 2.5), v(-6.0, 6.0)], st);
            painter.line_segment([v(-6.0, 6.0), v(6.0, 6.0)], st);
            painter.line_segment([v(6.0, 6.0), v(6.0, 2.5)], st);
        }
        Glyph::Reset => {
            // "↺": an arc turning counter-clockwise, gap at the top left, arrowhead at its end.
            let r = 5.5;
            let at = |deg: f32| {
                let a = deg.to_radians();
                c + Vec2::new(a.cos() * r, -a.sin() * r)
            };
            let (start, end) = (170.0f32, 470.0f32);
            let pts: Vec<egui::Pos2> = (0..=24).map(|k| at(start + (end - start) * k as f32 / 24.0)).collect();
            painter.add(egui::Shape::line(pts, st));
            let a = end.to_radians();
            let dir = Vec2::new(-a.sin(), -a.cos()); // direction of travel at the end
            let radial = Vec2::new(a.cos(), -a.sin());
            let tip = at(end);
            painter.add(egui::Shape::convex_polygon(
                vec![tip + dir * 2.6, tip - dir * 1.4 + radial * 2.6, tip - dir * 1.4 - radial * 2.6],
                fg,
                Stroke::NONE,
            ));
        }
        Glyph::Delete => {
            // Bin: lid, handle, can with two ribs.
            painter.line_segment([v(-6.0, -4.0), v(6.0, -4.0)], st);
            painter.line_segment([v(-2.0, -6.0), v(2.0, -6.0)], st);
            let can = egui::Rect::from_min_max(v(-4.5, -3.0), v(4.5, 6.5));
            painter.rect_stroke(can, 1.5, st, egui::StrokeKind::Middle);
            painter.line_segment([v(-1.5, -1.0), v(-1.5, 4.5)], Stroke::new(1.2, fg));
            painter.line_segment([v(1.5, -1.0), v(1.5, 4.5)], Stroke::new(1.2, fg));
        }
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, a11y));
    let resp = resp.on_hover_text(label);
    if enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
}

/// A slider that snaps to `default` (within `snap`) and marks it with a faint tick; a
/// "Reset" link appears while it's elsewhere. Returns `(response, committed)`: committed
/// is true when the user finished a change (released the handle, clicked, or reset).
struct SliderSpec {
    range: std::ops::RangeInclusive<u32>,
    step: u32,
    default: u32,
    /// Values this close to the default snap to it.
    snap: u32,
}

fn default_slider(
    ui: &mut egui::Ui,
    value: &mut u32,
    spec: SliderSpec,
    label: egui::Id,
    text: impl Fn(u32) -> String,
) -> (egui::Response, bool) {
    let p = palette(ui);
    let SliderSpec { range, step, default, snap } = spec;
    let (lo, hi) = (*range.start() as f64, *range.end() as f64);
    let mut v = *value as f64;
    ui.horizontal(|ui| {
        // [slider][value, right-aligned][reset icon]: fixed slots on the right so the
        // values and icons line up from row to row (and with the switches/icons in
        // other rows); the slider takes what's left.
        const VALUE_W: f32 = 64.0;
        const ICON_W: f32 = 30.0;
        // Same inset as the icons in the sound pack rows, so all icons share a column.
        const RIGHT_INSET: f32 = 10.0;
        let gap = ui.spacing().item_spacing.x;
        ui.spacing_mut().slider_width =
            (ui.available_width() - VALUE_W - ICON_W - RIGHT_INSET - 2.0 * gap).clamp(90.0, 400.0);
        let tick = ui.painter().add(egui::Shape::Noop); // drawn behind the slider
        let r = ui.add(egui::Slider::new(&mut v, lo..=hi).step_by(step as f64).show_value(false)).labelled_by(label);
        let mut committed = r.drag_stopped() || (r.changed() && !r.dragged());
        if r.changed() && (v - default as f64).abs() <= snap as f64 {
            v = default as f64; // magnetic default
        }
        *value = v.round() as u32;
        // Faint marker where the handle sits at the default value.
        let rect = r.rect;
        let x = egui::lerp(rect.x_range().shrink(rect.height() / 2.5), ((default as f64 - lo) / (hi - lo)) as f32);
        let c = rect.center().y;
        ui.painter().set(
            tick,
            egui::Shape::line_segment([egui::pos2(x, c - 8.0), egui::pos2(x, c + 8.0)], Stroke::new(2.0, p.weak.gamma_multiply(0.5))),
        );
        let r = r.on_hover_text(format!("Default: {}", text(default)));
        let row_h = ui.spacing().interact_size.y;
        ui.allocate_ui_with_layout(Vec2::new(VALUE_W, row_h), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.set_width(VALUE_W);
            ui.label(text(*value));
        });
        ui.allocate_ui_with_layout(Vec2::new(ICON_W, row_h), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.set_width(ICON_W);
            if *value != default
                && icon_button(ui, Glyph::Reset, &format!("Reset to {}", text(default)), &format!("Reset to {}", text(default)), true)
                    .clicked()
            {
                *value = default;
                committed = true;
            }
        });
        (r, committed)
    })
    .inner
}

const DONATE_URL: &str = "https://www.paypal.com/donate/?hosted_button_id=QDKYX6UD6K8T6";

/// "♥ Love TypeOxide? Buy me a coffee": a small pill button with a drawn heart (the
/// built-in font has no heart glyph).
fn donate_button(ui: &mut egui::Ui) -> egui::Response {
    let p = palette(ui);
    let label = "Love TypeOxide? Buy me a coffee";
    let galley = ui.painter().layout_no_wrap(label.to_owned(), egui::FontId::proportional(12.5), p.accent);
    let size = Vec2::new(galley.size().x + 40.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter();
    painter.rect(
        rect,
        12.0,
        if hovered { p.accent.gamma_multiply(0.18) } else { p.accent.gamma_multiply(0.08) },
        Stroke::new(1.0, p.accent.gamma_multiply(if hovered { 0.9 } else { 0.5 })),
        egui::StrokeKind::Inside,
    );
    // Heart: two circles and a triangle.
    let c = egui::pos2(rect.left() + 16.0, rect.center().y);
    let r = 3.1;
    painter.circle_filled(c + Vec2::new(-2.6, -1.4), r, p.accent);
    painter.circle_filled(c + Vec2::new(2.6, -1.4), r, p.accent);
    painter.add(egui::Shape::convex_polygon(
        vec![c + Vec2::new(-5.6, -0.4), c + Vec2::new(5.6, -0.4), c + Vec2::new(0.0, 5.6)],
        p.accent,
        Stroke::NONE,
    ));
    painter.galley(egui::pos2(rect.left() + 28.0, rect.center().y - galley.size().y / 2.0), galley, p.accent);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    resp.on_hover_text("Donate with PayPal").on_hover_cursor(egui::CursorIcon::PointingHand)
}

const REPO_URL: &str = "https://github.com/rufusshrestha/typeoxide.git";

fn on_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

/// Built-in pack plus packs in `dirs` (earlier folders win), with custom names
/// applied to imported packs (the only ones that can be renamed). `dirs[0]` is
/// TypeOxide's own folder.
fn packs_in(dirs: &[PathBuf], cfg: &Config) -> Vec<PackInfo> {
    let mut packs = crate::soundpack::list_packs(dirs);
    if let Some(own) = dirs.first() {
        crate::app::apply_custom_names(&mut packs, cfg, own);
    }
    packs
}

// --- App state -------------------------------------------------------------------

enum Job {
    /// A file or folder chosen with the picker was imported (and gets selected).
    Imported(Result<String, String>),
    /// A discovered (Mechvibes) pack was copied into TypeOxide's folder.
    Copied(String, Result<String, String>),
    Cancelled,
}

#[derive(PartialEq)]
enum Dialog {
    None,
    Delete(String),
    ResetAll,
    Uninstall,
    Uninstalled(String),
}

struct SettingsApp {
    paths: Paths,
    /// Folders searched for packs (TypeOxide's first), and which of them are Mechvibes'.
    dirs: Vec<PathBuf>,
    mechvibes_dirs: Vec<PathBuf>,
    cfg: Config,
    packs: Vec<PackInfo>,
    rename: Option<(String, String)>,
    dialog: Dialog,
    status: Option<(String, bool)>, // (message, is_error)
    job: Option<Receiver<Job>>,
    daemon_running: bool,
    logo: Option<egui::TextureHandle>,
    /// Uninstall dialog: also delete imported sound packs.
    purge: bool,
    /// Release-sound coverage per pack id: (keys with release, total keys).
    coverage: std::collections::HashMap<String, Option<(usize, usize)>>,
    /// Modification time of config.toml as last read or written by this window.
    cfg_mtime: Option<std::time::SystemTime>,
    /// Recording a new mute shortcut.
    recording: bool,
    shortcut_error: Option<String>,
    frames: u32,
}

impl SettingsApp {
    fn new(ctx: &egui::Context, paths: Paths, cfg: Config) -> Self {
        let dirs = cfg.search_dirs();
        Self::with_dirs(ctx, paths, cfg, dirs, crate::soundpack::mechvibes_dirs())
    }

    fn with_dirs(ctx: &egui::Context, paths: Paths, cfg: Config, dirs: Vec<PathBuf>, mechvibes_dirs: Vec<PathBuf>) -> Self {
        let packs = packs_in(&dirs, &cfg);
        let paths_config = paths.config_file();
        let daemon_running = daemon_running(&paths);
        let logo = image::load_from_memory(crate::icon::APP_PNG).ok().map(|img| {
            let img = img.resize(96, 96, image::imageops::FilterType::Lanczos3).to_rgba8();
            let size = [img.width() as usize, img.height() as usize];
            ctx.load_texture("logo", egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()), Default::default())
        });
        Self {
            paths,
            dirs,
            mechvibes_dirs,
            cfg,
            packs,
            rename: None,
            dialog: Dialog::None,
            status: None,
            job: None,
            daemon_running,
            logo,
            purge: false,
            coverage: std::collections::HashMap::new(),
            cfg_mtime: std::fs::metadata(paths_config).and_then(|m| m.modified()).ok(),
            recording: false,
            shortcut_error: None,
            frames: 0,
        }
    }

    fn config_mtime(&self) -> Option<std::time::SystemTime> {
        std::fs::metadata(self.paths.config_file()).and_then(|m| m.modified()).ok()
    }

    /// Pick up changes saved by someone else (the tray, the mute shortcut, an editor),
    /// so switches show the real state and our next save doesn't undo them.
    fn sync_from_disk(&mut self) {
        let mtime = self.config_mtime();
        if mtime.is_none() || mtime == self.cfg_mtime {
            return;
        }
        if let Ok(cfg) = Config::load_from(&self.paths.config_file())
            && cfg != self.cfg
        {
            self.cfg = cfg;
            self.refresh_packs();
        }
        self.cfg_mtime = mtime;
    }

    /// Show what just happened in the status bar.
    fn note(&mut self, msg: impl Into<String>) {
        self.status = Some((msg.into(), false));
    }

    fn fail(&mut self, msg: impl Into<String>) {
        self.status = Some((msg.into(), true));
    }

    fn pack_name(&self, id: &str) -> String {
        self.packs.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_else(|| id.to_owned())
    }

    /// Write the config; the daemon reloads it (and rescans packs) via inotify.
    fn save(&mut self) {
        // Custom names only exist for imported packs; drop leftovers (e.g. names given
        // to Mechvibes packs by older versions, or packs deleted outside TypeOxide).
        let own = self.user_dir();
        let imported: Vec<String> =
            self.packs.iter().filter(|p| manage::is_user_pack(p, &own)).map(|p| p.id.clone()).collect();
        self.cfg.pack_names.retain(|id, _| imported.contains(id));
        if let Err(e) = self.cfg.save_to(&self.paths.config_file()) {
            self.fail(format!("Couldn't save settings: {e:#}"));
        }
        self.cfg_mtime = self.config_mtime();
    }

    fn refresh_packs(&mut self) {
        self.packs = packs_in(&self.dirs, &self.cfg);
    }

    fn user_dir(&self) -> PathBuf {
        self.paths.soundpack_dir()
    }

    fn start_import(&mut self, ctx: &egui::Context, folder: bool) {
        let (tx, rx) = channel();
        let dest = self.user_dir();
        let ctx = ctx.clone();
        // The portal dialog blocks, so keep it off the UI thread.
        std::thread::spawn(move || {
            let picked = if folder {
                rfd::FileDialog::new().set_title("Import soundpack folder").pick_folder()
            } else {
                let mut exts: Vec<&str> = vec!["zip"];
                exts.extend(AUDIO_EXTENSIONS);
                rfd::FileDialog::new()
                    .set_title("Import soundpack or sound")
                    .add_filter("Soundpacks and sounds", &exts)
                    .add_filter("Mechvibes soundpack (.zip)", &["zip"])
                    .add_filter("Single sound", AUDIO_EXTENSIONS)
                    .pick_file()
            };
            let job = match picked {
                None => Job::Cancelled,
                Some(p) => Job::Imported(manage::import(&p, &dest).map_err(|e| format!("{e:#}"))),
            };
            let _ = tx.send(job);
            ctx.request_repaint();
        });
        self.job = Some(rx);
        self.status = Some(("Choose a soundpack (.zip or folder) or a sound file…".into(), false));
    }

    fn poll_job(&mut self) {
        let Some(rx) = &self.job else { return };
        let Ok(job) = rx.try_recv() else { return };
        self.job = None;
        match job {
            Job::Cancelled => self.note("Import cancelled"),
            Job::Imported(Ok(id)) => {
                self.cfg.soundpack = id;
                self.save();
                self.refresh_packs();
                let name = self.packs.iter().find(|p| p.id == self.cfg.soundpack).map(|p| p.name.clone());
                self.status = Some((format!("Imported \"{}\"", name.unwrap_or_default()), false));
            }
            Job::Imported(Err(e)) => self.status = Some((format!("Import failed: {e}"), true)),
            Job::Copied(name, Ok(_)) => {
                self.save(); // tells the daemon to rescan; the copy replaces the original
                self.refresh_packs();
                self.status = Some((format!("Imported \"{name}\" into TypeOxide. You can now rename or delete it."), false));
            }
            Job::Copied(name, Err(e)) => self.status = Some((format!("Couldn't import \"{name}\": {e}"), true)),
        }
    }

    /// Copy a Mechvibes pack into TypeOxide's own folder, in the background.
    fn import_discovered(&mut self, ctx: &egui::Context, info: PackInfo) {
        let (tx, rx) = channel();
        let dest = self.user_dir();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = manage::import_discovered(&info, &dest).map_err(|e| format!("{e:#}"));
            let _ = tx.send(Job::Copied(info.name.clone(), result));
            ctx.request_repaint();
        });
        self.job = Some(rx);
        self.status = Some(("Importing…".into(), false));
    }

    /// Back to the initial settings. Imported packs (files) and their names, and any
    /// extra pack folders from the config file, are kept.
    fn reset_all(&mut self, ctx: &egui::Context) {
        let keep_names = std::mem::take(&mut self.cfg.pack_names);
        let keep_dirs = std::mem::take(&mut self.cfg.soundpack_dirs);
        self.cfg = Config { pack_names: keep_names, soundpack_dirs: keep_dirs, ..Config::default() };
        self.recording = false;
        self.shortcut_error = None;
        self.rename = None;
        apply_theme(ctx, self.cfg.theme);
        self.save();
        self.refresh_packs();
        self.note("All settings reset to their defaults");
    }

    /// Delete a pack TypeOxide owns (imported). Mechvibes packs have no Delete.
    fn delete_pack(&mut self, id: &str) {
        let Some(info) = self.packs.iter().find(|p| p.id == id).cloned() else { return };
        match manage::delete(&info, &self.user_dir()) {
            Ok(()) => {
                // Gone completely from TypeOxide, custom name included; a Mechvibes
                // original with the same id shows under its own name again.
                self.cfg.pack_names.remove(id);
                self.refresh_packs();
                // If a Mechvibes original with this id exists it takes over again
                // (same id), so only fall back to the built-in sound if it's gone.
                if self.cfg.soundpack == id && !self.packs.iter().any(|p| p.id == id) {
                    self.cfg.soundpack = BUILTIN_ID.into();
                }
                self.save(); // also tells the daemon to rescan
                self.status = Some((format!("Deleted \"{}\"", info.name), false));
            }
            Err(e) => self.status = Some((format!("Delete failed: {e:#}"), true)),
        }
    }

    /// Latest action (always visible), copyright and version.
    fn ui_footer(&mut self, ui: &mut egui::Ui) {
        let p = palette(ui);
        let (msg, color) = match &self.status {
            Some((m, true)) => (m.as_str(), p.danger),
            Some((m, false)) => (m.as_str(), p.text),
            None => ("Ready", p.weak),
        };
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
            let dot_color = if matches!(self.status, Some((_, true))) { p.danger } else { p.accent };
            ui.painter().circle_filled(dot.center(), 3.5, dot_color);
            ui.add(egui::Label::new(RichText::new(msg).color(color)).truncate());
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(RichText::new("© Rufus Shrestha · MIT License ·").small().color(p.weak));
            if ui.link(RichText::new("GitHub").small()).on_hover_text(REPO_URL).clicked() {
                xdg_open(REPO_URL);
                self.note("Opening the TypeOxide page on GitHub in your browser");
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION"))).small().color(p.weak));
            });
        });
        ui.add_space(6.0);
        ui.vertical_centered(|ui| {
            if donate_button(ui).clicked() {
                xdg_open(DONATE_URL);
                self.note("Opening PayPal in your browser. Thank you!");
            }
        });
        ui.add_space(2.0);
    }

    fn ui_header(&mut self, ui: &mut egui::Ui) {
        let p = palette(ui);
        let ctx = ui.ctx().clone();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        // The whole header is the title bar: drag to move, double-click to maximize.
        let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0), egui::Sense::hover());
        let drag = ui.interact(bar, egui::Id::unique("titlebar"), egui::Sense::click_and_drag());
        if drag.double_clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        } else if drag.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        let layout = egui::Layout::left_to_right(egui::Align::Center);
        ui.scope_builder(egui::UiBuilder::new().max_rect(bar).layout(layout), |ui| {
            if let Some(logo) = &self.logo {
                ui.add(egui::Image::new(logo).fit_to_exact_size(Vec2::splat(44.0)));
            }
            ui.vertical(|ui| {
                ui.add_space(4.0);
                ui.heading("TypeOxide");
                ui.label(RichText::new("Mechanical keyboard sounds").color(p.weak));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if chrome_button(ui, ChromeButton::Close, maximized).clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                if chrome_button(ui, ChromeButton::Maximize, maximized).clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                }
                ui.add_space(14.0);
                let tip = format!("Shortcut: {}", self.cfg.mute_shortcut);
                if switch(ui, &mut self.cfg.enabled, "Sounds on").on_hover_text(tip).changed() {
                    self.save();
                    self.note(if self.cfg.enabled { "Sounds on" } else { "Sounds muted" });
                }
                let (text, color) = if self.cfg.enabled { ("Sounds on", p.accent) } else { ("Muted", p.weak) };
                ui.label(RichText::new(text).strong().color(color));
            });
        });
        if !self.daemon_running {
            ui.add_space(6.0);
            egui::Frame::new()
                .fill(p.warning.gamma_multiply(0.14))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("TypeOxide isn't running in the background.").color(p.warning));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if primary_button(ui, "Start", true).clicked() {
                                start_daemon();
                                self.daemon_running = true;
                                self.note("Started TypeOxide in the background");
                            }
                        });
                    });
                });
        }
    }

    fn ui_packs(&mut self, ui: &mut egui::Ui) {
        let p = palette(ui);
        let user_dir = self.user_dir();
        let mechvibes_dirs = self.mechvibes_dirs.clone();
        let busy = self.job.is_some();
        let mut select = None;
        let mut start_rename = None;
        let mut finish_rename = None;
        let mut cancel_rename = false;
        let mut ask_delete = None;
        let mut import_pack = None;

        egui::ScrollArea::vertical().id_salt("packs").max_height(280.0).auto_shrink([false, true]).show(ui, |ui| {
            for pack in &self.packs {
                let selected = self.cfg.soundpack == pack.id;
                let origin = manage::origin(pack, &user_dir, &mechvibes_dirs);
                // Background goes behind the row's widgets; filled in once we know the row's size.
                let bg = ui.painter().add(egui::Shape::Noop);
                let row = egui::Frame::new().inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if let Some((id, text)) = self.rename.as_mut()
                        && *id == pack.id
                    {
                        ui.horizontal(|ui| {
                            let label = ui.label("Name");
                            let resp = ui.add(egui::TextEdit::singleline(text).desired_width(230.0)).labelled_by(label.id);
                            resp.request_focus();
                            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if primary_button(ui, "Save", true).clicked() || enter {
                                finish_rename = Some((pack.id.clone(), text.trim().to_owned()));
                            }
                            if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                cancel_rename = true;
                            }
                        });
                        return None;
                    }
                    ui.horizontal(|ui| {
                        // Action buttons first (right-aligned), so the name gets the remaining width.
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            match origin {
                                manage::Origin::Imported => {
                                    if icon_button(ui, Glyph::Delete, "Delete", &format!("Delete {}", pack.name), true).clicked() {
                                        ask_delete = Some(pack.id.clone());
                                    }
                                }
                                manage::Origin::Mechvibes => {
                                    if icon_button(ui, Glyph::Import, "Import into TypeOxide", &format!("Import {}", pack.name), !busy).clicked() {
                                        import_pack = Some(pack.clone());
                                    }
                                }
                                manage::Origin::BuiltIn | manage::Origin::Folder => {}
                            }
                            if origin == manage::Origin::Imported
                                && icon_button(ui, Glyph::Rename, "Rename", &format!("Rename {}", pack.name), true).clicked()
                            {
                                start_rename = Some((pack.id.clone(), pack.name.clone()));
                            }
                            // Left part: selection dot, name and origin. Clicking it selects the pack.
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                let left = ui
                                    .scope(|ui| {
                                        let (dot, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                                        let c = dot.center();
                                        if selected {
                                            ui.painter().circle_filled(c, 7.0, p.accent);
                                            ui.painter().circle_filled(c, 3.0, p.accent_text);
                                        } else {
                                            ui.painter().circle_stroke(c, 6.5, Stroke::new(1.5, p.weak));
                                        }
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 1.0;
                                            let name = if selected { RichText::new(&pack.name).strong() } else { RichText::new(&pack.name) };
                                            ui.add(egui::Label::new(name).truncate().selectable(false));
                                            let folder = pack.path.as_ref().and_then(|x| x.parent()).map(|d| d.display().to_string());
                                            let (text, color) = match origin {
                                                manage::Origin::BuiltIn => ("Synthesized, built in".to_owned(), p.weak),
                                                manage::Origin::Imported => ("Imported to TypeOxide".to_owned(), p.success),
                                                manage::Origin::Mechvibes => ("Discovered from Mechvibes".to_owned(), p.weak),
                                                manage::Origin::Folder => (format!("From {}", folder.clone().unwrap_or_default()), p.weak),
                                            };
                                            ui.add(egui::Label::new(RichText::new(text).small().color(color)).truncate().selectable(false));
                                        });
                                        ui.allocate_space(Vec2::new(ui.available_width(), 0.0));
                                    })
                                    .response;
                                let left = left.interact(egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                                Some(left)
                            })
                            .inner
                        })
                        .inner
                    })
                    .inner
                });
                let hovered = row.inner.as_ref().is_some_and(|r| r.hovered());
                if row.inner.as_ref().is_some_and(|r| r.clicked()) && !selected {
                    select = Some(pack.id.clone());
                }
                let fill = if selected {
                    p.accent.gamma_multiply(0.12)
                } else if hovered {
                    p.row_hover
                } else {
                    Color32::TRANSPARENT
                };
                ui.painter().set(bg, egui::Shape::rect_filled(row.response.rect, 10.0, fill));
            }
        });

        if let Some(id) = select {
            let name = self.pack_name(&id);
            self.cfg.soundpack = id;
            self.save();
            self.note(format!("Loaded sound pack \"{name}\""));
        }
        if start_rename.is_some() {
            self.rename = start_rename;
        }
        if cancel_rename {
            self.rename = None;
            self.note("Rename cancelled");
        }
        if let Some((id, name)) = finish_rename {
            self.rename = None;
            let old = self.pack_name(&id);
            let original = crate::soundpack::list_packs(&self.dirs)
                .into_iter()
                .find(|p| p.id == id)
                .map(|p| p.name);
            if name.is_empty() || Some(&name) == original.as_ref() {
                self.cfg.pack_names.remove(&id);
            } else {
                self.cfg.pack_names.insert(id.clone(), name);
            }
            self.save();
            self.refresh_packs();
            let new = self.pack_name(&id);
            if new == old {
                self.note(format!("\"{new}\" kept its name"));
            } else {
                self.note(format!("Renamed \"{old}\" to \"{new}\""));
            }
        }
        if let Some(id) = ask_delete {
            self.dialog = Dialog::Delete(id);
        }
        if let Some(info) = import_pack {
            self.import_discovered(ui.ctx(), info);
        }

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if primary_button(ui, "Import…", !busy)
                .on_hover_text("A Mechvibes .zip, or a single .ogg / .mp3 / .wav / .flac sound")
                .clicked()
            {
                self.start_import(ui.ctx(), false);
            }
            if ui.add_enabled(!busy, egui::Button::new("Import folder…")).clicked() {
                self.start_import(ui.ctx(), true);
            }
            if ui.button("Open folder").on_hover_text("Where imported soundpacks are stored").clicked() {
                let dir = self.user_dir();
                let _ = std::fs::create_dir_all(&dir);
                xdg_open(&dir);
                self.note(format!("Opened {}", dir.display()));
            }
        });
    }

    fn ui_sound(&mut self, ui: &mut egui::Ui) {
        let p = palette(ui);
        let defaults = Config::default();
        // Label column of fixed width, then an adaptive slider.
        let label_col = |ui: &mut egui::Ui, text: &str| {
            ui.allocate_ui_with_layout(Vec2::new(104.0, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_width(104.0);
                ui.label(text).id
            })
            .inner
        };
        ui.add_space(ROW_PAD);
        ui.horizontal(|ui| {
            let label = label_col(ui, "Volume");
            let mut volume = self.cfg.volume as u32;
            let spec = SliderSpec { range: 0..=100, step: 1, default: defaults.volume as u32, snap: 2 };
            let (_, done) = default_slider(ui, &mut volume, spec, label, |v| format!("{v}%"));
            self.cfg.volume = volume as u8;
            if done {
                self.save();
                self.note(format!("Volume set to {}%", self.cfg.volume));
            }
        });
        ui.add_space(ROW_PAD * 2.0);
        ui.horizontal(|ui| {
            let label = label_col(ui, "Sound length");
            let length = |ms: u32| if ms == 0 { "Original".to_owned() } else { format!("{ms} ms") };
            let spec = SliderSpec { range: 0..=300, step: 10, default: defaults.max_duration_ms, snap: 10 };
            let (_, done) = default_slider(ui, &mut self.cfg.max_duration_ms, spec, label, length);
            if done {
                self.save();
                self.note(format!("Sound length set to {}", length(self.cfg.max_duration_ms)));
            }
        });
        ui.add_space(ROW_PAD);
        row_divider(ui);
        // What the selected pack offers on key up.
        let selected = self.packs.iter().find(|pk| pk.id == self.cfg.soundpack).cloned();
        let coverage = selected.as_ref().and_then(|pk| {
            *self.coverage.entry(pk.id.clone()).or_insert_with(|| manage::release_coverage(pk))
        });
        let name = selected.map(|pk| pk.name).unwrap_or_default();
        let fill = self.cfg.fill_release_sounds;
        let (detail, missing) = match coverage {
            Some((0, _)) if fill => (format!("\"{name}\" has no release sounds, so TypeOxide's are used"), false),
            Some((0, _)) => (format!("\"{name}\" has no release sounds"), true),
            Some((n, total)) if n < total && fill => {
                (format!("\"{name}\" has release sounds for {n} of {total} keys; TypeOxide's fill in the rest"), false)
            }
            Some((n, total)) if n < total => (format!("\"{name}\" has release sounds for only {n} of {total} keys"), true),
            _ => ("Also click when a key comes back up".to_owned(), false),
        };
        if switch_row(ui, &mut self.cfg.keyup_sounds, "Key release sounds", &detail) {
            self.save();
            self.note(format!("Key release sounds {}", on_off(self.cfg.keyup_sounds)));
        }
        if missing && self.cfg.keyup_sounds {
            ui.add(egui::Label::new(RichText::new("Turn on \"Fill in missing release sounds\" below to hear one on every key.").small().color(p.warning)).wrap());
        }
        row_divider(ui);
        let keyup = self.cfg.keyup_sounds;
        let changed = ui
            .add_enabled_ui(keyup, |ui| {
                switch_row(
                    ui,
                    &mut self.cfg.fill_release_sounds,
                    "Fill in missing release sounds",
                    "Use TypeOxide's release sound for keys the pack has none for",
                )
            })
            .inner;
        if changed {
            self.save();
            self.note(format!("Fill in missing release sounds {}", on_off(self.cfg.fill_release_sounds)));
        }
        let _ = p;
    }

    fn ui_behaviour(&mut self, ui: &mut egui::Ui) {
        let p = palette(ui);
        let mut changed = None;
        if switch_row(ui, &mut self.cfg.autostart, "Start at login", "Run quietly in the background after you sign in") {
            changed = Some(format!("Start at login {}", on_off(self.cfg.autostart)));
        }
        row_divider(ui);
        if switch_row(ui, &mut self.cfg.mute_on_mic, "Mute during calls", "Pause while any app uses a microphone (built-in and USB)") {
            changed = Some(format!("Mute during calls {}", on_off(self.cfg.mute_on_mic)));
        }
        row_divider(ui);
        if switch_row(ui, &mut self.cfg.mute_hotkey, "Mute shortcut", "Turn sounds on and off from anywhere") {
            changed = Some(format!("Mute shortcut ({}) {}", self.cfg.mute_shortcut, on_off(self.cfg.mute_hotkey)));
        }
        let mut changed_msg_cancel = false;
        let mut recording_started = false;
        if self.cfg.mute_hotkey {
            ui.horizontal(|ui| {
                ui.add_space(14.0);
                ui.label(RichText::new("Shortcut").color(p.weak));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.recording {
                        if ui.button("Cancel").clicked() {
                            self.recording = false;
                            self.shortcut_error = None;
                            changed_msg_cancel = true;
                        }
                        let b = egui::Button::new(RichText::new("Press keys…").color(p.accent_text)).fill(p.accent).stroke(Stroke::NONE);
                        ui.add(b);
                    } else {
                        let current = self.cfg.mute_shortcut.clone();
                        let r = ui.add(egui::Button::new(RichText::new(&current).monospace()).min_size(Vec2::new(120.0, 28.0)));
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Mute shortcut: {current}")));
                        if r.on_hover_text("Click, then press a new shortcut (Esc to cancel)").clicked() {
                            self.recording = true;
                            self.shortcut_error = None;
                            recording_started = true;
                        }
                    }
                });
            });
            if let Some(err) = &self.shortcut_error {
                ui.add_space(4.0);
                ui.add(egui::Label::new(RichText::new(err).small().color(p.danger)).wrap());
            }
            ui.add_space(ROW_PAD);
        }
        if let Some(msg) = changed {
            self.save();
            self.note(msg);
        }
        if recording_started {
            self.note("Press the new shortcut (Esc to cancel)");
        }
        if changed_msg_cancel {
            self.note("Shortcut unchanged");
        }
    }

    /// While recording, take the next key press with Ctrl/Alt as the new shortcut.
    fn capture_shortcut(&mut self, ctx: &egui::Context) {
        if !self.recording {
            return;
        }
        let pressed = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                _ => None,
            })
        });
        let Some((key, mods)) = pressed else { return };
        if key == egui::Key::Escape {
            self.recording = false;
            self.shortcut_error = None;
            self.note("Shortcut unchanged");
            return;
        }
        let mut text = String::new();
        if mods.ctrl {
            text += "Ctrl+";
        }
        if mods.alt {
            text += "Alt+";
        }
        if mods.shift {
            text += "Shift+";
        }
        text += key.name();
        match crate::shortcut::Shortcut::parse(&text) {
            Ok(sc) => {
                self.cfg.mute_shortcut = sc.to_string();
                self.recording = false;
                self.shortcut_error = None;
                self.save();
                self.note(format!("Mute shortcut is now {}", self.cfg.mute_shortcut));
            }
            Err(_) => {
                self.shortcut_error = Some(format!("{text} won't work: hold Ctrl or Alt, then press a letter, number or F-key."));
            }
        }
    }

    fn ui_appearance(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Theme").on_hover_text("System follows your desktop's light/dark setting");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Right-to-left: list the options reversed so they read System, Light, Dark.
                let mut theme = self.cfg.theme;
                if segmented(ui, &mut theme, &[(Theme::Dark, "Dark"), (Theme::Light, "Light"), (Theme::System, "System")])
                {
                    self.cfg.theme = theme;
                    apply_theme(ui.ctx(), theme);
                    self.save();
                    let name = match theme {
                        Theme::System => "System",
                        Theme::Light => "Light",
                        Theme::Dark => "Dark",
                    };
                    self.note(format!("Theme set to {name}"));
                }
            });
        });
    }

    fn ui_dialogs(&mut self, ctx: &egui::Context) {
        let danger = if ctx.global_style().visuals.dark_mode { DARK.danger } else { LIGHT.danger };
        let danger_button = |ui: &mut egui::Ui, text: &str| {
            ui.add(egui::Button::new(RichText::new(text).color(Color32::WHITE)).fill(danger).stroke(Stroke::NONE)).clicked()
        };
        match &self.dialog {
            Dialog::None => {}
            Dialog::Delete(id) => {
                let id = id.clone();
                let name = self.packs.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default();
                let mut close = false;
                let mut confirm = false;
                egui::Modal::new(egui::Id::unique("delete")).show(ctx, |ui| {
                    ui.set_width(360.0);
                    ui.heading("Delete sound pack?");
                    ui.add_space(4.0);
                    ui.label(format!("\"{name}\" will be deleted from your computer."));
                    ui.add_space(12.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        confirm = danger_button(ui, "Delete");
                        close = ui.button("Cancel").clicked();
                    });
                });
                if confirm {
                    self.delete_pack(&id);
                }
                if close {
                    self.note("Delete cancelled");
                }
                if confirm || close {
                    self.dialog = Dialog::None;
                }
            }
            Dialog::ResetAll => {
                let mut close = false;
                let mut confirm = false;
                egui::Modal::new(egui::Id::unique("reset_all")).show(ctx, |ui| {
                    ui.set_width(380.0);
                    ui.heading("Reset all settings?");
                    ui.add_space(4.0);
                    ui.add(egui::Label::new("Sound pack, volume, sound length, release sounds, start at login, mute options, shortcut and theme go back to how they were when TypeOxide was installed.").wrap());
                    ui.add_space(4.0);
                    ui.add(egui::Label::new(RichText::new("Imported sound packs and their names are kept.").small()).wrap());
                    ui.add_space(12.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        confirm = danger_button(ui, "Reset");
                        close = ui.button("Cancel").clicked();
                    });
                });
                if confirm {
                    self.reset_all(ctx);
                }
                if close {
                    self.note("Reset cancelled");
                }
                if confirm || close {
                    self.dialog = Dialog::None;
                }
            }
            Dialog::Uninstall => {
                let kept = uninstall::user_packs(&self.paths).len();
                let mut close = false;
                let mut confirm = false;
                let mut purge = self.purge;
                egui::Modal::new(egui::Id::unique("uninstall")).show(ctx, |ui| {
                    ui.set_width(380.0);
                    ui.heading("Uninstall TypeOxide?");
                    ui.add_space(4.0);
                    ui.label("This stops TypeOxide and removes its settings, start-at-login and menu entries, and the program itself.");
                    ui.add_space(4.0);
                    ui.add_space(6.0);
                    let packs = if kept == 1 { "1 imported sound pack".to_owned() } else { format!("{kept} imported sound packs") };
                    ui.checkbox(&mut purge, format!("Also delete all data, including {packs}"));
                    if purge || kept == 0 {
                        ui.label(RichText::new("Nothing will be left behind.").small());
                    } else {
                        ui.label(RichText::new(format!("Your sound packs stay in {}.", self.paths.soundpack_dir().display())).small());
                    }
                    ui.add_space(12.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        confirm = danger_button(ui, "Uninstall");
                        close = ui.button("Cancel").clicked();
                    });
                });
                self.purge = purge;
                if close {
                    self.dialog = Dialog::None;
                    self.purge = false;
                    self.note("Uninstall cancelled");
                }
                if confirm {
                    let exe = std::env::current_exe().ok();
                    let msg = match uninstall::uninstall(&self.paths, exe.as_deref(), self.purge) {
                        Ok(r) => summarize(&r),
                        Err(e) => format!("Uninstall failed: {e:#}"),
                    };
                    self.dialog = Dialog::Uninstalled(msg);
                }
            }
            Dialog::Uninstalled(msg) => {
                let msg = msg.clone();
                egui::Modal::new(egui::Id::unique("done")).show(ctx, |ui| {
                    ui.set_width(380.0);
                    ui.heading("TypeOxide was uninstalled");
                    ui.add_space(4.0);
                    ui.label(msg);
                    ui.add_space(12.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Close").clicked() {
                            // Nothing must be written after this point (no config save on exit).
                            std::process::exit(0);
                        }
                    });
                });
            }
        }
    }
}

fn summarize(r: &uninstall::Report) -> String {
    let mut s = String::new();
    if !r.kept.is_empty() {
        s += &format!("Kept {} imported sound pack(s).\n", r.kept.len());
    }
    if let Some(note) = &r.binary_note {
        s += note;
        s.push('\n');
    }
    for p in &r.problems {
        s += &format!("Couldn't remove {p}\n");
    }
    if s.is_empty() { "Everything was removed.".into() } else { s }
}

fn start_daemon() {
    if let Ok(exe) = std::env::current_exe() {
        // Detach: the daemon outlives this window.
        let _ = std::process::Command::new(exe)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    }
}

impl eframe::App for SettingsApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

impl SettingsApp {
    fn draw(&mut self, ui: &mut egui::Ui) {
        self.sync_from_disk();
        self.poll_job();
        let ctx = ui.ctx().clone();
        let p = palette(ui);
        self.capture_shortcut(&ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.window).inner_margin(Margin { left: 18, right: 8, top: 10, bottom: 12 }))
            .show(ui, |ui| {
                // Title bar stays put; only the content below scrolls.
                ui.scope(|ui| {
                    ui.set_max_width(ui.available_width() - 10.0);
                    self.ui_header(ui);
                });
                ui.add_space(12.0);
                // Fixed footer: latest action, then copyright and version.
                egui::Panel::bottom("footer")
                    .frame(egui::Frame::new().inner_margin(Margin { left: 0, right: 10, top: 8, bottom: 0 }))
                    .show_separator_line(true)
                    .show(ui, |ui| self.ui_footer(ui));
                ui.style_mut().spacing.scroll = egui::style::ScrollStyle::solid();
                // Stop short of the footer so content never touches its divider.
                const FOOTER_GAP: f32 = 12.0;
                let scroll_height = (ui.available_height() - FOOTER_GAP).max(0.0);
                let scroll = egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(scroll_height).show(ui, |ui| {
                    // Leave a gutter so content never runs under the scroll bar.
                    egui::Frame::new().inner_margin(Margin { left: 0, right: 10, top: 0, bottom: 8 }).show(ui, |ui| {
                        const CARD_GAP: f32 = 14.0;
                        card(ui, "Sound pack", |ui| self.ui_packs(ui));
                        ui.add_space(CARD_GAP);
                        card(ui, "Sound", |ui| self.ui_sound(ui));
                        ui.add_space(CARD_GAP);
                        card(ui, "Behaviour", |ui| self.ui_behaviour(ui));
                        ui.add_space(CARD_GAP);
                        card(ui, "Appearance", |ui| self.ui_appearance(ui));
                        ui.add_space(8.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let b = egui::Button::new(RichText::new("Uninstall…").color(p.danger)).fill(Color32::TRANSPARENT).stroke(Stroke::NONE);
                            if ui.add(b).on_hover_text("Remove TypeOxide from this computer").clicked() {
                                self.purge = false;
                                self.dialog = Dialog::Uninstall;
                            }
                            let b = egui::Button::new(RichText::new("Reset all settings…").color(p.weak)).fill(Color32::TRANSPARENT).stroke(Stroke::NONE);
                            if ui.add(b).on_hover_text("Go back to the initial settings").clicked() {
                                self.dialog = Dialog::ResetAll;
                            }
                        });
                    });
                });
                // Soft fade at the bottom while there's more to scroll to.
                let more_below = scroll.state.clamped_offset().y + scroll.inner_rect.height() < scroll.content_size.y - 1.0;
                if more_below {
                    let r = scroll.inner_rect;
                    let fade = egui::Rect::from_min_max(egui::pos2(r.left(), r.bottom() - 18.0), egui::pos2(r.right() - 10.0, r.bottom()));
                    let mut mesh = egui::Mesh::default();
                    let (top, bottom) = (p.window.gamma_multiply(0.0), p.window);
                    mesh.colored_vertex(fade.left_top(), top);
                    mesh.colored_vertex(fade.right_top(), top);
                    mesh.colored_vertex(fade.right_bottom(), bottom);
                    mesh.colored_vertex(fade.left_bottom(), bottom);
                    mesh.add_triangle(0, 1, 2);
                    mesh.add_triangle(0, 2, 3);
                    ui.painter().add(egui::Shape::mesh(mesh));
                }
            });
        self.ui_dialogs(&ctx);
        // Borderless window: draw a hairline frame and handle edge resizing.
        if !ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            let border = if ctx.global_style().visuals.dark_mode { DARK.card_border } else { LIGHT.card_border };
            ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("frame")))
                .rect_stroke(ctx.content_rect(), 0.0, Stroke::new(1.0, border), egui::StrokeKind::Inside);
        }
        edge_resize(&ctx);
        self.frames += 1;
        #[cfg(debug_assertions)]
        debug_screenshot(&ctx, self.frames);
    }
}

/// Development aid: `TYPEOXIDE_SCREENSHOT=out.png typeoxide --settings` saves the
/// window as a PNG and exits (Wayland compositors don't allow external capture).
#[cfg(debug_assertions)]
fn debug_screenshot(ctx: &egui::Context, frame: u32) {
    let Ok(path) = std::env::var("TYPEOXIDE_SCREENSHOT") else { return };
    if frame < 3 {
        ctx.request_repaint();
        return;
    }
    if frame == 3 {
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
            let rgba: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
            let _ = image::save_buffer(&path, &rgba, img.size[0] as u32, img.size[1] as u32, image::ColorType::Rgba8);
            std::process::exit(0);
        })));
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{ResizeDirection as D, pos2, Rect};

    #[test]
    fn edges_and_corners_resize() {
        let r = Rect::from_min_max(pos2(0.0, 0.0), pos2(500.0, 700.0));
        assert_eq!(resize_direction(pos2(250.0, 350.0), r, 6.0), None, "middle");
        assert_eq!(resize_direction(pos2(2.0, 350.0), r, 6.0), Some(D::West));
        assert_eq!(resize_direction(pos2(498.0, 350.0), r, 6.0), Some(D::East));
        assert_eq!(resize_direction(pos2(250.0, 1.0), r, 6.0), Some(D::North));
        assert_eq!(resize_direction(pos2(250.0, 699.0), r, 6.0), Some(D::South));
        assert_eq!(resize_direction(pos2(1.0, 1.0), r, 6.0), Some(D::NorthWest));
        assert_eq!(resize_direction(pos2(499.0, 699.0), r, 6.0), Some(D::SouthEast));
        assert_eq!(resize_direction(pos2(-20.0, 350.0), r, 6.0), None, "outside");
    }

    use egui_kittest::kittest::Queryable;

    struct Fixture {
        _tmp: tempfile::TempDir,
        paths: Paths,
        mech: PathBuf,
    }

    /// A Mechvibes folder with one pack, TypeOxide's own folder with one imported pack.
    fn fixture() -> Fixture {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::from_bases(&tmp.path().join("config"), &tmp.path().join("data"), &tmp.path().join("run"));
        let mech = tmp.path().join("mechvibes");
        let pack = |dir: &std::path::Path, id: &str, name: &str| {
            let d = dir.join(id);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("click.wav"), crate::soundpack::tests::wav(100)).unwrap();
            std::fs::write(
                d.join("config.json"),
                format!(r#"{{"name":"{name}","audio_file":"click.wav","definitions":{{"KeyA":{{"timing":[[0,50]]}}}}}}"#),
            )
            .unwrap();
        };
        pack(&mech, "mv-1", "Creamy");
        pack(&paths.soundpack_dir(), "office", "Office click");
        Fixture { _tmp: tmp, paths, mech }
    }

    fn harness(f: &Fixture) -> egui_kittest::Harness<'static, SettingsApp> {
        let dirs = vec![f.paths.soundpack_dir(), f.mech.clone()];
        let mech = vec![f.mech.clone()];
        let paths = f.paths.clone();
        let ctx = egui::Context::default();
        let app = SettingsApp::with_dirs(&ctx, paths, Config::default(), dirs, mech);
        let mut h = egui_kittest::Harness::builder()
            .with_size(Vec2::new(560.0, 1200.0))
            .build_ui_state(|ui, app: &mut SettingsApp| app.draw(ui), app);
        h.run();
        h
    }

    fn wait_for_job(h: &mut egui_kittest::Harness<'static, SettingsApp>) {
        for _ in 0..200 {
            h.run();
            if h.state().job.is_none() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("background job did not finish");
    }

    fn saved(f: &Fixture) -> Config {
        Config::load_from(&f.paths.config_file()).unwrap()
    }

    #[test]
    fn buttons_follow_where_a_pack_comes_from() {
        let f = fixture();
        let h = harness(&f);
        // Built-in: no actions. Mechvibes: import only. Imported: rename + delete.
        assert!(h.query_by_label("Rename Default (built-in)").is_none());
        assert!(h.query_by_label("Delete Default (built-in)").is_none());
        assert!(h.query_by_label("Import Creamy").is_some());
        assert!(h.query_by_label("Rename Creamy").is_none());
        assert!(h.query_by_label("Delete Creamy").is_none());
        assert!(h.query_by_label("Rename Office click").is_some());
        assert!(h.query_by_label("Delete Office click").is_some());
        assert!(h.query_by_label("Import Office click").is_none());
        assert!(h.query_by_label("Discovered from Mechvibes").is_some());
    }

    #[test]
    fn clicking_a_pack_selects_it() {
        let f = fixture();
        let mut h = harness(&f);
        h.get_by_label("Office click").click();
        h.run();
        assert_eq!(h.state().cfg.soundpack, "office");
        assert_eq!(saved(&f).soundpack, "office");
    }

    #[test]
    fn actions_are_reported_in_the_status_bar() {
        let f = fixture();
        let mut h = harness(&f);
        assert!(h.query_by_label("Ready").is_some());
        h.get_by_label("Office click").click();
        h.run();
        assert!(h.query_by_label("Loaded sound pack \"Office click\"").is_some());
        h.get_by_role_and_label(egui::accesskit::Role::Switch, "Start at login").click();
        h.run();
        assert!(h.query_by_label("Start at login off").is_some());
        h.get_by_label("Dark").click();
        h.run();
        assert!(h.query_by_label("Theme set to Dark").is_some());
        assert!(h.query_by_label(&format!("Version {}", env!("CARGO_PKG_VERSION"))).is_some());
        assert!(h.query_by_label("GitHub").is_some());
        h.get_by_label("Love TypeOxide? Buy me a coffee").click();
        h.run();
        assert!(h.query_by_label("Opening PayPal in your browser. Thank you!").is_some());
    }

    #[test]
    fn clicking_near_the_default_volume_snaps_to_it() {
        let f = fixture();
        let mut h = harness(&f);
        h.state_mut().cfg.volume = 80;
        h.run();
        assert!(h.query_by_label("80%").is_some());
        // The middle of the slider is ~50%, within the snap range of the default.
        h.get_by_role_and_label(egui::accesskit::Role::Slider, "Volume").click();
        h.run();
        assert_eq!(h.state().cfg.volume, 50);
        assert!(h.query_by_label("50%").is_some());
        assert!(h.query_by_label("Reset to 50%").is_none(), "no reset icon at the default");
        assert_eq!(saved(&f).volume, 50);
    }

    #[test]
    fn reset_icon_returns_sound_length_to_original() {
        let f = fixture();
        let mut h = harness(&f);
        h.state_mut().cfg.max_duration_ms = 120;
        h.run();
        assert!(h.query_by_label("120 ms").is_some());
        h.get_by_label("Reset to Original").click();
        h.run();
        assert_eq!(h.state().cfg.max_duration_ms, 0);
        assert!(h.query_by_label("Original").is_some());
        assert!(h.query_by_label("Reset to Original").is_none(), "icon gone once back at the default");
        assert!(h.query_by_label("Sound length set to Original").is_some());
    }

    #[test]
    fn key_release_switch_turns_off_and_saves() {
        let f = fixture();
        let mut h = harness(&f);
        assert!(h.state().cfg.keyup_sounds, "on by default");
        h.get_by_role_and_label(egui::accesskit::Role::Switch, "Key release sounds").click();
        h.run();
        assert!(!h.state().cfg.keyup_sounds, "switch turned it off");
        assert!(!saved(&f).keyup_sounds, "saved to the config file");
        assert!(h.query_by_label("Key release sounds off").is_some());
        h.run_steps(5);
        assert!(!h.state().cfg.keyup_sounds, "stays off");
    }

    #[test]
    fn window_picks_up_changes_saved_elsewhere() {
        let f = fixture();
        let mut h = harness(&f);
        // Something else (the mute shortcut, the tray) saves a change...
        std::thread::sleep(std::time::Duration::from_millis(20)); // distinct mtime
        Config { enabled: false, keyup_sounds: false, ..Config::default() }.save_to(&f.paths.config_file()).unwrap();
        h.run();
        assert!(!h.state().cfg.enabled && !h.state().cfg.keyup_sounds, "window shows the saved state");
        // ...and a later change in the window keeps it.
        h.get_by_label("Dark").click();
        h.run();
        let on_disk = saved(&f);
        assert!(!on_disk.enabled && !on_disk.keyup_sounds);
    }

    #[test]
    fn release_hint_and_fill_in_switch() {
        let f = fixture(); // its packs define no release sounds
        let mut h = harness(&f);
        h.get_by_label("Creamy").click();
        h.run();
        assert!(h.query_by_label("\"Creamy\" has no release sounds, so TypeOxide's are used").is_some());
        h.get_by_role_and_label(egui::accesskit::Role::Switch, "Fill in missing release sounds").click();
        h.run();
        assert!(!saved(&f).fill_release_sounds);
        assert!(h.query_by_label("\"Creamy\" has no release sounds").is_some());
        assert!(h.query_by_label("Turn on \"Fill in missing release sounds\" below to hear one on every key.").is_some());
        // The built-in sound has release sounds for every key: plain description.
        h.get_by_label("Default (built-in)").click();
        h.run();
        assert!(h.query_by_label("Also click when a key comes back up").is_some());
    }

    #[test]
    fn reset_all_settings_restores_defaults_but_keeps_packs() {
        let f = fixture();
        let mut cfg = Config {
            volume: 80,
            max_duration_ms: 120,
            keyup_sounds: false,
            theme: crate::config::Theme::Dark,
            mute_shortcut: "Ctrl+Shift+K".into(),
            soundpack: "office".into(),
            ..Config::default()
        };
        cfg.pack_names.insert("office".into(), "My office".into());
        cfg.save_to(&f.paths.config_file()).unwrap();
        let dirs = vec![f.paths.soundpack_dir(), f.mech.clone()];
        let ctx = egui::Context::default();
        let app = SettingsApp::with_dirs(&ctx, f.paths.clone(), cfg, dirs, vec![f.mech.clone()]);
        let mut h = egui_kittest::Harness::builder()
            .with_size(Vec2::new(560.0, 1400.0))
            .build_ui_state(|ui, app: &mut SettingsApp| app.draw(ui), app);
        h.run();
        h.get_by_label("Reset all settings…").click();
        h.run();
        h.get_by_label("Cancel").click();
        h.run();
        assert_eq!(h.state().cfg.volume, 80, "cancel changes nothing");
        h.get_by_label("Reset all settings…").click();
        h.run();
        h.get_by_label("Reset").click();
        h.run();
        let on_disk = saved(&f);
        let defaults = Config::default();
        assert_eq!(on_disk.volume, defaults.volume);
        assert_eq!(on_disk.max_duration_ms, 0);
        assert!(on_disk.keyup_sounds);
        assert_eq!(on_disk.theme, defaults.theme);
        assert_eq!(on_disk.mute_shortcut, defaults.mute_shortcut);
        assert_eq!(on_disk.soundpack, defaults.soundpack);
        assert_eq!(on_disk.pack_names.get("office").map(String::as_str), Some("My office"), "names kept");
        assert!(f.paths.soundpack_dir().join("office/config.json").exists(), "imported pack kept");
        assert!(h.query_by_label("All settings reset to their defaults").is_some());
    }

    #[test]
    fn uninstall_keeps_packs_unless_asked() {
        let f = fixture();
        let mut h = harness(&f);
        h.get_by_label("Uninstall…").click();
        h.run();
        assert!(h.query_by_label("Also delete all data, including 1 imported sound pack").is_some());
        assert!(!h.state().purge, "off by default");
        assert!(h.query_by_label(&format!("Your sound packs stay in {}.", f.paths.soundpack_dir().display())).is_some());
        h.get_by_label("Cancel").click();
        h.run();
        assert!(h.query_by_label("Uninstall cancelled").is_some());
    }

    #[test]
    fn rename_button_works() {
        let f = fixture();
        let mut h = harness(&f);
        h.get_by_label("Rename Office click").click();
        h.run();
        let edit = h.get_by_role(egui::accesskit::Role::TextInput);
        edit.type_text(" 2");
        h.run();
        h.get_by_label("Save").click();
        h.run();
        assert_eq!(saved(&f).pack_names.get("office").map(String::as_str), Some("Office click 2"));
        assert!(h.query_by_label("Office click 2").is_some());
        assert!(h.query_by_label("Renamed \"Office click\" to \"Office click 2\"").is_some());
    }

    #[test]
    fn import_then_delete_round_trip() {
        let f = fixture();
        let mut h = harness(&f);
        h.get_by_label("Import Creamy").click();
        wait_for_job(&mut h);
        assert!(f.paths.soundpack_dir().join("mv-1/config.json").exists(), "copied into TypeOxide");
        assert!(h.query_by_label("Import Creamy").is_none(), "TypeOxide's copy takes priority");
        // Rename the imported copy...
        h.get_by_label("Rename Creamy").click();
        h.run();
        h.get_by_role(egui::accesskit::Role::TextInput).type_text(" (mine)");
        h.run();
        h.get_by_label("Save").click();
        h.run();
        assert!(h.query_by_label("Creamy (mine)").is_some());
        // ...then delete it: gone completely, original name back.
        h.get_by_label("Delete Creamy (mine)").click();
        h.run();
        h.get_by_label("Delete").click(); // confirm
        h.run();
        assert!(!f.paths.soundpack_dir().join("mv-1").exists());
        assert!(f.mech.join("mv-1/config.json").exists(), "Mechvibes files untouched");
        assert!(h.query_by_label("Import Creamy").is_some(), "back to the Mechvibes original");
        assert!(h.query_by_label("Creamy (mine)").is_none(), "original Mechvibes name again");
        assert!(!saved(&f).pack_names.contains_key("mv-1"), "custom name removed from the config");
    }

    #[test]
    fn old_names_for_mechvibes_packs_are_ignored_and_cleaned_up() {
        let f = fixture();
        let dirs = vec![f.paths.soundpack_dir(), f.mech.clone()];
        let mut cfg = Config::default();
        cfg.pack_names.insert("mv-1".into(), "Old custom name".into());
        let ctx = egui::Context::default();
        let mut app = SettingsApp::with_dirs(&ctx, f.paths.clone(), cfg, dirs, vec![f.mech.clone()]);
        assert!(app.packs.iter().any(|p| p.name == "Creamy"), "Mechvibes packs keep their own name");
        app.save();
        assert!(saved(&f).pack_names.is_empty(), "stale name pruned");
    }

    #[test]
    fn shortcut_can_be_remapped() {
        let f = fixture();
        let mut h = harness(&f);
        h.get_by_label("Mute shortcut: Ctrl+Alt+M").click();
        h.run();
        h.key_press_modifiers(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::K);
        h.run();
        assert_eq!(h.state().cfg.mute_shortcut, "Ctrl+Shift+K");
        assert_eq!(saved(&f).mute_shortcut, "Ctrl+Shift+K");
        // Without Ctrl/Alt it's refused and the old shortcut stays.
        h.get_by_label("Mute shortcut: Ctrl+Shift+K").click();
        h.run();
        h.key_press(egui::Key::J);
        h.run();
        assert_eq!(h.state().cfg.mute_shortcut, "Ctrl+Shift+K");
        assert!(h.state().shortcut_error.is_some());
    }

    #[test]
    fn window_lock_is_taken_when_free_and_holds_our_pid() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("settings.lock");
        std::fs::write(&path, "999999999").unwrap(); // stale PID, nothing holds the lock
        let held = take_over_window_lock(&path).expect("free lock is taken");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), std::process::id().to_string());
        drop(held);
    }
}

