mod icons;
pub mod sidebar;
pub mod text;
pub mod toolbar;
pub mod viewport;

use eframe::egui::*;
use icons::{Icon, draw};

#[derive(Clone, Copy)]
pub struct Palette {
    pub base: Color32,
    pub canvas: Color32,
    ink: Color32,
    secondary: Color32,
    hover: Color32,
    accent: Color32,
    field: Color32,
}

impl Palette {
    pub fn new(dark: bool) -> Self {
        let color = |light: u32, night: u32| {
            let [_, r, g, b] = if dark { night } else { light }.to_be_bytes();
            Color32::from_rgb(r, g, b)
        };
        Self {
            base: color(0xfafafc, 0x202125),
            canvas: color(0xe6e7eb, 0x131417),
            ink: color(0x1e1f24, 0xf5f5f7),
            secondary: color(0x646771, 0xb6b8c1),
            hover: color(0xe8e9ee, 0x393b43),
            accent: color(0x0067d5, 0x399aff),
            field: color(0xededf1, 0x303138),
        }
    }
}

pub fn setup(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let mut loaded_ui = false;
    for (name, path) in [
        ("UI", "C:/Windows/Fonts/segoeui.ttf"),
        ("Semibold", "C:/Windows/Fonts/seguisb.ttf"),
    ] {
        let family = if name == "UI" {
            FontFamily::Proportional
        } else {
            FontFamily::Name(name.into())
        };
        if family != FontFamily::Proportional {
            fonts.families.insert(
                family.clone(),
                fonts.families[&FontFamily::Proportional].clone(),
            );
        }
        if cfg!(windows)
            && let Ok(data) = std::fs::read(path)
        {
            if name == "UI" {
                loaded_ui = true;
            }
            fonts
                .font_data
                .insert(name.into(), FontData::from_owned(data).into());
            fonts
                .families
                .get_mut(&family)
                .unwrap()
                .insert(0, name.into());
        }
    }
    #[cfg(windows)]
    if loaded_ui {
        for unused in [
            "Ubuntu-Light",
            "Hack",
            "NotoEmoji-Regular",
            "emoji-icon-font",
        ] {
            fonts.font_data.remove(unused);
            for list in fonts.families.values_mut() {
                list.retain(|f| f != unused);
            }
        }
        if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace)
            && mono.is_empty()
        {
            mono.push("UI".into());
        }
    }
    ctx.set_fonts(fonts);
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.all_styles_mut(|style| {
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(14.));
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(14.));
        style.spacing.button_padding = vec2(9., 5.);
        style.spacing.interact_size.y = 28.;
        style.visuals.menu_corner_radius = CornerRadius::same(10);
        style.visuals.widgets.inactive.corner_radius = CornerRadius::same(7);
        style.animation_time = 0.1;
    });
}
fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("Semibold".into()))
}

pub fn app_icon() -> IconData {
    let mut rgba = Vec::new();
    for y in 0i32..64 {
        for x in 0i32..64 {
            let d = (x - x.clamp(15, 48)).pow(2) + (y - y.clamp(15, 48)).pow(2);
            let x = x + (y - 32) / 4;
            let mark = (15..21).contains(&y) && (13..48).contains(&x)
                || (28..34).contains(&y) && (19..43).contains(&x)
                || (34..49).contains(&y) && (19..26).contains(&x);
            rgba.extend(if d > 225 {
                [0, 0, 0, 0]
            } else if mark {
                [255; 4]
            } else {
                [246, 71 - y as u8 / 2, 71, 255]
            });
        }
    }
    IconData {
        width: 64,
        height: 64,
        rgba,
    }
}

fn document(p: &Painter, c: Pos2) {
    let red = Color32::from_rgb(237, 55, 64);
    let at = |x: f32, y: f32| c + vec2(x, y);
    let paper = Rect::from_center_size(c, vec2(80., 102.));
    let shadow = epaint::Shadow {
        offset: [0, 6],
        blur: 16,
        spread: 0,
        color: Color32::from_black_alpha(32),
    };
    p.add(shadow.as_shape(paper, 12));
    let mut page = Mesh::default();
    let light = Color32::from_rgb(243, 245, 249);
    for (x, y, color) in [
        (-40., 0., light),
        (-40., -40., Color32::WHITE),
        (-37., -48., Color32::WHITE),
        (-30., -51., Color32::WHITE),
        (13., -51., Color32::WHITE),
        (40., -24., Color32::WHITE),
        (40., 41., light),
        (37., 48., light),
        (30., 51., light),
        (-30., 51., light),
        (-37., 48., light),
        (-40., 41., light),
    ] {
        page.colored_vertex(at(x, y), color);
    }
    for i in 1..11 {
        page.add_triangle(0, i, i + 1);
    }
    p.add(page);
    p.add(Shape::convex_polygon(
        vec![
            at(13., -51.),
            at(13., -30.),
            at(15., -26.),
            at(20., -24.),
            at(40., -24.),
        ],
        Color32::from_rgb(211, 216, 226),
        Stroke::NONE,
    ));
    for (i, x) in [6., 23., 16.].into_iter().enumerate() {
        p.rect_filled(
            Rect::from_min_size(at(-25., -28. + i as f32 * 9.), vec2(25. + x, 3.5)),
            2,
            Color32::from_rgb(208, 213, 222),
        );
    }
    let tag = Rect::from_center_size(at(-14., 20.), vec2(71., 31.));
    p.add(
        epaint::Shadow {
            offset: [0, 3],
            blur: 7,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(176, 12, 26, 62),
        }
        .as_shape(tag, 7),
    );
    p.rect_filled(tag, 7, red);
    p.text(
        tag.center() - vec2(0., 1.),
        Align2::CENTER_CENTER,
        "PDF",
        bold(19.),
        Color32::WHITE,
    );
}

fn center_line(ui: &Ui, y: f32, text: &str, font: FontId, color: Color32) {
    let area = ui.max_rect();
    let galley = ui
        .painter()
        .layout(text.to_owned(), font, color, area.width() - 48.);
    ui.painter().galley(
        area.center() + vec2(0., y) - galley.size() / 2.,
        galley,
        color,
    );
}
fn primary(ui: &mut Ui, rect: Rect, label: &str, folder: bool) -> bool {
    let response = ui
        .put(rect, Button::new("").frame(false))
        .on_hover_cursor(CursorIcon::PointingHand);
    let down = response.is_pointer_button_down_on();
    let rect = if down { rect.shrink(1.) } else { rect };
    let fill = if down {
        Color32::from_rgb(0, 78, 171)
    } else if response.hovered() {
        Color32::from_rgb(0, 111, 232)
    } else {
        Color32::from_rgb(0, 99, 211)
    };
    let p = ui.painter();
    if response.has_focus() {
        p.rect_stroke(rect.expand(3.), 12, (2., fill), StrokeKind::Outside);
    }
    p.rect_filled(rect, 10, fill);
    if folder {
        draw(
            p,
            rect.center() - vec2(43., 0.),
            Icon::Folder,
            Color32::WHITE,
        );
    }
    p.text(
        rect.center() + vec2(if folder { 13. } else { 0. }, -1.),
        Align2::CENTER_CENTER,
        label,
        bold(15.),
        Color32::WHITE,
    );
    response.clicked()
}
pub fn start(ui: &mut Ui, p: Palette, app: &mut crate::app::App) {
    if app.profile.recent.is_empty() || ui.available_height() < 330. {
        if welcome(ui, p) {
            app.choose();
        }
        return;
    }
    let area = ui.max_rect();
    let center = area.center();
    let width = (area.width() - 40.).min(720.);
    let left = Rect::from_center_size(center - vec2(width * 0.265, 0.), vec2(width * 0.47, 320.));
    if ui
        .scope_builder(UiBuilder::new().max_rect(left), |ui| welcome(ui, p))
        .inner
    {
        app.choose();
    }
    let height = (50. + app.profile.recent.len() as f32 * 36.).min(area.height() - 32.);
    let right =
        Rect::from_center_size(center + vec2(width * 0.265, 0.), vec2(width * 0.47, height));
    ui.painter()
        .vline(center.x, center.y - 110. ..=center.y + 110., (1., p.field));
    ui.scope_builder(UiBuilder::new().max_rect(right), |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Recent Files").font(bold(16.)).color(p.ink));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(Button::new(RichText::new("Clear").color(p.secondary)).frame(false))
                    .on_hover_text("Remove file paths and saved reading positions")
                    .clicked()
                {
                    app.profile.clear();
                }
            });
        });
        ui.add_space(7.);
        let mut open = None;
        ScrollArea::vertical().id_salt("recent").show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.;
            for (path, pos) in &app.profile.recent {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let width = ui.available_width();
                ui.horizontal(|ui| {
                    let b = Button::selectable(false, name.as_ref()).truncate();
                    if ui
                        .add_sized([width - 91., 32.], b)
                        .on_hover_text(path.display().to_string())
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        open = Some(path.clone());
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("Page {}", pos.page + 1))
                                .size(12.)
                                .color(p.secondary),
                        );
                    });
                });
            }
        });
        if let Some(path) = open {
            app.add(path);
        }
    });
}

pub fn welcome(ui: &mut Ui, p: Palette) -> bool {
    let c = ui.max_rect().center();
    document(ui.painter(), c - vec2(0., 94.));
    center_line(ui, -2., "PDFast", bold(34.), p.ink);
    center_line(
        ui,
        36.,
        "Drag and drop a PDF here to start reading.",
        FontId::proportional(16.),
        p.secondary,
    );
    let open = primary(
        ui,
        Rect::from_center_size(c + vec2(0., 94.), vec2(156., 43.)),
        "Open PDF",
        true,
    );
    center_line(
        ui,
        134.,
        if cfg!(target_os = "macos") {
            "⌘ O"
        } else {
            "Ctrl + O"
        },
        FontId::proportional(13.),
        p.secondary,
    );
    open
}
fn filename(ui: &Ui, name: &str, p: Palette) {
    let s: String = name.chars().take(56).collect();
    center_line(ui, -54., &s, FontId::proportional(15.), p.secondary);
}
pub fn password(
    ui: &mut Ui,
    name: &str,
    input: &mut String,
    wrong: bool,
    focus: &mut bool,
    p: Palette,
) -> (bool, bool) {
    let c = ui.max_rect().center();
    center_line(ui, -96., "Password required", bold(26.), p.ink);
    filename(ui, name, p);
    let response = ui.put(
        Rect::from_center_size(c - vec2(0., 2.), vec2(310., 36.)),
        TextEdit::singleline(input)
            .password(true)
            .hint_text("Document password")
            .margin(Margin::symmetric(11, 8)),
    );
    if std::mem::take(focus) {
        response.request_focus();
    }
    if wrong {
        center_line(
            ui,
            36.,
            "Incorrect password. Try again.",
            FontId::proportional(14.),
            Color32::from_rgb(227, 70, 62),
        );
    }
    let enter = response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    let unlock = primary(
        ui,
        Rect::from_center_size(c + vec2(70., 86.), vec2(130., 38.)),
        "Unlock",
        false,
    );
    let cancel = ui
        .put(
            Rect::from_center_size(c + vec2(-70., 86.), vec2(120., 38.)),
            Button::new("Cancel").frame(false),
        )
        .clicked();
    (
        (enter || unlock) && !input.is_empty(),
        cancel || ui.input(|i| i.key_pressed(Key::Escape)),
    )
}
pub fn failure(ui: &mut Ui, name: &str, message: &str, p: Palette) -> bool {
    center_line(ui, -100., "Couldn’t open PDF", bold(26.), p.ink);
    filename(ui, name, p);
    center_line(ui, 0., message, FontId::proportional(16.), p.ink);
    primary(
        ui,
        Rect::from_center_size(ui.max_rect().center() + vec2(0., 65.), vec2(120., 40.)),
        "Close",
        false,
    )
}
pub fn drop_hint(ctx: &Context, p: Palette) {
    let rect = ctx.content_rect();
    let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("drop")));
    painter.rect_filled(rect, 0, p.base.gamma_multiply(0.95));
    painter.rect_stroke(rect.shrink(14.), 16, (2., p.accent), StrokeKind::Inside);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        "Drop to open",
        bold(24.),
        p.ink,
    );
}
