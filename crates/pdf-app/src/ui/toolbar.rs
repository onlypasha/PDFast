use super::{
    Palette, bold,
    icons::{Icon, draw},
    viewport::{Fit, Reading},
};
use crate::app::{App, State};
use eframe::egui::*;
use pdf_core::Filter;

pub(super) fn icon(ui: &mut Ui, p: Palette, kind: Icon, hint: &str, selected: bool) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(32., 32.), Sense::click());
    let down = r.is_pointer_button_down_on();
    if down || r.hovered() || r.has_focus() || selected {
        ui.painter()
            .rect_filled(rect, 8, if down { p.canvas } else { p.hover });
    }
    let color = if !ui.is_enabled() {
        p.secondary.gamma_multiply(0.5)
    } else if selected {
        p.accent
    } else {
        p.ink
    };
    draw(ui.painter(), rect.center(), kind, color);
    r.on_hover_text(hint)
        .on_hover_cursor(CursorIcon::PointingHand)
}

fn recent(ui: &mut Ui, app: &mut App) {
    ui.set_min_width(215.);
    ui.set_max_width(285.);
    let mut open = None;
    for (path, pos) in &app.profile.recent {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let hint = format!("{}\nPage {}", path.display(), pos.page + 1);
        if ui
            .add(Button::new(name.as_ref()).truncate())
            .on_hover_text(hint)
            .clicked()
        {
            open = Some(path.clone());
        }
    }
    if let Some(path) = open {
        app.add(path);
        ui.close();
    }
    ui.separator();
    if ui
        .button("Clear Recent Files")
        .on_hover_text("Remove file paths and saved reading positions")
        .clicked()
    {
        app.profile.clear();
        ui.close();
    }
}

fn menu(ui: &mut Ui, app: &mut App) {
    ui.menu_button("File", |ui| {
        ui.set_min_width(175.);
        if ui
            .add(Button::new("Open PDF…").shortcut_text("Ctrl+O"))
            .clicked()
        {
            app.choose();
            ui.close();
        }
        ui.add_enabled_ui(!app.profile.recent.is_empty(), |ui| {
            ui.menu_button("Recent Files", |ui| recent(ui, app));
        });
        #[cfg(windows)]
        if ui
            .add_enabled(
                app.can_print(),
                Button::new("Print\u{2026}").shortcut_text("Ctrl+P"),
            )
            .clicked()
        {
            app.print(ui.ctx());
            ui.close();
        }
        if ui
            .add_enabled(
                !app.tabs.is_empty(),
                Button::new("Close tab").shortcut_text("Ctrl+W"),
            )
            .clicked()
        {
            app.close(app.active);
            ui.close();
        }
        ui.separator();
        #[cfg(windows)]
        if ui
            .button("Set as default reader\u{2026}")
            .on_hover_text("Register PDFast for this user and open Windows Settings")
            .clicked()
        {
            app.notice = Some(if pdf_windows::register_reader().is_ok() {
                "Choose PDFast for .pdf files in Windows Settings."
            } else {
                "Could not open default app settings."
            });
            ui.close();
        }
        #[cfg(all(windows, target_arch = "x86_64"))]
        if let Some(updater) = &mut app.updater
            && ui
                .add_enabled(!updater.busy(), Button::new("Check for Updates"))
                .clicked()
        {
            updater.start(true);
            ui.close();
        }
        if ui.button("Quit").clicked() {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    });
    ui.menu_button("View", |ui| {
        ui.set_min_width(185.);
        if let Some(tab) = app.tabs.get_mut(app.active)
            && matches!(tab.state, State::Ready(_))
        {
            let v = &mut tab.view;
            if ui
                .add(Button::new("Find…").shortcut_text("Ctrl+F"))
                .clicked()
            {
                v.text.find.show();
                ui.close();
            }
            if ui
                .add(Button::new("Toggle sidebar").shortcut_text("F4"))
                .clicked()
            {
                v.sidebar.toggle();
                ui.close();
            }
            if ui
                .add(Button::new("Go to page…").shortcut_text("Ctrl+G"))
                .clicked()
            {
                v.focus = true;
                ui.close();
            }
            if ui
                .add(Button::new("Actual size").shortcut_text("Ctrl+0"))
                .clicked()
            {
                v.actual();
                ui.close();
            }
            if ui.button("Fit to width").clicked() {
                v.fit_to(Fit::Width);
                ui.close();
            }
            if ui.button("Fit to page").clicked() {
                v.fit_to(Fit::Page);
                ui.close();
            }
            if ui
                .add(Button::new("Rotate clockwise").shortcut_text("Ctrl+R"))
                .clicked()
            {
                v.rotate();
                ui.close();
            }
            ui.separator();
        }
        let label = if app.fullscreen {
            "Exit full screen"
        } else {
            "Full screen"
        };
        if ui.add(Button::new(label).shortcut_text("F11")).clicked() {
            app.fullscreen(ui.ctx());
            ui.close();
        }
        if ui.checkbox(&mut app.dark, "Dark theme").changed() {
            ui.close();
        }
    });
}

fn controls(ui: &mut Ui, p: Palette, v: &mut Reading, count: usize, compact: bool) {
    ui.spacing_mut().item_spacing.x = 3.;
    if ui
        .add_enabled_ui(v.page > 0, |ui| {
            icon(ui, p, Icon::Up, "Previous page  ·  Page Up", false)
        })
        .inner
        .clicked()
    {
        v.jump(v.page.saturating_sub(1));
    }
    let id = ui.id().with("page");
    if !ui.memory(|m| m.has_focus(id)) {
        v.field = (v.page + 1).to_string();
    }
    let field = Frame::new()
        .fill(p.field)
        .corner_radius(7)
        .inner_margin(Margin::symmetric(5, 4))
        .show(ui, |ui| {
            TextEdit::singleline(&mut v.field)
                .id(id)
                .frame(false)
                .desired_width(47.)
                .horizontal_align(Align::Center)
                .char_limit(5)
                .show(ui)
        })
        .inner;
    if std::mem::take(&mut v.focus) || field.response.clicked() {
        field.response.request_focus();
        let mut state = field.state;
        state.cursor.set_char_range(Some(text::CCursorRange::two(
            text::CCursor::new(0),
            text::CCursor::new(v.field.chars().count()),
        )));
        state.store(ui.ctx(), id);
    }
    if field.response.lost_focus()
        && !ui.input(|i| i.key_pressed(Key::Escape))
        && let Ok(n) = v.field.parse::<usize>()
    {
        v.jump(n.clamp(1, count) - 1);
    }
    field.response.on_hover_text("Go to page  ·  Ctrl+G");
    ui.label(RichText::new(format!(" /  {count}")).color(p.secondary));
    if ui
        .add_enabled_ui(v.page + 1 < count, |ui| {
            icon(ui, p, Icon::Down, "Next page  ·  Page Down", false)
        })
        .inner
        .clicked()
    {
        v.jump((v.page + 1).min(count - 1));
    }
    ui.add_space(8.);
    ui.separator();
    ui.add_space(8.);
    if icon(ui, p, Icon::Minus, "Zoom out  ·  Ctrl+−", false).clicked() {
        v.zoom(1. / 1.2);
    }
    if ui
        .add_sized(
            [56., 29.],
            Button::new(format!("{:.0}%", v.scale * 100.)).frame(false),
        )
        .on_hover_text("Actual size  ·  Ctrl+0")
        .clicked()
    {
        v.actual();
    }
    if icon(ui, p, Icon::Plus, "Zoom in  ·  Ctrl++", false).clicked() {
        v.zoom(1.2);
    }
    if compact {
        return;
    }
    ui.add_space(6.);
    if icon(ui, p, Icon::Width, "Fit to width", v.fit == Fit::Width).clicked() {
        v.fit_to(Fit::Width);
    }
    if icon(ui, p, Icon::Page, "Fit to page", v.fit == Fit::Page).clicked() {
        v.fit_to(Fit::Page);
    }
}

fn tabs(ctx: &Context, app: &mut App, p: Palette) {
    let mut close = None;
    let mut moved = None;
    TopBottomPanel::top("tabs")
        .frame(
            Frame::NONE
                .fill(p.field)
                .inner_margin(Margin::symmetric(8, 4)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.;
                let width = ui.available_width() - 40.;
                ScrollArea::horizontal()
                    .scroll_source(scroll_area::ScrollSource {
                        drag: false,
                        ..Default::default()
                    })
                    .max_width(width)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (i, tab) in app.tabs.iter().enumerate() {
                            let active = i == app.active;
                            let size =
                                vec2((width / app.tabs.len() as f32 - 4.).clamp(126., 216.), 32.);
                            let (r, _) = ui.allocate_exact_size(size, Sense::hover());
                            let mut label = r;
                            label.max.x -= 28.;
                            let response = ui.interact(
                                label,
                                Id::new(("tab", tab.id)),
                                Sense::click_and_drag(),
                            );
                            if (response.dragged() || response.drag_stopped())
                                && let Some(at) = ui.input(|i| i.pointer.interact_pos())
                                && (at.y - r.center().y).abs() < 42.
                            {
                                let stride = size.x + ui.spacing().item_spacing.x;
                                let shift = ((at.x - r.center().x) / stride).round() as isize;
                                let dest = i.saturating_add_signed(shift).min(app.tabs.len() - 1);
                                let x = if dest > i {
                                    r.right() + 2.
                                } else {
                                    r.left() - 2.
                                } + (dest as f32 - i as f32) * stride;
                                ui.painter().vline(
                                    x,
                                    r.y_range().shrink(3.),
                                    Stroke::new(2_f32, p.accent),
                                );
                                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                                if response.drag_stopped() {
                                    moved = Some((i, dest));
                                }
                            }
                            if response.clicked() {
                                app.active = i;
                            }
                            if response.middle_clicked() {
                                close = Some(i);
                            }
                            if active || response.hovered() {
                                ui.painter().rect_filled(
                                    r,
                                    8,
                                    if active { p.base } else { p.hover },
                                );
                            }
                            let name = tab.name();
                            let mut job = eframe::egui::text::LayoutJob::simple_singleline(
                                name,
                                if active {
                                    bold(13.5)
                                } else {
                                    FontId::proportional(13.5)
                                },
                                if active { p.ink } else { p.secondary },
                            );
                            job.wrap =
                                epaint::text::TextWrapping::truncate_at_width(label.width() - 18.);
                            let galley = ui.fonts_mut(|f| f.layout_job(job));
                            ui.painter().galley(
                                label.left_center() + vec2(11., -galley.size().y / 2.),
                                galley,
                                p.ink,
                            );
                            let cr = Rect::from_center_size(
                                r.right_center() - vec2(16., 0.),
                                Vec2::splat(23.),
                            );
                            let x = ui.interact(cr, Id::new(("close", tab.id)), Sense::click());
                            if x.hovered() {
                                ui.painter().rect_filled(cr, 6, p.canvas);
                            }
                            draw(ui.painter(), cr.center(), Icon::Close, p.secondary);
                            if x.on_hover_text("Close tab  ·  Ctrl+W").clicked() {
                                close = Some(i);
                            }
                            let last_id = Id::new("last_active");
                            if active && ui.data_mut(|d| d.get_temp::<u64>(last_id)) != Some(tab.id)
                            {
                                response.scroll_to_me(Some(Align::Center));
                                ui.data_mut(|d| d.insert_temp(last_id, tab.id));
                            }
                            response.on_hover_text(tab.path.display().to_string());
                        }
                    });
                if icon(ui, p, Icon::Plus, "Open PDF  ·  Ctrl+O", false).clicked() {
                    app.choose();
                }
            });
        });
    if let Some(i) = close {
        app.close(i);
    } else if let Some((from, to)) = moved {
        app.reorder(from, to);
    }
}

pub fn show(ctx: &Context, app: &mut App) {
    let p = Palette::new(app.dark);
    let dark = app.dark;
    TopBottomPanel::top("toolbar")
        .frame(
            Frame::NONE
                .fill(p.base)
                .inner_margin(Margin::symmetric(12, 8)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.set_height(32.);
                ui.spacing_mut().item_spacing.x = 2.;
                ui.scope(|ui| {
                    ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                    menu(ui, app);
                });
                if let Some(tab) = app.tabs.get_mut(app.active)
                    && let State::Ready(doc) = &tab.state
                {
                    let compact = ui.max_rect().width() < 808.;
                    if icon(
                        ui,
                        p,
                        Icon::Sidebar,
                        "Toggle sidebar  ·  F4",
                        tab.view.sidebar.open,
                    )
                    .clicked()
                    {
                        tab.view.sidebar.toggle();
                    }
                    let start = ui.max_rect().center().x - if compact { 155. } else { 196. };
                    ui.add_space((start - ui.next_widget_position().x).max(0.));
                    ui.push_id(tab.id, |ui| {
                        controls(ui, p, &mut tab.view, doc.sizes.len(), compact)
                    });
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon(
                        ui,
                        p,
                        if app.dark { Icon::Sun } else { Icon::Moon },
                        if app.dark {
                            "Use light theme"
                        } else {
                            "Use dark theme"
                        },
                        false,
                    )
                    .clicked()
                    {
                        app.dark = !app.dark;
                    }
                    if let Some(tab) = app.tabs.get_mut(app.active)
                        && matches!(tab.state, State::Ready(_))
                    {
                        let v = &mut tab.view;
                        if icon(
                            ui,
                            p,
                            Icon::Find,
                            "Find in document  ·  Ctrl+F",
                            v.text.find.open,
                        )
                        .clicked()
                        {
                            if v.text.find.open {
                                v.text.find.close();
                            } else {
                                v.text.find.show();
                            }
                        }
                        let response = icon(
                            ui,
                            p,
                            Icon::Filter,
                            "Reading filter",
                            v.filter != Filter::Original,
                        );
                        Popup::menu(&response).show(|ui| {
                            ui.set_min_width(140.);
                            for (mode, label) in [
                                (Filter::Original, "Original"),
                                (Filter::Sepia, "Sepia"),
                                (Filter::Dark, "Dark"),
                            ] {
                                if ui.selectable_value(&mut v.filter, mode, label).clicked() {
                                    ui.close();
                                }
                            }
                        });
                        if icon(ui, p, Icon::Rotate, "Rotate clockwise  ·  Ctrl+R", false).clicked()
                        {
                            v.rotate();
                        }
                    }
                });
            });
        });
    if dark != app.dark {
        ctx.set_theme(if app.dark { Theme::Dark } else { Theme::Light });
    }
    if !app.tabs.is_empty() {
        tabs(ctx, app, p);
    }
}
