use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2, FRAC_PI_4, TAU};

use eframe::egui::epaint::PathShape;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Painter, Pos2, Rect, Response, Sense,
    Shape, Stroke, StrokeKind, Ui, Vec2,
};

use crate::i18n::{
    self, UiLocale, copied_tooltip, copy_all_translations_badge_label,
    copy_all_translations_tooltip, copy_bulk_badge_label, examples_badge_label,
    examples_badge_tooltip, history_undo_btn_label, retranslate_badge_label,
    retranslate_badge_tooltip,
};
use crate::routing::QueryMode;

pub const ICON_BTN_SIZE: Vec2 = egui::vec2(32.0, 28.0);
pub const SWAP_ICON_BTN_SIZE: egui::Vec2 = egui::Vec2::new(28.0, 28.0);
pub const BADGE_BTN_SIZE: Vec2 = egui::vec2(46.0, 28.0);
pub const COPY_ICON_BTN_SIZE: Vec2 = egui::vec2(30.0, 26.0);
pub const COPY_ALL_BADGE_SIZE: Vec2 = egui::vec2(58.0, 26.0);
pub const RETRANSLATE_BADGE_SIZE: Vec2 = egui::vec2(68.0, 26.0);
pub const EXAMPLE_TOGGLE_BADGE_SIZE: Vec2 = egui::vec2(56.0, 26.0);

const CRESCENT_OUTER_RADIUS: f32 = 6.8;
const CRESCENT_INNER_RADIUS: f32 = 5.6;
const CRESCENT_CUTOUT_OFFSET: Vec2 = egui::vec2(3.2, -2.4);
const CRESCENT_ARC_SEGMENTS: usize = 17;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolbarIcon {
    SplitLeftRight,
    SplitTopBottom,
    AutoResizeWindow,
    PairLock { locked: bool },
    QueryModeIcon { mode: QueryMode },
    ThemeToggle { dark_mode: bool },
    AlwaysOnTopPin,
    SettingsGear { needs_attention: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputPaneIcon {
    PlayExecute { in_flight: bool },
    EnterKeyToggle,
    OcrViewfinder,
    TrashClear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputBarToggleIcon {
    HistoryRetain,
    HideSourceText { hidden: bool },
    HistoryListEdit,
}

pub fn is_ratio_off_center(current_ratio: f32) -> bool {
    (current_ratio - 0.50).abs() > 0.005
}

struct ButtonPalette {
    fill: Color32,
    border: Stroke,
    fg: Color32,
}

fn resolve_button_palette(
    ui: &Ui,
    dark_mode: bool,
    active: bool,
    enabled: bool,
    hovered: bool,
) -> ButtonPalette {
    if !enabled {
        let fill = if dark_mode {
            Color32::from_rgba_unmultiplied(255, 255, 255, 4)
        } else {
            Color32::from_rgba_unmultiplied(15, 23, 42, 4)
        };
        let border_color = if dark_mode {
            Color32::from_rgb(52, 58, 70)
        } else {
            Color32::from_rgb(218, 225, 235)
        };
        return ButtonPalette {
            fill,
            border: Stroke::new(1.0_f32, border_color),
            fg: ui.visuals().text_color().gamma_multiply(0.38),
        };
    }

    if active {
        let fill = if dark_mode {
            Color32::from_rgba_unmultiplied(59, 130, 246, if hovered { 78 } else { 58 })
        } else {
            Color32::from_rgba_unmultiplied(59, 130, 246, if hovered { 60 } else { 40 })
        };
        let border_color = if dark_mode {
            if hovered {
                Color32::from_rgb(96, 165, 250)
            } else {
                Color32::from_rgb(59, 130, 246)
            }
        } else {
            Color32::from_rgb(37, 99, 235)
        };
        ButtonPalette {
            fill,
            border: Stroke::new(1.5_f32, border_color),
            fg: ui.visuals().strong_text_color(),
        }
    } else {
        let fill = if hovered {
            ui.visuals().widgets.hovered.bg_fill
        } else if dark_mode {
            Color32::from_rgba_unmultiplied(255, 255, 255, 8)
        } else {
            Color32::from_rgba_unmultiplied(15, 23, 42, 6)
        };
        let border_color = if dark_mode {
            if hovered {
                Color32::from_rgb(100, 116, 139)
            } else {
                Color32::from_rgb(68, 75, 90)
            }
        } else if hovered {
            Color32::from_rgb(148, 163, 184)
        } else {
            Color32::from_rgb(203, 213, 225)
        };
        ButtonPalette {
            fill,
            border: Stroke::new(1.0_f32, border_color),
            fg: ui.visuals().text_color(),
        }
    }
}

fn resolve_emerald_copied_palette(dark_mode: bool) -> ButtonPalette {
    if dark_mode {
        ButtonPalette {
            fill: Color32::from_rgba_unmultiplied(16, 185, 129, 52),
            border: Stroke::new(1.5_f32, Color32::from_rgb(52, 211, 153)),
            fg: Color32::from_rgb(167, 243, 208),
        }
    } else {
        ButtonPalette {
            fill: Color32::from_rgba_unmultiplied(16, 185, 129, 36),
            border: Stroke::new(1.5_f32, Color32::from_rgb(5, 150, 105)),
            fg: Color32::from_rgb(4, 120, 87),
        }
    }
}

fn resolve_opaque_knockout_color(base: Color32, over: Color32) -> Color32 {
    let a = f32::from(over.a()) / 255.0;
    let inv_a = 1.0 - a;
    let r = (f32::from(over.r()) * a + f32::from(base.r()) * inv_a)
        .round()
        .clamp(0.0, 255.0) as u8;
    let g = (f32::from(over.g()) * a + f32::from(base.g()) * inv_a)
        .round()
        .clamp(0.0, 255.0) as u8;
    let b = (f32::from(over.b()) * a + f32::from(base.b()) * inv_a)
        .round()
        .clamp(0.0, 255.0) as u8;
    Color32::from_rgb(r, g, b)
}

fn attach_tooltip(resp: Response, tooltip: &str) -> Response {
    if tooltip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tooltip).on_disabled_hover_text(tooltip)
    }
}

pub fn toolbar_icon_button(
    ui: &mut Ui,
    icon: ToolbarIcon,
    dark_mode: bool,
    active: bool,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(ICON_BTN_SIZE, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    if !ui.is_rect_visible(rect) {
        return resp;
    }

    let pal = resolve_button_palette(ui, dark_mode, active, true, resp.hovered());
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(6),
        pal.fill,
        pal.border,
        StrokeKind::Inside,
    );

    let c = rect.center();
    let accent_pane_fill = Color32::from_rgba_unmultiplied(59, 130, 246, 115);

    match icon {
        ToolbarIcon::SplitLeftRight => {
            if active {
                let left_pane = Rect::from_min_max(
                    Pos2::new(c.x - 8.0, c.y - 6.0),
                    Pos2::new(c.x - 0.5, c.y + 6.0),
                );
                painter.rect_filled(left_pane, CornerRadius::same(1), accent_pane_fill);
            }
            let outer = Rect::from_center_size(c, egui::vec2(18.0, 14.0));
            painter.rect_stroke(
                outer,
                CornerRadius::same(2),
                Stroke::new(1.5_f32, pal.fg),
                StrokeKind::Inside,
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y - 7.0), Pos2::new(c.x, c.y + 7.0)],
                Stroke::new(1.5_f32, pal.fg),
            );
        }

        ToolbarIcon::SplitTopBottom => {
            if active {
                let top_pane = Rect::from_min_max(
                    Pos2::new(c.x - 8.0, c.y - 6.0),
                    Pos2::new(c.x + 8.0, c.y - 0.5),
                );
                painter.rect_filled(top_pane, CornerRadius::same(1), accent_pane_fill);
            }
            let outer = Rect::from_center_size(c, egui::vec2(18.0, 14.0));
            painter.rect_stroke(
                outer,
                CornerRadius::same(2),
                Stroke::new(1.5_f32, pal.fg),
                StrokeKind::Inside,
            );
            painter.line_segment(
                [Pos2::new(c.x - 9.0, c.y), Pos2::new(c.x + 9.0, c.y)],
                Stroke::new(1.5_f32, pal.fg),
            );
        }

        ToolbarIcon::AutoResizeWindow => {
            let outer = Rect::from_center_size(c, egui::vec2(17.0, 13.0));
            painter.rect_stroke(
                outer,
                CornerRadius::same(2),
                Stroke::new(1.4_f32, pal.fg),
                StrokeKind::Inside,
            );
            let p0 = Pos2::new(c.x - 4.5, c.y + 3.0);
            let p1 = Pos2::new(c.x + 4.5, c.y - 3.0);
            let arrow_stroke = Stroke::new(1.5_f32, pal.fg);
            painter.line_segment([p0, p1], arrow_stroke);
            painter.line_segment([Pos2::new(p1.x - 3.8, p1.y), p1], arrow_stroke);
            painter.line_segment([Pos2::new(p1.x, p1.y + 3.8), p1], arrow_stroke);
            painter.line_segment([Pos2::new(p0.x + 3.4, p0.y), p0], arrow_stroke);
            painter.line_segment([Pos2::new(p0.x, p0.y - 3.4), p0], arrow_stroke);
        }

        ToolbarIcon::PairLock { locked } => {
            paint_pair_lock_glyph(
                painter,
                c,
                locked,
                pal.fg,
                active.then_some(accent_pane_fill),
            );
        }

        ToolbarIcon::QueryModeIcon { mode } => {
            paint_query_mode_glyph(
                painter,
                c,
                1.0,
                mode,
                pal.fg,
                active.then_some(accent_pane_fill),
            );
        }

        ToolbarIcon::ThemeToggle {
            dark_mode: is_dark_icon,
        } => {
            if is_dark_icon {
                let (outer_arc, inner_arc) = build_crescent_arcs(c);
                let moon_fill = Color32::from_rgba_unmultiplied(147, 197, 253, 36);
                for idx in 0..CRESCENT_ARC_SEGMENTS {
                    if idx == 0 {
                        painter.add(Shape::convex_polygon(
                            vec![outer_arc[0], outer_arc[1], inner_arc[1]],
                            moon_fill,
                            Stroke::NONE,
                        ));
                    } else if idx + 1 == CRESCENT_ARC_SEGMENTS {
                        painter.add(Shape::convex_polygon(
                            vec![outer_arc[idx], outer_arc[idx + 1], inner_arc[idx]],
                            moon_fill,
                            Stroke::NONE,
                        ));
                    } else {
                        painter.add(Shape::convex_polygon(
                            vec![
                                outer_arc[idx],
                                outer_arc[idx + 1],
                                inner_arc[idx + 1],
                                inner_arc[idx],
                            ],
                            moon_fill,
                            Stroke::NONE,
                        ));
                    }
                }
                painter.add(Shape::Path(PathShape::closed_line(
                    crescent_moon_points(c),
                    Stroke::new(1.5_f32, pal.fg),
                )));
            } else {
                painter.circle_filled(c, 3.4, Color32::from_rgba_unmultiplied(245, 158, 11, 34));
                painter.circle_stroke(c, 3.4, Stroke::new(1.5_f32, pal.fg));
                let ray_stroke = Stroke::new(1.5_f32, pal.fg);
                for i in 0..8 {
                    let angle = (i as f32) * FRAC_PI_4;
                    let (sin_a, cos_a) = angle.sin_cos();
                    let p_in = Pos2::new(c.x + cos_a * 5.4, c.y + sin_a * 5.4);
                    let p_out = Pos2::new(c.x + cos_a * 7.6, c.y + sin_a * 7.6);
                    painter.line_segment([p_in, p_out], ray_stroke);
                }
            }
        }

        ToolbarIcon::AlwaysOnTopPin => {
            let p0 = Pos2::new(c.x - 2.8, c.y - 6.5);
            let p1 = Pos2::new(c.x + 2.8, c.y - 6.5);
            let p2 = Pos2::new(c.x + 2.2, c.y - 1.0);
            let p3 = Pos2::new(c.x + 5.0, c.y + 1.5);
            let p4 = Pos2::new(c.x - 5.0, c.y + 1.5);
            let p5 = Pos2::new(c.x - 2.2, c.y - 1.0);

            if active {
                painter.add(Shape::convex_polygon(
                    vec![p0, p1, p2, p5],
                    accent_pane_fill,
                    Stroke::NONE,
                ));
                painter.add(Shape::convex_polygon(
                    vec![p5, p2, p3, p4],
                    accent_pane_fill,
                    Stroke::NONE,
                ));
            }

            painter.line_segment(
                [
                    Pos2::new(c.x - 3.8, c.y - 6.5),
                    Pos2::new(c.x + 3.8, c.y - 6.5),
                ],
                Stroke::new(1.6_f32, pal.fg),
            );
            painter.add(Shape::Path(PathShape::closed_line(
                vec![p0, p1, p2, p3, p4, p5],
                Stroke::new(1.5_f32, pal.fg),
            )));
            painter.line_segment(
                [Pos2::new(c.x, c.y + 1.5), Pos2::new(c.x, c.y + 7.2)],
                Stroke::new(1.6_f32, pal.fg),
            );
        }

        ToolbarIcon::SettingsGear { needs_attention } => {
            let teeth_stroke = Stroke::new(1.9_f32, pal.fg);
            for i in 0..8 {
                let angle = (i as f32) * FRAC_PI_4;
                let (sin_a, cos_a) = angle.sin_cos();
                let p_in = Pos2::new(c.x + cos_a * 5.4, c.y + sin_a * 5.4);
                let p_out = Pos2::new(c.x + cos_a * 7.6, c.y + sin_a * 7.6);
                painter.line_segment([p_in, p_out], teeth_stroke);
            }
            painter.circle_stroke(c, 5.6, Stroke::new(1.2_f32, pal.fg));
            painter.circle_stroke(c, 3.6, Stroke::new(1.6_f32, pal.fg));

            if needs_attention {
                painter.circle_filled(
                    Pos2::new(rect.max.x - 5.5, rect.min.y + 5.5),
                    2.4,
                    Color32::from_rgb(245, 158, 11),
                );
            }
        }
    }

    resp
}

pub fn ratio_reset_badge_button(ui: &mut Ui, dark_mode: bool, current_ratio: f32) -> Response {
    let active = is_ratio_off_center(current_ratio);
    let (rect, resp) = ui.allocate_exact_size(BADGE_BTN_SIZE, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    if ui.is_rect_visible(rect) {
        let pal = resolve_button_palette(ui, dark_mode, active, true, resp.hovered());
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(6),
            pal.fill,
            pal.border,
            StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "50:50",
            FontId::monospace(11.5),
            pal.fg,
        );
    }

    resp
}

pub fn language_swap_icon_button(
    ui: &mut egui::Ui,
    tooltip: &str,
    dark_mode: bool,
) -> egui::Response {
    language_swap_icon_button_sized(ui, SWAP_ICON_BTN_SIZE, tooltip, dark_mode)
}

pub fn language_swap_icon_button_sized(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    tooltip: &str,
    dark_mode: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    if ui.is_rect_visible(rect) {
        let pal = resolve_button_palette(
            ui,
            dark_mode,
            false,
            true,
            resp.hovered() || resp.is_pointer_button_down_on(),
        );
        let painter = ui.painter();
        let corner_radius = if size.y <= 26.5 {
            CornerRadius::same(5)
        } else {
            CornerRadius::same(6)
        };
        painter.rect(
            rect,
            corner_radius,
            pal.fill,
            pal.border,
            StrokeKind::Inside,
        );

        let stroke = Stroke::new(1.6_f32, pal.fg);
        let center = rect.center();

        // Upper right-pointing arrow (`→`)
        let y_top = center.y - 3.3;
        painter.line_segment(
            [Pos2::new(center.x - 5.2, y_top), Pos2::new(center.x + 4.8, y_top)],
            stroke,
        );
        painter.line_segment(
            [
                Pos2::new(center.x + 1.8, y_top - 2.6),
                Pos2::new(center.x + 5.0, y_top),
            ],
            stroke,
        );
        painter.line_segment(
            [
                Pos2::new(center.x + 1.8, y_top + 2.6),
                Pos2::new(center.x + 5.0, y_top),
            ],
            stroke,
        );

        // Lower left-pointing arrow (`←`)
        let y_bot = center.y + 3.3;
        painter.line_segment(
            [Pos2::new(center.x + 5.2, y_bot), Pos2::new(center.x - 4.8, y_bot)],
            stroke,
        );
        painter.line_segment(
            [
                Pos2::new(center.x - 1.8, y_bot - 2.6),
                Pos2::new(center.x - 5.0, y_bot),
            ],
            stroke,
        );
        painter.line_segment(
            [
                Pos2::new(center.x - 1.8, y_bot + 2.6),
                Pos2::new(center.x - 5.0, y_bot),
            ],
            stroke,
        );
    }

    attach_tooltip(resp, tooltip)
}

pub fn input_pane_icon_button(
    ui: &mut Ui,
    icon: InputPaneIcon,
    dark_mode: bool,
    active: bool,
    enabled: bool,
    tooltip: &str,
) -> Response {
    let is_spinning = matches!(icon, InputPaneIcon::PlayExecute { in_flight: true });
    let clickable = enabled && !is_spinning;
    let sense = if clickable {
        Sense::click()
    } else {
        Sense::hover()
    };

    let (rect, resp) = ui.allocate_exact_size(ICON_BTN_SIZE, sense);
    if clickable && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if is_spinning {
        ui.ctx().request_repaint();
    }

    if ui.is_rect_visible(rect) {
        let frame_active = if matches!(icon, InputPaneIcon::PlayExecute { .. }) {
            clickable || is_spinning
        } else {
            active
        };
        let frame_enabled = clickable || is_spinning;
        let pal = resolve_button_palette(
            ui,
            dark_mode,
            frame_active,
            frame_enabled,
            clickable && resp.hovered(),
        );
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(6),
            pal.fill,
            pal.border,
            StrokeKind::Inside,
        );

        let c = rect.center();
        match icon {
            InputPaneIcon::PlayExecute { in_flight } => {
                if in_flight {
                    let time = ui.input(|i| i.time);
                    let arc_color = if dark_mode {
                        Color32::from_rgb(96, 165, 250)
                    } else {
                        Color32::from_rgb(37, 99, 235)
                    };
                    let pts = spinner_arc_points(c, 5.8, time, 20);
                    painter.add(Shape::Path(PathShape::line(
                        pts,
                        Stroke::new(1.8_f32, arc_color),
                    )));
                } else {
                    let tri = vec![
                        Pos2::new(c.x - 3.8, c.y - 5.2),
                        Pos2::new(c.x + 5.6, c.y),
                        Pos2::new(c.x - 3.8, c.y + 5.2),
                    ];
                    let tri_color = if clickable {
                        if dark_mode {
                            Color32::from_rgb(147, 197, 253)
                        } else {
                            Color32::from_rgb(37, 99, 235)
                        }
                    } else {
                        pal.fg
                    };
                    painter.add(Shape::convex_polygon(
                        tri,
                        tri_color,
                        Stroke::new(0.5_f32, tri_color),
                    ));
                }
            }

            InputPaneIcon::EnterKeyToggle => {
                let s = Stroke::new(1.6_f32, pal.fg);
                let top_right = Pos2::new(c.x + 5.0, c.y - 4.6);
                let corner = Pos2::new(c.x + 5.0, c.y + 2.0);
                let tip = Pos2::new(c.x - 5.0, c.y + 2.0);
                painter.line_segment([top_right, corner], s);
                painter.line_segment([corner, tip], s);
                painter.line_segment([Pos2::new(c.x - 1.6, c.y - 1.3), tip], s);
                painter.line_segment([Pos2::new(c.x - 1.6, c.y + 5.3), tip], s);
            }

            InputPaneIcon::OcrViewfinder => {
                let s = Stroke::new(1.5_f32, pal.fg);
                let x0 = c.x - 6.5;
                let x1 = c.x + 6.5;
                let y0 = c.y - 5.5;
                let y1 = c.y + 5.5;
                let arm = 3.4;

                // Four corner brackets (top-left, top-right, bottom-right, bottom-left)
                painter.add(Shape::Path(PathShape::line(
                    vec![
                        Pos2::new(x0, y0 + arm),
                        Pos2::new(x0, y0),
                        Pos2::new(x0 + arm, y0),
                    ],
                    s,
                )));
                painter.add(Shape::Path(PathShape::line(
                    vec![
                        Pos2::new(x1 - arm, y0),
                        Pos2::new(x1, y0),
                        Pos2::new(x1, y0 + arm),
                    ],
                    s,
                )));
                painter.add(Shape::Path(PathShape::line(
                    vec![
                        Pos2::new(x1, y1 - arm),
                        Pos2::new(x1, y1),
                        Pos2::new(x1 - arm, y1),
                    ],
                    s,
                )));
                painter.add(Shape::Path(PathShape::line(
                    vec![
                        Pos2::new(x0 + arm, y1),
                        Pos2::new(x0, y1),
                        Pos2::new(x0, y1 - arm),
                    ],
                    s,
                )));
                painter.circle_stroke(c, 1.9, Stroke::new(1.3_f32, pal.fg));
            }

            InputPaneIcon::TrashClear => {
                let s = Stroke::new(1.5_f32, pal.fg);
                painter.line_segment(
                    [
                        Pos2::new(c.x - 5.6, c.y - 4.0),
                        Pos2::new(c.x + 5.6, c.y - 4.0),
                    ],
                    s,
                );
                painter.line_segment(
                    [
                        Pos2::new(c.x - 2.0, c.y - 5.8),
                        Pos2::new(c.x + 2.0, c.y - 5.8),
                    ],
                    s,
                );
                painter.add(Shape::Path(PathShape::line(
                    vec![
                        Pos2::new(c.x - 4.3, c.y - 4.0),
                        Pos2::new(c.x - 3.5, c.y + 5.8),
                        Pos2::new(c.x + 3.5, c.y + 5.8),
                        Pos2::new(c.x + 4.3, c.y - 4.0),
                    ],
                    s,
                )));
                let rib_stroke = Stroke::new(1.2_f32, pal.fg);
                painter.line_segment(
                    [
                        Pos2::new(c.x - 1.3, c.y - 1.6),
                        Pos2::new(c.x - 1.3, c.y + 3.6),
                    ],
                    rib_stroke,
                );
                painter.line_segment(
                    [
                        Pos2::new(c.x + 1.3, c.y - 1.6),
                        Pos2::new(c.x + 1.3, c.y + 3.6),
                    ],
                    rib_stroke,
                );
            }
        }
    }

    attach_tooltip(resp, tooltip)
}

pub fn copy_icon_button(ui: &mut Ui, dark_mode: bool, copied: bool, tooltip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(COPY_ICON_BTN_SIZE, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    if ui.is_rect_visible(rect) {
        let pal = if copied {
            resolve_emerald_copied_palette(dark_mode)
        } else {
            resolve_button_palette(ui, dark_mode, false, true, resp.hovered())
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(5),
            pal.fill,
            pal.border,
            StrokeKind::Inside,
        );
        draw_copy_or_check_glyph(painter, rect.center(), copied, pal.fg);
    }

    attach_tooltip(resp, tooltip)
}

pub fn copy_all_badge_button(
    ui: &mut Ui,
    dark_mode: bool,
    copied: bool,
    enabled: bool,
    locale: UiLocale,
) -> Response {
    let label = copy_all_translations_badge_label(locale);
    let font_id = FontId::proportional(12.0);
    let text_w = ui.fonts(|f| {
        f.layout_no_wrap(label.to_string(), font_id.clone(), Color32::WHITE)
            .size()
            .x
    });
    let desired_w = (text_w + 30.0).ceil().max(COPY_ALL_BADGE_SIZE.x);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(desired_w, COPY_ALL_BADGE_SIZE.y), sense);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    if ui.is_rect_visible(rect) {
        let pal = if copied && enabled {
            resolve_emerald_copied_palette(dark_mode)
        } else {
            resolve_button_palette(ui, dark_mode, false, enabled, enabled && resp.hovered())
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(5),
            pal.fill,
            pal.border,
            StrokeKind::Inside,
        );

        let ic = Pos2::new(rect.min.x + 13.0, rect.center().y);
        draw_copy_or_check_glyph(painter, ic, copied && enabled, pal.fg);

        let text_cx = (rect.min.x + 24.0 + rect.max.x - 4.0) * 0.5;
        painter.text(
            Pos2::new(text_cx, rect.center().y),
            Align2::CENTER_CENTER,
            label,
            font_id,
            pal.fg,
        );
    }

    let tooltip = if copied && enabled {
        copied_tooltip(locale)
    } else {
        copy_all_translations_tooltip(locale)
    };
    attach_tooltip(resp, tooltip)
}

pub fn retranslate_sentence_badge_button(
    ui: &mut Ui,
    dark_mode: bool,
    enabled: bool,
    locale: UiLocale,
) -> Response {
    let label = retranslate_badge_label(locale);
    let font_id = FontId::proportional(12.0);
    let text_w = ui.fonts(|f| {
        f.layout_no_wrap(label.to_string(), font_id.clone(), Color32::WHITE)
            .size()
            .x
    });
    let desired_w = (text_w + 32.0).max(RETRANSLATE_BADGE_SIZE.x);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(desired_w, RETRANSLATE_BADGE_SIZE.y),
        sense,
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    if ui.is_rect_visible(rect) {
        let pal = resolve_button_palette(ui, dark_mode, false, enabled, enabled && resp.hovered());
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(5),
            pal.fill,
            pal.border,
            StrokeKind::Inside,
        );

        let ic = Pos2::new(rect.min.x + 13.0, rect.center().y);
        let s = Stroke::new(1.4_f32, pal.fg);
        // Three stacked horizontal document text lines on the left
        painter.line_segment(
            [
                Pos2::new(ic.x - 5.4, ic.y - 3.8),
                Pos2::new(ic.x + 1.2, ic.y - 3.8),
            ],
            s,
        );
        painter.line_segment(
            [
                Pos2::new(ic.x - 5.4, ic.y - 0.5),
                Pos2::new(ic.x - 0.6, ic.y - 0.5),
            ],
            s,
        );
        painter.line_segment(
            [
                Pos2::new(ic.x - 5.4, ic.y + 2.8),
                Pos2::new(ic.x - 1.4, ic.y + 2.8),
            ],
            s,
        );
        // Right-pointing mini arrow on the lower right
        let arrow_tip = Pos2::new(ic.x + 5.6, ic.y + 1.8);
        painter.line_segment([Pos2::new(ic.x + 0.4, ic.y + 1.8), arrow_tip], s);
        painter.line_segment([Pos2::new(ic.x + 3.2, ic.y - 0.4), arrow_tip], s);
        painter.line_segment([Pos2::new(ic.x + 3.2, ic.y + 4.0), arrow_tip], s);

        let text_cx = (rect.min.x + 24.0 + rect.max.x - 4.0) * 0.5;
        painter.text(
            Pos2::new(text_cx, rect.center().y),
            Align2::CENTER_CENTER,
            label,
            font_id,
            pal.fg,
        );
    }

    attach_tooltip(resp, retranslate_badge_tooltip(locale))
}

pub fn example_toggle_badge_button(
    ui: &mut Ui,
    dark_mode: bool,
    expanded: bool,
    loading: bool,
    has_examples: bool,
    locale: UiLocale,
) -> Response {
    let label = examples_badge_label(locale);
    let font_id = FontId::proportional(12.0);
    let text_w = ui.fonts(|f| {
        f.layout_no_wrap(label.to_string(), font_id.clone(), Color32::WHITE)
            .size()
            .x
    });
    let desired_w = (text_w + 30.0).max(EXAMPLE_TOGGLE_BADGE_SIZE.x);
    let clickable = has_examples && !loading;
    let sense = if clickable {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(desired_w, EXAMPLE_TOGGLE_BADGE_SIZE.y),
        sense,
    );
    if clickable && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if loading {
        ui.ctx().request_repaint();
    }

    if ui.is_rect_visible(rect) {
        let pal = resolve_button_palette(
            ui,
            dark_mode,
            has_examples && expanded,
            has_examples,
            clickable && resp.hovered(),
        );
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(5),
            pal.fill,
            pal.border,
            StrokeKind::Inside,
        );

        let text_cx = (rect.min.x + 7.0 + rect.max.x - 23.0) * 0.5;
        painter.text(
            Pos2::new(text_cx, rect.center().y),
            Align2::CENTER_CENTER,
            label,
            font_id,
            pal.fg,
        );

        let cx = rect.max.x - 11.5;
        let cy = rect.center().y;
        if has_examples && loading {
            let time = ui.input(|i| i.time);
            let pts = spinner_arc_points(Pos2::new(cx, cy), 4.2, time, 16);
            painter.add(Shape::Path(PathShape::line(
                pts,
                Stroke::new(1.5_f32, pal.fg),
            )));
        } else if has_examples && expanded {
            painter.add(Shape::Path(PathShape::line(
                vec![
                    Pos2::new(cx - 3.6, cy + 2.0),
                    Pos2::new(cx, cy - 1.8),
                    Pos2::new(cx + 3.6, cy + 2.0),
                ],
                Stroke::new(1.6_f32, pal.fg),
            )));
        } else {
            painter.add(Shape::Path(PathShape::line(
                vec![
                    Pos2::new(cx - 3.6, cy - 1.6),
                    Pos2::new(cx, cy + 2.2),
                    Pos2::new(cx + 3.6, cy - 1.6),
                ],
                Stroke::new(1.6_f32, pal.fg),
            )));
        }
    }

    attach_tooltip(
        resp,
        examples_badge_tooltip(has_examples, loading, expanded, locale),
    )
}

pub fn toggle_pill_button(
    ui: &mut Ui,
    label: &str,
    height: f32,
    dark_mode: bool,
    active: bool,
    enabled: bool,
    tooltip: &str,
) -> Response {
    let font_id = FontId::proportional(12.0);
    let text_width = ui.fonts(|f| {
        f.layout_no_wrap(label.to_string(), font_id.clone(), Color32::WHITE)
            .size()
            .x
    });
    let width = (text_width + 14.0).ceil().max(48.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), sense);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    if ui.is_rect_visible(rect) {
        let pal = resolve_button_palette(ui, dark_mode, active, enabled, enabled && resp.hovered());
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(5),
            pal.fill,
            pal.border,
            StrokeKind::Inside,
        );
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            font_id,
            pal.fg,
        );
    }

    attach_tooltip(resp, tooltip)
}

pub fn copy_bulk_badge_button(
    ui: &mut Ui,
    dark_mode: bool,
    copied: bool,
    enabled: bool,
    tooltip: &str,
    locale: UiLocale,
) -> Response {
    let label = copy_bulk_badge_label(locale);
    let font_id = FontId::proportional(12.0);
    let text_w = ui.fonts(|f| {
        f.layout_no_wrap(label.to_string(), font_id.clone(), Color32::WHITE)
            .size()
            .x
    });
    let desired_w = (text_w + 30.0).ceil().max(COPY_ALL_BADGE_SIZE.x);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(desired_w, COPY_ALL_BADGE_SIZE.y), sense);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    if ui.is_rect_visible(rect) {
        let pal = if copied && enabled {
            resolve_emerald_copied_palette(dark_mode)
        } else {
            resolve_button_palette(ui, dark_mode, false, enabled, enabled && resp.hovered())
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(5),
            pal.fill,
            pal.border,
            StrokeKind::Inside,
        );

        let ic = Pos2::new(rect.min.x + 13.0, rect.center().y);
        draw_copy_or_check_glyph(painter, ic, copied && enabled, pal.fg);

        let text_cx = (rect.min.x + 24.0 + rect.max.x - 4.0) * 0.5;
        painter.text(
            Pos2::new(text_cx, rect.center().y),
            Align2::CENTER_CENTER,
            label,
            font_id,
            pal.fg,
        );
    }

    let effective_tip = if copied && enabled {
        copied_tooltip(locale)
    } else {
        tooltip
    };
    attach_tooltip(resp, effective_tip)
}

pub fn output_bar_toggle_icon_button(
    ui: &mut egui::Ui,
    icon: OutputBarToggleIcon,
    active: bool,
    tooltip: &str,
    dark_mode: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(COPY_ICON_BTN_SIZE, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    if ui.is_rect_visible(rect) {
        let pal = resolve_button_palette(
            ui,
            dark_mode,
            active,
            true,
            resp.hovered() || resp.is_pointer_button_down_on(),
        );
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(5),
            pal.fill,
            pal.border,
            StrokeKind::Inside,
        );

        let c = rect.center();
        match icon {
            OutputBarToggleIcon::HistoryRetain => {
                let radius = 6.4_f32;
                let theta_start = 215.0_f32.to_radians();
                let theta_end = (360.0_f32 + 155.0_f32).to_radians();
                let segments = 20usize;
                let mut arc_pts = Vec::with_capacity(segments + 1);
                for i in 0..=segments {
                    let t = (i as f32) / (segments as f32);
                    let theta = theta_start + (theta_end - theta_start) * t;
                    let (sin_t, cos_t) = theta.sin_cos();
                    arc_pts.push(Pos2::new(c.x + cos_t * radius, c.y + sin_t * radius));
                }
                let stroke = Stroke::new(1.55_f32, pal.fg);
                painter.add(Shape::Path(PathShape::line(arc_pts, stroke)));

                let (sin_tip, cos_tip) = theta_start.sin_cos();
                let tip = Pos2::new(c.x + cos_tip * radius, c.y + sin_tip * radius);
                let tangent = egui::vec2(sin_tip, -cos_tip);
                let normal = egui::vec2(cos_tip, sin_tip);
                let wing_a = tip - tangent * 3.2 + normal * 2.3;
                let wing_b = tip - tangent * 3.2 - normal * 2.3;
                painter.add(Shape::Path(PathShape::line(
                    vec![wing_a, tip, wing_b],
                    stroke,
                )));

                painter.add(Shape::Path(PathShape::line(
                    vec![Pos2::new(c.x, c.y - 3.6), c, Pos2::new(c.x + 2.6, c.y + 1.6)],
                    stroke,
                )));
            }

            OutputBarToggleIcon::HideSourceText { hidden } => {
                let segments = 16usize;
                let mut almond_pts = Vec::with_capacity(segments * 2);
                for i in 0..=segments {
                    let t = (i as f32) / (segments as f32);
                    let x = c.x - 7.0 + 14.0 * t;
                    let dy = 4.0 * (std::f32::consts::PI * t).sin();
                    almond_pts.push(Pos2::new(x, c.y - dy));
                }
                for i in (1..segments).rev() {
                    let t = (i as f32) / (segments as f32);
                    let x = c.x - 7.0 + 14.0 * t;
                    let dy = 4.0 * (std::f32::consts::PI * t).sin();
                    almond_pts.push(Pos2::new(x, c.y + dy));
                }
                let stroke = Stroke::new(1.55_f32, pal.fg);
                painter.add(Shape::Path(PathShape::closed_line(almond_pts, stroke)));
                painter.circle_stroke(c, 2.1_f32, Stroke::new(1.5_f32, pal.fg));

                if hidden {
                    let slash_seg = [
                        Pos2::new(c.x - 6.4, c.y + 5.2),
                        Pos2::new(c.x + 6.4, c.y - 5.2),
                    ];
                    let knockout_bg =
                        resolve_opaque_knockout_color(ui.visuals().panel_fill, pal.fill);
                    painter.line_segment(slash_seg, Stroke::new(3.4_f32, knockout_bg));
                    painter.line_segment(slash_seg, Stroke::new(1.6_f32, pal.fg));
                }
            }

            OutputBarToggleIcon::HistoryListEdit => {
                let u = egui::vec2(-FRAC_1_SQRT_2, FRAC_1_SQRT_2);
                let n = egui::vec2(FRAC_1_SQRT_2, FRAC_1_SQRT_2);
                let w = 2.0_f32;
                let top_end = c - u * 5.2;
                let collar = c - u * 3.2;
                let nib_base = c + u * 2.4;
                let tip = c + u * 5.8;
                let stroke = Stroke::new(1.45_f32, pal.fg);

                painter.add(Shape::Path(PathShape::closed_line(
                    vec![
                        top_end - n * w,
                        top_end + n * w,
                        nib_base + n * w,
                        nib_base - n * w,
                    ],
                    stroke,
                )));
                painter.line_segment([collar - n * w, collar + n * w], stroke);
                painter.add(Shape::Path(PathShape::line(
                    vec![nib_base - n * w, tip, nib_base + n * w],
                    stroke,
                )));
                painter.circle_filled(tip, 0.8_f32, pal.fg);
            }
        }
    }

    attach_tooltip(resp, tooltip)
}

pub fn clear_output_icon_button(
    ui: &mut Ui,
    dark_mode: bool,
    enabled: bool,
    tooltip: &str,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(COPY_ICON_BTN_SIZE, sense);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    if ui.is_rect_visible(rect) {
        let pal = resolve_button_palette(ui, dark_mode, false, enabled, enabled && resp.hovered());
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(5),
            pal.fill,
            pal.border,
            StrokeKind::Inside,
        );

        let c = rect.center();
        let s = Stroke::new(1.4_f32, pal.fg);
        painter.line_segment([Pos2::new(c.x - 5.2, c.y - 3.7), Pos2::new(c.x + 5.2, c.y - 3.7)], s);
        painter.line_segment([Pos2::new(c.x - 1.9, c.y - 5.3), Pos2::new(c.x + 1.9, c.y - 5.3)], s);
        painter.add(Shape::Path(PathShape::line(
            vec![
                Pos2::new(c.x - 4.0, c.y - 3.7),
                Pos2::new(c.x - 3.2, c.y + 5.3),
                Pos2::new(c.x + 3.2, c.y + 5.3),
                Pos2::new(c.x + 4.0, c.y - 3.7),
            ],
            s,
        )));
        let rib = Stroke::new(1.15_f32, pal.fg);
        painter.line_segment([Pos2::new(c.x - 1.2, c.y - 1.5), Pos2::new(c.x - 1.2, c.y + 3.3)], rib);
        painter.line_segment([Pos2::new(c.x + 1.2, c.y - 1.5), Pos2::new(c.x + 1.2, c.y + 3.3)], rib);
    }

    attach_tooltip(resp, tooltip)
}

pub fn history_drag_grip_handle(ui: &mut Ui, dark_mode: bool, tooltip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(18.0, 24.0), Sense::click_and_drag());
    let active = resp.dragged() || resp.is_pointer_button_down_on();
    if active {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if active {
            let fill = if dark_mode {
                Color32::from_rgba_unmultiplied(59, 130, 246, 48)
            } else {
                Color32::from_rgba_unmultiplied(59, 130, 246, 32)
            };
            let border = if dark_mode {
                Color32::from_rgb(96, 165, 250)
            } else {
                Color32::from_rgb(37, 99, 235)
            };
            painter.rect(
                rect,
                CornerRadius::same(4),
                fill,
                Stroke::new(1.0_f32, border),
                StrokeKind::Inside,
            );
        } else if resp.hovered() {
            let border = if dark_mode {
                Color32::from_rgb(100, 116, 139)
            } else {
                Color32::from_rgb(148, 163, 184)
            };
            painter.rect(
                rect,
                CornerRadius::same(4),
                ui.visuals().widgets.hovered.bg_fill,
                Stroke::new(1.0_f32, border),
                StrokeKind::Inside,
            );
        }

        let dot_color = if active {
            ui.visuals().strong_text_color()
        } else if resp.hovered() {
            ui.visuals().text_color()
        } else {
            ui.visuals().weak_text_color()
        };

        paint_static_grip_dots(painter, rect.center(), dot_color);
    }

    attach_tooltip(resp, tooltip)
}

pub fn paint_static_grip_dots(painter: &Painter, center: Pos2, dot_color: Color32) {
    for dy in [-4.5_f32, 0.0_f32, 4.5_f32] {
        for dx in [-2.4_f32, 2.4_f32] {
            painter.circle_filled(Pos2::new(center.x + dx, center.y + dy), 1.35_f32, dot_color);
        }
    }
}

pub fn history_redo_icon_button(
    ui: &mut Ui,
    dark_mode: bool,
    active: bool,
    tooltip: &str,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    if ui.is_rect_visible(rect) {
        let pal = resolve_button_palette(ui, dark_mode, active, true, resp.hovered());
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(5),
            pal.fill,
            pal.border,
            StrokeKind::Inside,
        );

        let c = rect.center();
        let radius = 5.0_f32;
        let theta_start = 0.85_f32;
        let theta_end = -2.80_f32;
        let segments = 16usize;
        let mut arc_pts = Vec::with_capacity(segments + 1);
        for i in 0..=segments {
            let t = (i as f32) / (segments as f32);
            let theta = theta_start + (theta_end - theta_start) * t;
            let (sin_t, cos_t) = theta.sin_cos();
            arc_pts.push(Pos2::new(c.x + cos_t * radius, c.y + sin_t * radius));
        }
        let stroke = Stroke::new(1.55_f32, pal.fg);
        painter.add(Shape::Path(PathShape::line(arc_pts, stroke)));

        let (sin_e, cos_e) = theta_end.sin_cos();
        let tip = Pos2::new(c.x + cos_e * radius, c.y + sin_e * radius);
        let tangent = egui::vec2(sin_e, -cos_e);
        let normal = egui::vec2(cos_e, sin_e);
        let wing_a = tip - tangent * 3.1 + normal * 2.3;
        let wing_b = tip - tangent * 3.1 - normal * 2.3;
        painter.add(Shape::Path(PathShape::line(
            vec![wing_a, tip, wing_b],
            stroke,
        )));
    }

    attach_tooltip(resp, tooltip)
}

pub fn history_delete_icon_button(ui: &mut Ui, dark_mode: bool, tooltip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    if ui.is_rect_visible(rect) {
        let pal = if resp.hovered() {
            if dark_mode {
                ButtonPalette {
                    fill: Color32::from_rgba_unmultiplied(239, 68, 68, 44),
                    border: Stroke::new(1.2_f32, Color32::from_rgb(248, 113, 113)),
                    fg: Color32::from_rgb(252, 165, 165),
                }
            } else {
                ButtonPalette {
                    fill: Color32::from_rgba_unmultiplied(239, 68, 68, 26),
                    border: Stroke::new(1.2_f32, Color32::from_rgb(220, 38, 38)),
                    fg: Color32::from_rgb(185, 28, 28),
                }
            }
        } else {
            resolve_button_palette(ui, dark_mode, false, true, false)
        };

        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(5),
            pal.fill,
            pal.border,
            StrokeKind::Inside,
        );

        let c = rect.center();
        let d = 3.8_f32;
        let s = Stroke::new(1.6_f32, pal.fg);
        painter.line_segment([Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)], s);
        painter.line_segment([Pos2::new(c.x - d, c.y + d), Pos2::new(c.x + d, c.y - d)], s);
    }

    attach_tooltip(resp, tooltip)
}

pub fn history_undo_action_button(
    ui: &mut Ui,
    dark_mode: bool,
    tooltip: &str,
    locale: UiLocale,
) -> Response {
    let label = history_undo_btn_label(locale);
    let font_id = FontId::proportional(11.5);
    let text_width = ui.fonts(|f| {
        f.layout_no_wrap(label.to_string(), font_id.clone(), Color32::WHITE)
            .size()
            .x
    });
    let width = (text_width + 26.0).ceil().max(72.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 22.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    if ui.is_rect_visible(rect) {
        let pal = resolve_button_palette(ui, dark_mode, true, true, resp.hovered());
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(5),
            pal.fill,
            pal.border,
            StrokeKind::Inside,
        );

        let ic = Pos2::new(rect.min.x + 10.5, rect.center().y);
        let stroke = Stroke::new(1.4_f32, pal.fg);
        let tip = Pos2::new(ic.x - 3.6, ic.y - 2.0);
        let loop_center = Pos2::new(ic.x + 1.1, ic.y + 0.6);
        let loop_r = 2.6_f32;
        let mut path_pts = Vec::with_capacity(11);
        path_pts.push(tip);
        for i in 0..=8 {
            let t = (i as f32) / 8.0;
            let theta = -FRAC_PI_2 + std::f32::consts::PI * t;
            let (sin_t, cos_t) = theta.sin_cos();
            path_pts.push(Pos2::new(
                loop_center.x + cos_t * loop_r,
                loop_center.y + sin_t * loop_r,
            ));
        }
        path_pts.push(Pos2::new(ic.x - 1.9, loop_center.y + loop_r));
        painter.add(Shape::Path(PathShape::line(path_pts, stroke)));
        painter.add(Shape::Path(PathShape::line(
            vec![
                Pos2::new(tip.x + 2.2, tip.y - 2.0),
                tip,
                Pos2::new(tip.x + 2.2, tip.y + 2.0),
            ],
            stroke,
        )));

        let text_cx = (rect.min.x + 19.5 + rect.max.x - 6.5) * 0.5;
        painter.text(
            Pos2::new(text_cx, rect.center().y),
            Align2::CENTER_CENTER,
            label,
            font_id,
            pal.fg,
        );
    }

    attach_tooltip(resp, tooltip)
}

pub fn paint_pair_lock_glyph(
    painter: &Painter,
    c: Pos2,
    locked: bool,
    fg: Color32,
    accent_fill: Option<Color32>,
) {
    let arc_segments = 12usize;
    if locked {
        let body = Rect::from_min_max(Pos2::new(c.x - 5.4, c.y - 0.4), Pos2::new(c.x + 5.4, c.y + 6.8));
        if let Some(fill) = accent_fill {
            painter.rect_filled(body.shrink(0.8), CornerRadius::same(1), fill);
        }
        painter.rect_stroke(
            body,
            CornerRadius::same(2),
            Stroke::new(1.5_f32, fg),
            StrokeKind::Inside,
        );
        // Keyhole dot + vertical slot
        painter.circle_filled(Pos2::new(c.x, c.y + 2.4), 1.15_f32, fg);
        painter.line_segment(
            [Pos2::new(c.x, c.y + 2.9), Pos2::new(c.x, c.y + 4.9)],
            Stroke::new(1.35_f32, fg),
        );

        // Closed semicircular shackle anchored to both shoulders
        let r = 3.2_f32;
        let arc_cy = c.y - 3.6;
        let mut pts = Vec::with_capacity(arc_segments + 3);
        pts.push(Pos2::new(c.x - r, body.min.y));
        for i in 0..=arc_segments {
            let t = (i as f32) / (arc_segments as f32);
            let theta = std::f32::consts::PI * (1.0 + t);
            let (sin_t, cos_t) = theta.sin_cos();
            pts.push(Pos2::new(c.x + cos_t * r, arc_cy + sin_t * r));
        }
        pts.push(Pos2::new(c.x + r, body.min.y));
        painter.add(Shape::Path(PathShape::line(pts, Stroke::new(1.55_f32, fg))));
    } else {
        let bx = c.x - 0.4;
        let body = Rect::from_min_max(Pos2::new(bx - 5.2, c.y + 0.3), Pos2::new(bx + 5.2, c.y + 7.2));
        painter.rect_stroke(
            body,
            CornerRadius::same(2),
            Stroke::new(1.5_f32, fg),
            StrokeKind::Inside,
        );
        painter.circle_filled(Pos2::new(bx, c.y + 2.9), 1.1_f32, fg);
        painter.line_segment(
            [Pos2::new(bx, c.y + 3.4), Pos2::new(bx, c.y + 5.3)],
            Stroke::new(1.3_f32, fg),
        );

        // Open/unlatched shackle: left leg anchored, raised over top, right tip detached above body
        let r = 3.3_f32;
        let arc_cx = bx + 0.3;
        let arc_cy = c.y - 4.1;
        let mut pts = Vec::with_capacity(arc_segments + 3);
        pts.push(Pos2::new(arc_cx - r, body.min.y));
        for i in 0..=arc_segments {
            let t = (i as f32) / (arc_segments as f32);
            let theta = std::f32::consts::PI * (1.0 + t);
            let (sin_t, cos_t) = theta.sin_cos();
            pts.push(Pos2::new(arc_cx + cos_t * r, arc_cy + sin_t * r));
        }
        pts.push(Pos2::new(arc_cx + r, c.y - 2.4));
        painter.add(Shape::Path(PathShape::line(pts, Stroke::new(1.55_f32, fg))));
    }
}

pub fn paint_query_mode_glyph(
    painter: &Painter,
    c: Pos2,
    scale: f32,
    mode: QueryMode,
    fg: Color32,
    accent_fill: Option<Color32>,
) {
    let s = scale.max(0.5);
    let stroke_scale = s.max(0.86);

    match mode {
        QueryMode::Auto => {
            // Crisp vector capital 'A' shifted slightly left-down + 4-point sparkle star at upper-right
            let ac = Pos2::new(c.x - 1.7 * s, c.y + 0.9 * s);
            let foot_l = Pos2::new(ac.x - 4.5 * s, ac.y + 5.3 * s);
            let apex = Pos2::new(ac.x, ac.y - 5.8 * s);
            let foot_r = Pos2::new(ac.x + 4.5 * s, ac.y + 5.3 * s);
            painter.add(Shape::Path(PathShape::line(
                vec![foot_l, apex, foot_r],
                Stroke::new(1.7_f32 * stroke_scale, fg),
            )));
            painter.line_segment(
                [
                    Pos2::new(ac.x - 2.7 * s, ac.y + 1.5 * s),
                    Pos2::new(ac.x + 2.7 * s, ac.y + 1.5 * s),
                ],
                Stroke::new(1.5_f32 * stroke_scale, fg),
            );

            let sc = Pos2::new(c.x + 4.8 * s, c.y - 4.3 * s);
            let ray = 2.6 * s;
            let star_stroke = Stroke::new(1.35_f32 * stroke_scale, fg);
            painter.line_segment([Pos2::new(sc.x, sc.y - ray), Pos2::new(sc.x, sc.y + ray)], star_stroke);
            painter.line_segment([Pos2::new(sc.x - ray, sc.y), Pos2::new(sc.x + ray, sc.y)], star_stroke);
            let core = 0.95 * s;
            painter.add(Shape::convex_polygon(
                vec![
                    Pos2::new(sc.x, sc.y - core),
                    Pos2::new(sc.x + core, sc.y),
                    Pos2::new(sc.x, sc.y + core),
                    Pos2::new(sc.x - core, sc.y),
                ],
                fg,
                Stroke::NONE,
            ));
        }

        QueryMode::SentenceOnly => {
            // Two overlapping dialogue speech bubbles:
            // 1. Clipped non-overlapping back-right bubble outline with bottom-right tail
            let back_stroke = Stroke::new(1.45_f32 * stroke_scale, fg);
            let back_pts = vec![
                Pos2::new(c.x - 1.2 * s, c.y - 3.1 * s),
                Pos2::new(c.x - 1.2 * s, c.y - 6.4 * s),
                Pos2::new(c.x + 7.1 * s, c.y - 6.4 * s),
                Pos2::new(c.x + 7.1 * s, c.y + 0.3 * s),
                Pos2::new(c.x + 5.5 * s, c.y + 0.3 * s),
                Pos2::new(c.x + 6.3 * s, c.y + 2.7 * s),
                Pos2::new(c.x + 3.6 * s, c.y + 0.3 * s),
                Pos2::new(c.x + 2.9 * s, c.y + 0.3 * s),
            ];
            painter.add(Shape::Path(PathShape::line(back_pts, back_stroke)));

            // 2. Front-left foreground speech bubble with bottom-left tail
            if let Some(fill) = accent_fill {
                let body_fill = Rect::from_min_max(
                    Pos2::new(c.x - 6.7 * s, c.y - 1.8 * s),
                    Pos2::new(c.x + 1.6 * s, c.y + 3.8 * s),
                );
                painter.rect_filled(body_fill, CornerRadius::same(1), fill);
            }
            let front_pts = vec![
                Pos2::new(c.x - 7.1 * s, c.y - 2.2 * s),
                Pos2::new(c.x + 2.0 * s, c.y - 2.2 * s),
                Pos2::new(c.x + 2.0 * s, c.y + 4.2 * s),
                Pos2::new(c.x - 2.9 * s, c.y + 4.2 * s),
                Pos2::new(c.x - 5.9 * s, c.y + 6.6 * s),
                Pos2::new(c.x - 5.1 * s, c.y + 4.2 * s),
                Pos2::new(c.x - 7.1 * s, c.y + 4.2 * s),
            ];
            painter.add(Shape::Path(PathShape::closed_line(
                front_pts,
                Stroke::new(1.5_f32 * stroke_scale, fg),
            )));
            // Subtle inner dialogue lines inside front bubble
            let line_stroke = Stroke::new(1.2_f32 * stroke_scale, fg);
            painter.line_segment(
                [
                    Pos2::new(c.x - 4.9 * s, c.y + 0.1 * s),
                    Pos2::new(c.x - 0.2 * s, c.y + 0.1 * s),
                ],
                line_stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - 4.9 * s, c.y + 2.0 * s),
                    Pos2::new(c.x - 1.5 * s, c.y + 2.0 * s),
                ],
                line_stroke,
            );
        }

        QueryMode::DictionaryOnly => {
            // Hardcover book: bound spine on left, rectangular cover face, bottom page-block curve, and 2 title rules
            let left = c.x - 5.3 * s;
            let right = c.x + 5.3 * s;
            let top = c.y - 6.5 * s;
            let mid_bot = c.y + 3.9 * s;
            let bot = c.y + 6.5 * s;
            let spine_x = left + 2.3 * s;

            if let Some(fill) = accent_fill {
                let cover_fill = Rect::from_min_max(
                    Pos2::new(spine_x + 0.4 * s, top + 0.5 * s),
                    Pos2::new(right - 0.5 * s, mid_bot - 0.4 * s),
                );
                painter.rect_filled(cover_fill, CornerRadius::same(1), fill);
            }

            let main_stroke = Stroke::new(1.5_f32 * stroke_scale, fg);
            // Outer hardcover silhouette
            let outer_pts = vec![
                Pos2::new(left, bot - 1.3 * s),
                Pos2::new(left, top + 1.2 * s),
                Pos2::new(left + 1.2 * s, top),
                Pos2::new(right, top),
                Pos2::new(right, bot),
                Pos2::new(left + 1.3 * s, bot),
                Pos2::new(left, bot - 1.3 * s),
            ];
            painter.add(Shape::Path(PathShape::line(outer_pts, main_stroke)));

            // Front-cover bottom edge curving into left spine trough (book thickness)
            let trough_pts = vec![
                Pos2::new(right, mid_bot),
                Pos2::new(left + 1.3 * s, mid_bot),
                Pos2::new(left, mid_bot + 1.3 * s),
            ];
            painter.add(Shape::Path(PathShape::line(trough_pts, main_stroke)));

            // Vertical bound spine seam
            painter.line_segment(
                [Pos2::new(spine_x, top), Pos2::new(spine_x, mid_bot)],
                Stroke::new(1.25_f32 * stroke_scale, fg),
            );

            // Inner page line inside bottom page block
            painter.line_segment(
                [
                    Pos2::new(left + 1.9 * s, (mid_bot + bot) * 0.5),
                    Pos2::new(right - 1.0 * s, (mid_bot + bot) * 0.5),
                ],
                Stroke::new(1.05_f32 * stroke_scale, fg),
            );

            // Two horizontal title rules on cover face
            let rule_stroke = Stroke::new(1.3_f32 * stroke_scale, fg);
            painter.line_segment(
                [
                    Pos2::new(spine_x + 1.9 * s, c.y - 3.3 * s),
                    Pos2::new(right - 1.8 * s, c.y - 3.3 * s),
                ],
                rule_stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(spine_x + 1.9 * s, c.y - 1.0 * s),
                    Pos2::new(right - 2.8 * s, c.y - 1.0 * s),
                ],
                rule_stroke,
            );
        }
    }
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn query_mode_menu_row(
    ui: &mut Ui,
    mode: QueryMode,
    selected: bool,
    dark_mode: bool,
) -> Response {
    query_mode_menu_row_locale(ui, mode, selected, dark_mode, i18n::UiLocale::Ja)
}

pub fn query_mode_menu_row_locale(
    ui: &mut Ui,
    mode: QueryMode,
    selected: bool,
    dark_mode: bool,
    locale: UiLocale,
) -> Response {
    let label = mode.label_locale(locale);
    let font_id = FontId::proportional(12.5);
    let text_w = ui.fonts(|f| {
        f.layout_no_wrap(label.to_string(), font_id.clone(), Color32::WHITE)
            .size()
            .x
    });
    let desired_w = ui.available_width().max(212.0).max(text_w + 40.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(desired_w, 28.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if selected {
            let pal = resolve_button_palette(ui, dark_mode, true, true, resp.hovered());
            painter.rect(
                rect,
                CornerRadius::same(5),
                pal.fill,
                pal.border,
                StrokeKind::Inside,
            );
        } else if resp.hovered() {
            painter.rect_filled(rect, CornerRadius::same(5), ui.visuals().widgets.hovered.bg_fill);
        }

        let fg = if selected {
            ui.visuals().strong_text_color()
        } else {
            ui.visuals().text_color()
        };
        let icon_center = Pos2::new(rect.min.x + 14.0, rect.center().y);
        let accent = selected.then_some(Color32::from_rgba_unmultiplied(59, 130, 246, 95));
        paint_query_mode_glyph(painter, icon_center, 0.84, mode, fg, accent);

        painter.text(
            Pos2::new(rect.min.x + 28.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font_id,
            fg,
        );
    }

    attach_tooltip(resp, mode.tooltip_locale(locale))
}

pub fn history_banner_dismiss_button(ui: &mut Ui, dark_mode: bool, tooltip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    if ui.is_rect_visible(rect) {
        let pal = resolve_button_palette(ui, dark_mode, false, true, resp.hovered());
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(5),
            pal.fill,
            pal.border,
            StrokeKind::Inside,
        );

        let c = rect.center();
        let d = 3.2_f32;
        let s = Stroke::new(1.5_f32, pal.fg);
        painter.line_segment([Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)], s);
        painter.line_segment([Pos2::new(c.x - d, c.y + d), Pos2::new(c.x + d, c.y - d)], s);
    }

    attach_tooltip(resp, tooltip)
}

fn draw_copy_or_check_glyph(painter: &Painter, ic: Pos2, copied: bool, fg: Color32) {
    if copied {
        let check_pts = vec![
            Pos2::new(ic.x - 4.4, ic.y + 0.2),
            Pos2::new(ic.x - 1.2, ic.y + 3.5),
            Pos2::new(ic.x + 4.6, ic.y - 3.2),
        ];
        painter.add(Shape::Path(PathShape::line(
            check_pts,
            Stroke::new(1.8_f32, fg),
        )));
    } else {
        let (front_rect, back_sheet) = overlapping_squares_geometry(ic);
        let s = Stroke::new(1.5_f32, fg);
        painter.rect_stroke(front_rect, CornerRadius::same(2), s, StrokeKind::Inside);
        painter.add(Shape::Path(PathShape::line(back_sheet.to_vec(), s)));
    }
}

pub fn overlapping_squares_geometry(ic: Pos2) -> (Rect, [Pos2; 5]) {
    let front_rect =
        Rect::from_center_size(Pos2::new(ic.x + 1.6, ic.y + 1.6), egui::vec2(9.0, 10.2));
    let back_sheet = [
        Pos2::new(ic.x - 2.9, ic.y + 3.4),
        Pos2::new(ic.x - 4.8, ic.y + 3.4),
        Pos2::new(ic.x - 4.8, ic.y - 6.0),
        Pos2::new(ic.x + 3.6, ic.y - 6.0),
        Pos2::new(ic.x + 3.6, ic.y - 3.5),
    ];
    (front_rect, back_sheet)
}

pub fn spinner_arc_points(center: Pos2, radius: f32, time_secs: f64, segments: usize) -> Vec<Pos2> {
    let segs = segments.max(4);
    let sweep = 3.0 * FRAC_PI_2; // 270 degrees
    let start_angle = ((time_secs * 5.5).rem_euclid(f64::from(TAU))) as f32;

    let mut pts = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let frac = (i as f32) / (segs as f32);
        let angle = start_angle + sweep * frac;
        let (sin_a, cos_a) = angle.sin_cos();
        pts.push(Pos2::new(
            center.x + cos_a * radius,
            center.y + sin_a * radius,
        ));
    }
    pts
}

pub fn crescent_moon_points(c: Pos2) -> Vec<Pos2> {
    let (mut outline, inner_arc) = build_crescent_arcs(c);
    for p in inner_arc[1..CRESCENT_ARC_SEGMENTS].iter().rev() {
        outline.push(*p);
    }
    outline
}

fn build_crescent_arcs(c: Pos2) -> (Vec<Pos2>, Vec<Pos2>) {
    let r1 = CRESCENT_OUTER_RADIUS;
    let r2 = CRESCENT_INNER_RADIUS;
    let offset = CRESCENT_CUTOUT_OFFSET;
    let c2 = c + offset;
    let d = offset.length();

    // Exact circle-circle intersection angle around `c`
    let base_angle = offset.y.atan2(offset.x);
    let cos_alpha = ((r1 * r1 + d * d - r2 * r2) / (2.0 * r1 * d)).clamp(-1.0, 1.0);
    let alpha = cos_alpha.acos();

    let outer_start = base_angle + alpha;
    let outer_end = base_angle + TAU - alpha;

    let mut outer_arc = Vec::with_capacity(CRESCENT_ARC_SEGMENTS + 1);
    for i in 0..=CRESCENT_ARC_SEGMENTS {
        let t = (i as f32) / (CRESCENT_ARC_SEGMENTS as f32);
        let theta = outer_start + (outer_end - outer_start) * t;
        let (sin_t, cos_t) = theta.sin_cos();
        outer_arc.push(Pos2::new(c.x + cos_t * r1, c.y + sin_t * r1));
    }

    let tip_start = outer_arc[0];
    let tip_end = outer_arc[CRESCENT_ARC_SEGMENTS];
    let mut inner_start = (tip_start.y - c2.y).atan2(tip_start.x - c2.x);
    let mut inner_end = (tip_end.y - c2.y).atan2(tip_end.x - c2.x);

    // Ensure we sweep along the interior (concave cutout) side of circle `c2`
    while inner_end <= inner_start {
        inner_end += TAU;
    }
    if inner_end - inner_start > std::f32::consts::PI {
        inner_start += TAU;
        std::mem::swap(&mut inner_start, &mut inner_end);
        let mut inner_arc = Vec::with_capacity(CRESCENT_ARC_SEGMENTS + 1);
        for i in 0..=CRESCENT_ARC_SEGMENTS {
            let t = 1.0 - (i as f32) / (CRESCENT_ARC_SEGMENTS as f32);
            let phi = inner_start + (inner_end - inner_start) * t;
            let (sin_p, cos_p) = phi.sin_cos();
            inner_arc.push(Pos2::new(c2.x + cos_p * r2, c2.y + sin_p * r2));
        }
        inner_arc[0] = tip_start;
        inner_arc[CRESCENT_ARC_SEGMENTS] = tip_end;
        return (outer_arc, inner_arc);
    }

    let mut inner_arc = Vec::with_capacity(CRESCENT_ARC_SEGMENTS + 1);
    for i in 0..=CRESCENT_ARC_SEGMENTS {
        let t = (i as f32) / (CRESCENT_ARC_SEGMENTS as f32);
        let phi = inner_start + (inner_end - inner_start) * t;
        let (sin_p, cos_p) = phi.sin_cos();
        inner_arc.push(Pos2::new(c2.x + cos_p * r2, c2.y + sin_p * r2));
    }
    inner_arc[0] = tip_start;
    inner_arc[CRESCENT_ARC_SEGMENTS] = tip_end;

    (outer_arc, inner_arc)
}

include!("app_icon.rs");

const DIGIT_GLYPHS_5X7: [[u8; 7]; 10] = [
    // 0
    [
        0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
    ],
    // 1
    [
        0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
    ],
    // 2
    [
        0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111,
    ],
    // 3
    [
        0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
    ],
    // 4
    [
        0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
    ],
    // 5
    [
        0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
    ],
    // 6
    [
        0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
    ],
    // 7
    [
        0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
    ],
    // 8
    [
        0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
    ],
    // 9
    [
        0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
    ],
];

fn push_digit_cells_5x7(
    digit: usize,
    origin_x: f32,
    origin_y: f32,
    cell_w: f32,
    cell_h: f32,
    out: &mut Vec<(f32, f32, f32, f32)>,
) {
    let rows = &DIGIT_GLYPHS_5X7[digit.min(9)];
    for (row_idx, &mask) in rows.iter().enumerate() {
        let y0 = origin_y + (row_idx as f32) * cell_h;
        let y1 = y0 + cell_h;
        for col_idx in 0..5 {
            if (mask & (1 << (4 - col_idx))) != 0 {
                let x0 = origin_x + (col_idx as f32) * cell_w;
                let x1 = x0 + cell_w;
                out.push((x0, y0, x1, y1));
            }
        }
    }
}

fn sdf_axis_box(px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32) -> f32 {
    let cx = (x0 + x1) * 0.5;
    let cy = (y0 + y1) * 0.5;
    let hx = (x1 - x0) * 0.5;
    let hy = (y1 - y0) * 0.5;
    let dx = (px - cx).abs() - hx;
    let dy = (py - cy).abs() - hy;
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0)
}

/// Generates a high-contrast amber/orange rounded-square RGBA (`size * size * 4` bytes) tray countdown icon
/// displaying `remaining_secs` (`1..=99`, typically `1..=30`) in crisp white numerals.
pub fn generate_countdown_icon_rgba(size: u32, remaining_secs: u32) -> Vec<u8> {
    if size == 0 {
        return Vec::new();
    }
    let secs = remaining_secs.clamp(1, 99);
    let sz = size as usize;
    let mut buf = vec![0u8; sz * sz * 4];
    let s = size as f32;
    let center = s * 0.5;
    let margin = (s * 0.04).max(0.75);
    let half_extent = (center - margin).max(1.0);
    let corner_radius = s * 0.22;

    let mut cells: Vec<(f32, f32, f32, f32)> = Vec::with_capacity(56);
    if secs < 10 {
        let cell_w = s * (3.0 / 32.0);
        let cell_h = s * (2.75 / 32.0);
        let start_x = ((s - 5.0 * cell_w) * 0.5).round();
        let start_y = ((s - 7.0 * cell_h) * 0.5).round();
        push_digit_cells_5x7(secs as usize, start_x, start_y, cell_w, cell_h, &mut cells);
    } else {
        let tens = (secs / 10) as usize;
        let ones = (secs % 10) as usize;
        let cell_w = s * (2.0 / 32.0);
        let cell_h = s * (2.5 / 32.0);
        let gap = s * (2.0 / 32.0);
        let total_w = 10.0 * cell_w + gap;
        let start_x0 = ((s - total_w) * 0.5).round();
        let start_x1 = start_x0 + 5.0 * cell_w + gap;
        let start_y = ((s - 7.0 * cell_h) * 0.5).round();
        push_digit_cells_5x7(tens, start_x0, start_y, cell_w, cell_h, &mut cells);
        push_digit_cells_5x7(ones, start_x1, start_y, cell_w, cell_h, &mut cells);
    }

    let min_cell_dist = |px: f32, py: f32| -> f32 {
        let mut best = f32::INFINITY;
        for &(x0, y0, x1, y1) in &cells {
            let d = sdf_axis_box(px, py, x0, y0, x1, y1);
            if d < best {
                best = d;
            }
        }
        best
    };

    let scale = s / 32.0;
    let shadow_off_x = 0.55 * scale;
    let shadow_off_y = 0.75 * scale;
    let shadow_expand = 0.45 * scale;

    for y in 0..size {
        for x in 0..size {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;

            let badge_sdf = sdf_rounded_box(px, py, center, center, half_extent, corner_radius);
            let badge_alpha = (0.5 - badge_sdf).clamp(0.0, 1.0);
            if badge_alpha <= 0.0 {
                continue;
            }

            // High-visibility amber-orange gradient: rgb(234, 88, 12) -> rgb(154, 52, 18)
            let grad_t = (((px / s) + (py / s)) * 0.5).clamp(0.0, 1.0);
            let mut r = lerp_f32(234.0, 154.0, grad_t);
            let mut g = lerp_f32(88.0, 52.0, grad_t);
            let mut b = lerp_f32(12.0, 18.0, grad_t);

            // Warm gold inner border: rgb(253, 224, 71)
            let border_dist = (badge_sdf + 0.85).abs();
            let border_cov = (0.95 - border_dist).clamp(0.0, 1.0) * 0.62;
            if border_cov > 0.0 {
                r = lerp_f32(r, 253.0, border_cov);
                g = lerp_f32(g, 224.0, border_cov);
                b = lerp_f32(b, 71.0, border_cov);
            }

            // Subtle dark 1px drop-outline: rgba(15, 23, 42, 180)
            let shadow_d = min_cell_dist(px - shadow_off_x, py - shadow_off_y) - shadow_expand;
            let shadow_cov = (0.5 - shadow_d).clamp(0.0, 1.0) * (180.0 / 255.0);
            if shadow_cov > 0.0 {
                r = lerp_f32(r, 15.0, shadow_cov);
                g = lerp_f32(g, 23.0, shadow_cov);
                b = lerp_f32(b, 42.0, shadow_cov);
            }

            // Pure white foreground numeral: rgb(255, 255, 255)
            let fg_d = min_cell_dist(px, py);
            let fg_cov = (0.5 - fg_d).clamp(0.0, 1.0);
            if fg_cov > 0.0 {
                r = lerp_f32(r, 255.0, fg_cov);
                g = lerp_f32(g, 255.0, fg_cov);
                b = lerp_f32(b, 255.0, fg_cov);
            }

            let idx = ((y as usize) * sz + (x as usize)) * 4;
            buf[idx] = r.round().clamp(0.0, 255.0) as u8;
            buf[idx + 1] = g.round().clamp(0.0, 255.0) as u8;
            buf[idx + 2] = b.round().clamp(0.0, 255.0) as u8;
            buf[idx + 3] = (badge_alpha * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crescent_moon_geometry_is_finite_closed_and_bounded() {
        let center = Pos2::new(16.0, 14.0);
        let pts = crescent_moon_points(center);

        assert!(
            (28..=36).contains(&pts.len()),
            "Unexpected point count: {}",
            pts.len()
        );

        for p in &pts {
            assert!(
                p.x.is_finite() && p.y.is_finite(),
                "Non-finite point: {p:?}"
            );
            let dx = (p.x - center.x).abs();
            let dy = (p.y - center.y).abs();
            let dist = (*p - center).length();
            assert!(dx <= 8.0 && dy <= 8.0, "Point outside 16x16 box: {p:?}");
            assert!(dist <= 8.0, "Point exceeds 8.0 px radius: dist={dist}");
        }

        for i in 0..pts.len() {
            let next = pts[(i + 1) % pts.len()];
            let seg_len = (next - pts[i]).length();
            assert!(
                seg_len > 0.05 && seg_len < 6.0,
                "Abnormal segment: {seg_len}"
            );
        }
    }

    #[test]
    fn ratio_off_center_threshold_detection() {
        assert!(!is_ratio_off_center(0.50));
        assert!(!is_ratio_off_center(0.504));
        assert!(!is_ratio_off_center(0.496));
        assert!(is_ratio_off_center(0.42));
        assert!(is_ratio_off_center(0.51));
    }

    #[test]
    fn spinner_arc_points_remain_finite_and_bounded_across_timestamps() {
        let center = Pos2::new(16.0, 14.0);
        let button_half_min = ICON_BTN_SIZE.x.min(ICON_BTN_SIZE.y) * 0.5; // 14.0 px

        for t in [0.0_f64, 1.23_f64, 100.0_f64] {
            let pts = spinner_arc_points(center, 5.8, t, 20);
            assert_eq!(pts.len(), 21);
            for p in &pts {
                assert!(
                    p.x.is_finite() && p.y.is_finite(),
                    "Non-finite spinner point at t={t}: {p:?}"
                );
                let dist = (*p - center).length();
                assert!(
                    (dist - 5.8).abs() < 1e-3 && dist < button_half_min,
                    "Spinner point out of expected radius at t={t}: dist={dist}"
                );
            }
        }
    }

    #[test]
    fn overlapping_squares_geometry_fits_strictly_inside_16x16_box() {
        let ic = Pos2::new(15.0, 13.0);
        let (front_rect, back_sheet) = overlapping_squares_geometry(ic);

        for corner in [
            front_rect.left_top(),
            front_rect.right_top(),
            front_rect.left_bottom(),
            front_rect.right_bottom(),
        ] {
            assert!(corner.x.is_finite() && corner.y.is_finite());
            assert!(
                (corner.x - ic.x).abs() <= 8.0 && (corner.y - ic.y).abs() <= 8.0,
                "Front sheet corner outside 16x16 box: {corner:?}"
            );
        }

        for p in &back_sheet {
            assert!(p.x.is_finite() && p.y.is_finite());
            assert!(
                (p.x - ic.x).abs() <= 8.0 && (p.y - ic.y).abs() <= 8.0,
                "Back sheet vertex outside 16x16 box: {p:?}"
            );
        }
    }

    #[test]
    fn procedural_app_icon_rgba_dimensions_and_corner_transparency() {
        for size in [32_u32, 64_u32] {
            let rgba = generate_app_icon_rgba(size);
            let sz = size as usize;
            assert_eq!(rgba.len(), sz * sz * 4);

            let alpha_at = |x: usize, y: usize| rgba[(y * sz + x) * 4 + 3];

            // Outer corners outside rounded-square radius must be completely transparent
            assert_eq!(alpha_at(0, 0), 0);
            assert_eq!(alpha_at(sz - 1, 0), 0);
            assert_eq!(alpha_at(0, sz - 1), 0);
            assert_eq!(alpha_at(sz - 1, sz - 1), 0);

            // Interior pixels around center must be fully opaque
            assert_eq!(alpha_at(sz / 2, sz / 2), 255);
            assert_eq!(alpha_at(sz / 3, sz / 3), 255);

            // Crisp white emblem pixels exist inside the icon
            let has_emblem_white = rgba
                .as_chunks::<4>()
                .0
                .iter()
                .any(|px| px[3] == 255 && px[0] >= 240 && px[1] >= 240 && px[2] >= 245);
            assert!(
                has_emblem_white,
                "Expected crisp white emblem pixels at size={size}"
            );
        }
    }

    #[test]
    fn countdown_tray_icon_renders_single_and_double_digits_with_transparent_corners() {
        let icon_5 = generate_countdown_icon_rgba(32, 5);
        let icon_30 = generate_countdown_icon_rgba(32, 30);
        assert_eq!(icon_5.len(), 32 * 32 * 4);
        assert_eq!(icon_30.len(), 32 * 32 * 4);
        assert_ne!(icon_5, icon_30);

        for (label, rgba) in [("5s", &icon_5), ("30s", &icon_30)] {
            let px_at = |x: usize, y: usize| -> [u8; 4] {
                let i = (y * 32 + x) * 4;
                [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
            };

            // Outer corners must be transparent
            assert_eq!(px_at(0, 0)[3], 0, "{label}: top-left corner alpha");
            assert_eq!(px_at(31, 0)[3], 0, "{label}: top-right corner alpha");
            assert_eq!(px_at(0, 31)[3], 0, "{label}: bottom-left corner alpha");
            assert_eq!(px_at(31, 31)[3], 0, "{label}: bottom-right corner alpha");

            // Interior badge pixels must be opaque
            assert_eq!(px_at(16, 16)[3], 255, "{label}: center alpha");
            assert_eq!(px_at(6, 6)[3], 255, "{label}: upper-left badge alpha");

            // Central glyph region [4..28, 6..26] must contain pure white numeral foreground pixels
            let mut white_count = 0usize;
            for y in 6..26 {
                for x in 4..28 {
                    let p = px_at(x, y);
                    if p == [255, 255, 255, 255] {
                        white_count += 1;
                    }
                }
            }
            assert!(
                white_count >= 20,
                "{label}: expected crisp pure-white numeral pixels, found {white_count}"
            );
        }
    }

    #[test]
    fn pair_lock_and_query_mode_procedural_icons_render_cleanly_in_headless_egui() {
        let screen_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(480.0, 240.0));
        for dark in [true, false] {
            let ctx = egui::Context::default();
            let mut rects = Vec::new();
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen_rect),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            rects.push(
                                toolbar_icon_button(
                                    ui,
                                    ToolbarIcon::PairLock { locked: false },
                                    dark,
                                    false,
                                )
                                .rect,
                            );
                            rects.push(
                                toolbar_icon_button(
                                    ui,
                                    ToolbarIcon::PairLock { locked: true },
                                    dark,
                                    true,
                                )
                                .rect,
                            );
                            for mode in QueryMode::ALL {
                                rects.push(
                                    toolbar_icon_button(
                                        ui,
                                        ToolbarIcon::QueryModeIcon { mode },
                                        dark,
                                        mode != QueryMode::Auto,
                                    )
                                    .rect,
                                );
                            }
                        });
                        for mode in QueryMode::ALL {
                            let row_resp =
                                query_mode_menu_row(ui, mode, mode == QueryMode::Auto, dark);
                            assert!(row_resp.rect.width() >= 212.0);
                            assert!((row_resp.rect.height() - 28.0).abs() < 1e-3);
                        }
                    });
                },
            );

            assert_eq!(rects.len(), 5);
            for r in &rects {
                assert!(
                    (r.width() - ICON_BTN_SIZE.x).abs() < 1e-3
                        && (r.height() - ICON_BTN_SIZE.y).abs() < 1e-3,
                    "Unexpected toolbar icon button rect: {r:?}"
                );
            }
            assert!(
                !out.shapes.is_empty(),
                "Expected non-empty painted shapes for PairLock and QueryModeIcon"
            );
        }
    }

    #[test]
    fn language_swap_icon_button_paints_and_handles_hover_and_click_in_dark_and_light_modes() {
        let screen_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(240.0, 120.0));

        for dark in [true, false] {
            let ctx = egui::Context::default();
            let mut btn_rect = Rect::NOTHING;
            let mut clicked = false;

            // Pass 1: initial layout & vector paint verification
            let out_initial = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen_rect),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let resp = language_swap_icon_button(
                            ui,
                            "翻訳方向を入れ替え（日本語 → 英語 に切替）",
                            dark,
                        );
                        btn_rect = resp.rect;
                        clicked = resp.clicked();
                    });
                },
            );
            assert!(
                (btn_rect.width() - SWAP_ICON_BTN_SIZE.x).abs() < 1e-3
                    && (btn_rect.height() - SWAP_ICON_BTN_SIZE.y).abs() < 1e-3,
                "Expected 28x28 swap icon button rect (dark={dark}), got {btn_rect:?}"
            );
            assert!(
                !out_initial.shapes.is_empty(),
                "Expected non-empty vector shapes for language_swap_icon_button (dark={dark})"
            );
            assert!(!clicked);

            // Pass 2: pointer hover + primary press switches cursor to PointingHand
            let pos = btn_rect.center();
            let out_press = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen_rect),
                    events: vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed: true,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let resp = language_swap_icon_button(
                            ui,
                            "翻訳方向を入れ替え（日本語 → 英語 に切替）",
                            dark,
                        );
                        clicked = resp.clicked();
                    });
                },
            );
            assert_eq!(
                out_press.platform_output.cursor_icon,
                CursorIcon::PointingHand,
                "Interactive swap button must set PointingHand cursor on hover (dark={dark})"
            );
            assert!(!clicked);

            // Pass 3: primary release fires clicked()
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen_rect),
                    events: vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed: false,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let resp = language_swap_icon_button(
                            ui,
                            "翻訳方向を入れ替え（日本語 → 英語 に切替）",
                            dark,
                        );
                        clicked = resp.clicked();
                    });
                },
            );
            assert!(
                clicked,
                "Expected primary click on language_swap_icon_button to succeed (dark={dark})"
            );

            // Also verify 28x26 height-flexible variant for the single-row middle output bar
            let mut sized_rect = Rect::NOTHING;
            let out_sized = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen_rect),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        sized_rect = language_swap_icon_button_sized(
                            ui,
                            egui::vec2(28.0, 26.0),
                            "翻訳方向を入れ替え",
                            dark,
                        )
                        .rect;
                    });
                },
            );
            assert!(
                (sized_rect.width() - 28.0).abs() < 1e-3
                    && (sized_rect.height() - 26.0).abs() < 1e-3,
                "Expected 28x26 swap icon button rect (dark={dark}), got {sized_rect:?}"
            );
            assert!(!out_sized.shapes.is_empty());
        }
    }

    #[test]
    fn output_bar_toggle_icon_buttons_paint_and_handle_hover_and_click_across_all_variants_and_themes()
    {
        let screen_rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(320.0, 140.0));
        let cases = [
            (OutputBarToggleIcon::HistoryRetain, false, "履歴保持: オフ"),
            (
                OutputBarToggleIcon::HistoryRetain,
                true,
                "履歴保持: オン（現在 12 件）",
            ),
            (
                OutputBarToggleIcon::HideSourceText { hidden: false },
                false,
                "原文非表示: オフ",
            ),
            (
                OutputBarToggleIcon::HideSourceText { hidden: true },
                true,
                "原文非表示: オン",
            ),
            (
                OutputBarToggleIcon::HistoryListEdit,
                false,
                "履歴リスト編集: オフ",
            ),
            (
                OutputBarToggleIcon::HistoryListEdit,
                true,
                "履歴リスト編集: オン",
            ),
        ];

        for dark in [true, false] {
            let mut open_eye_shapes = 0usize;
            let mut slashed_eye_shapes = 0usize;

            for (icon, active, tip) in cases {
                let ctx = egui::Context::default();
                let mut btn_rect = Rect::NOTHING;
                let mut clicked = false;

                // Pass 1: initial layout & procedural vector paint verification
                let out_initial = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(screen_rect),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            let resp =
                                output_bar_toggle_icon_button(ui, icon, active, tip, dark);
                            btn_rect = resp.rect;
                            clicked = resp.clicked();
                        });
                    },
                );
                assert!(
                    (btn_rect.width() - COPY_ICON_BTN_SIZE.x).abs() < 1e-3
                        && (btn_rect.height() - COPY_ICON_BTN_SIZE.y).abs() < 1e-3,
                    "Expected exact 30.0x26.0 rect for {icon:?} (active={active}, dark={dark}), got {btn_rect:?}"
                );
                assert!(
                    !out_initial.shapes.is_empty(),
                    "Expected non-empty painted shapes for {icon:?} (active={active}, dark={dark})"
                );
                assert!(!clicked);

                match icon {
                    OutputBarToggleIcon::HideSourceText { hidden: false } => {
                        open_eye_shapes = out_initial.shapes.len();
                    }
                    OutputBarToggleIcon::HideSourceText { hidden: true } => {
                        slashed_eye_shapes = out_initial.shapes.len();
                    }
                    _ => {}
                }

                // Pass 2: pointer hover + primary press sets PointingHand cursor
                let pos = btn_rect.center();
                let out_press = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(screen_rect),
                        events: vec![
                            egui::Event::PointerMoved(pos),
                            egui::Event::PointerButton {
                                pos,
                                button: egui::PointerButton::Primary,
                                pressed: true,
                                modifiers: egui::Modifiers::NONE,
                            },
                        ],
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            clicked =
                                output_bar_toggle_icon_button(ui, icon, active, tip, dark)
                                    .clicked();
                        });
                    },
                );
                assert_eq!(
                    out_press.platform_output.cursor_icon,
                    CursorIcon::PointingHand,
                    "Expected PointingHand cursor on hover for {icon:?} (active={active}, dark={dark})"
                );
                assert!(!clicked);

                // Pass 3: primary release fires clicked()
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(screen_rect),
                        events: vec![
                            egui::Event::PointerMoved(pos),
                            egui::Event::PointerButton {
                                pos,
                                button: egui::PointerButton::Primary,
                                pressed: false,
                                modifiers: egui::Modifiers::NONE,
                            },
                        ],
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            clicked =
                                output_bar_toggle_icon_button(ui, icon, active, tip, dark)
                                    .clicked();
                        });
                    },
                );
                assert!(
                    clicked,
                    "Expected primary click to fire on {icon:?} (active={active}, dark={dark})"
                );
            }

            assert!(
                slashed_eye_shapes > open_eye_shapes,
                "HideSourceText {{ hidden: true }} must add knock-out + foreground slash shapes (dark={dark}): {slashed_eye_shapes} vs {open_eye_shapes}"
            );
        }
    }
}
