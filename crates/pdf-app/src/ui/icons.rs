use eframe::egui::*;
use std::f32::consts::TAU;

#[derive(Clone, Copy)]
pub enum Icon {
    Find,
    Sidebar,
    Folder,
    Plus,
    Minus,
    Up,
    Down,
    Rotate,
    Width,
    Page,
    Sun,
    Moon,
    Filter,
    Close,
}

pub fn draw(p: &Painter, c: Pos2, icon: Icon, color: Color32) {
    let stroke = Stroke::new(1.6_f32, color);
    let line = |points: &[(f32, f32)]| {
        p.add(Shape::line(
            points.iter().map(|&(x, y)| c + vec2(x, y)).collect(),
            stroke,
        ));
    };
    let arc = |center: Pos2, r: f32, start: f32, sweep: f32| {
        p.add(Shape::line(
            (0..=32)
                .map(|i| center + Vec2::angled(start + sweep * i as f32 / 32.) * r)
                .collect(),
            stroke,
        ));
    };
    match icon {
        Icon::Find => {
            p.circle_stroke(c - vec2(2., 2.), 6., stroke);
            line(&[(2.5, 2.5), (8., 8.)]);
        }
        Icon::Sidebar => {
            p.rect_stroke(
                Rect::from_center_size(c, vec2(18., 15.)),
                3,
                stroke,
                StrokeKind::Middle,
            );
            line(&[(-2.5, -7.), (-2.5, 7.)]);
        }
        Icon::Folder => {
            line(&[
                (-9., 5.),
                (-9., -6.),
                (-8., -7.),
                (-3., -7.),
                (0., -4.),
                (8., -4.),
                (9., -3.),
                (9., 6.),
                (8., 7.),
                (-8., 7.),
                (-9., 6.),
                (-9., 5.),
            ]);
            line(&[(-9., -1.), (9., -1.)]);
        }
        Icon::Plus | Icon::Minus => {
            line(&[(-6.5, 0.), (6.5, 0.)]);
            if matches!(icon, Icon::Plus) {
                line(&[(0., -6.5), (0., 6.5)]);
            }
        }
        Icon::Close => {
            line(&[(-4., -4.), (4., 4.)]);
            line(&[(4., -4.), (-4., 4.)]);
        }
        Icon::Up => line(&[(-5., 2.), (0., -3.), (5., 2.)]),
        Icon::Down => line(&[(-5., -2.), (0., 3.), (5., -2.)]),
        Icon::Rotate => {
            arc(c + vec2(0., 1.), 7., -0.6, TAU - 0.7);
            line(&[(0., -10.), (4., -5.5), (-1., -2.5)]);
        }
        Icon::Width => {
            for d in [1., -1.] {
                line(&[(d * 8., -7.), (d * 8., 7.)]);
                line(&[(d * 2., -3.), (d * 5., 0.), (d * 2., 3.)]);
            }
            line(&[(-5., 0.), (5., 0.)]);
        }
        Icon::Page => {
            p.rect_stroke(
                Rect::from_center_size(c, vec2(12., 16.)),
                2,
                stroke,
                StrokeKind::Middle,
            );
            line(&[(-3., -3.), (3., -3.)]);
            line(&[(-3., 1.), (3., 1.)]);
        }
        Icon::Sun => {
            p.circle_stroke(c, 4., stroke);
            for i in 0..8 {
                let v = Vec2::angled(TAU * i as f32 / 8.);
                p.line_segment([c + v * 6.5, c + v * 9.], stroke);
            }
        }
        Icon::Moon => {
            arc(c, 8., 0.20, 4.32);
            arc(c + vec2(6.2, -6.2), 8., 1.37, 2.);
        }
        Icon::Filter => {
            p.circle_stroke(c, 8., stroke);
            p.add(Shape::convex_polygon(
                (0..=16)
                    .map(|i| c + Vec2::angled(TAU * (0.25 + i as f32 / 32.)) * 8.)
                    .collect(),
                color,
                Stroke::NONE,
            ));
        }
    }
}
