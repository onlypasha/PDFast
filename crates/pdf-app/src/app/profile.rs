use crate::ui::viewport::{Fit, Position, Zoom};
use crossbeam_channel::{Receiver, Sender};
use eframe::egui::{Context, vec2};
use std::{
    fmt::Write,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const HISTORY: usize = 10;
pub enum Event {
    Launch(Vec<PathBuf>),
    SaveError,
}
pub struct Connection {
    pub incoming: Receiver<Event>,
    pub save: Sender<String>,
}
#[derive(Default)]
pub struct Profile {
    pub recent: Vec<(PathBuf, Position)>,
    pub dark: Option<bool>,
    zoom: Zoom,
    pub connection: Option<Connection>,
    dirty: Option<Instant>,
}

fn zoom(mode: &str, value: &str) -> Option<Zoom> {
    let scale = value.parse::<f32>().ok()?;
    let fit = match mode {
        "width" => Fit::Width,
        "page" => Fit::Page,
        "manual" if (0.05..=8.).contains(&scale) => Fit::Manual,
        _ => return None,
    };
    scale.is_finite().then_some(Zoom { fit, scale })
}
fn mode(z: Zoom) -> &'static str {
    match z.fit {
        Fit::Width => "width",
        Fit::Page => "page",
        Fit::Manual => "manual",
    }
}

impl Profile {
    pub fn load(data: &str) -> Self {
        let mut p = Self::default();
        for line in data.lines() {
            let fields = line.splitn(8, '\t').collect::<Vec<_>>();
            match fields.as_slice() {
                ["v1", dark, m, s] => {
                    p.dark = dark.parse().ok();
                    p.zoom = zoom(m, s).unwrap_or_default();
                }
                ["doc", m, s, t, n, x, y, path] if p.recent.len() < HISTORY => {
                    let (Some(zoom), Ok(turns @ 0..=3), Ok(page), Ok(x), Ok(y)) = (
                        zoom(m, s),
                        t.parse::<u8>(),
                        n.parse::<usize>(),
                        x.parse::<f32>(),
                        y.parse::<f32>(),
                    ) else {
                        continue;
                    };
                    let path = PathBuf::from(path);
                    let anchor = vec2(x, y);
                    if anchor.is_finite()
                        && path.is_absolute()
                        && !p.recent.iter().any(|r| r.0 == path)
                    {
                        p.recent.push((
                            path,
                            Position {
                                zoom,
                                turns,
                                page,
                                anchor,
                            },
                        ));
                    }
                }
                _ => {}
            }
        }
        p
    }
    fn encode(&self) -> String {
        let mut out = format!(
            "v1\t{}\t{}\t{}\n",
            self.dark.unwrap_or(false),
            mode(self.zoom),
            self.zoom.scale
        );
        for (path, pos) in &self.recent {
            if let Some(s) = path.to_str().filter(|s| !s.contains(['\r', '\n'])) {
                let _ = writeln!(
                    out,
                    "doc\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    mode(pos.zoom),
                    pos.zoom.scale,
                    pos.turns,
                    pos.page,
                    pos.anchor.x,
                    pos.anchor.y,
                    s
                );
            }
        }
        out
    }
    fn changed(&mut self) {
        self.dirty = Some(Instant::now());
    }
    pub fn clear(&mut self) {
        self.recent.clear();
        self.changed();
        self.flush();
    }
    pub fn opened(&mut self, path: &Path) -> Position {
        let pos = self
            .recent
            .iter()
            .position(|r| r.0 == path)
            .map(|i| self.recent.remove(i).1)
            .unwrap_or(Position {
                zoom: self.zoom,
                anchor: vec2(0.5, 0.),
                ..Default::default()
            });
        self.recent.insert(0, (path.to_owned(), pos));
        self.recent.truncate(HISTORY);
        self.changed();
        pos
    }
    pub fn update(&mut self, path: &Path, pos: Position) {
        if let Some((_, saved)) = self.recent.iter_mut().find(|r| r.0 == path)
            && *saved != pos
        {
            *saved = pos;
            self.changed();
        }
        if self.zoom != pos.zoom {
            self.zoom = pos.zoom;
            self.changed();
        }
    }
    pub fn tick(&mut self, ctx: &Context, dark: bool) {
        if self.connection.is_none() {
            return;
        }
        if self.dark != Some(dark) {
            self.dark = Some(dark);
            self.changed();
        }
        if let Some(now) = self.dirty {
            let wait = Duration::from_millis(750).saturating_sub(now.elapsed());
            if wait.is_zero() {
                self.flush();
            } else {
                ctx.request_repaint_after(wait);
            }
        }
    }
    pub fn flush(&mut self) {
        if self.dirty.take().is_some()
            && let Some(link) = &self.connection
        {
            let _ = link.save.send(self.encode());
        }
    }
}

#[test]
fn history_round_trip_bounded_and_clear_does_not_resurrect() {
    let mut p = Profile::load("v1\ttrue\twidth\t1\nbroken\n");
    let dir = std::env::temp_dir();
    let path = dir.join("résumé 1.pdf");
    for n in 0..11 {
        p.opened(&dir.join(format!("résumé {n}.pdf")));
    }
    let mut pos = p.opened(&path);
    assert!(pos.zoom.fit == Fit::Width);
    pos.zoom = Zoom {
        fit: Fit::Manual,
        scale: 2.5,
    };
    pos.turns = 3;
    pos.page = 42;
    pos.anchor = vec2(0.65, -0.14);
    p.update(&path, pos);
    let mut q = Profile::load(&p.encode());
    assert_eq!(q.dark, Some(true));
    assert_eq!(q.recent.len(), 10);
    assert_eq!(q.recent[0].0, path);
    assert!(q.opened(&path) == pos);
    assert!(q.opened(&dir.join("new.pdf")).zoom == pos.zoom);
    q.clear();
    q.update(&path, pos);
    assert!(Profile::load(&q.encode()).recent.is_empty());
}
