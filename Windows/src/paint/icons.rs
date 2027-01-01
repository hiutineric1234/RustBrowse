//! Hand-drawn toolbar symbols, branding and the home screen illustration.
use super::*;

impl Canvas {
    pub fn logo(&self, x: i32, y: i32, r: i32, bg: u32, fg: u32) {
        let (x, y, r) = (x as f32, y as f32, r as f32);
        self.circle(x, y, r, fg);
        self.circle(x + r * 0.35, y - r * 0.28, r * 0.87, bg);
        self.glint(x + r * 0.49, y - r * 0.42, r * 0.25, 0xe9d2a3);
    }
    fn glint(&self, x: f32, y: f32, r: f32, c: u32) {
        for i in 0..8 {
            let t = i as f32 / 8.;
            let rr = r * 0.33 * (1. - t).powi(3) + 0.35;
            for (dx, dy) in [(-1., 0.), (1., 0.), (0., -1.), (0., 1.)] {
                self.circle(x + dx * r * t, y + dy * r * t, rr, c);
            }
        }
    }
    pub fn icon(&self, name: &str, x: i32, y: i32, c: u32) {
        let line = |p: &[(i32, i32)]| {
            self.line(
                &p.iter().map(|(a, b)| (x + a, y + b)).collect::<Vec<_>>(),
                c,
                1.65,
            )
        };
        match name {
            "back" => {
                line(&[(7, 0), (-7, 0), (-1, -6)]);
                line(&[(-7, 0), (-1, 6)]);
            }
            "forward" => {
                line(&[(-7, 0), (7, 0), (1, -6)]);
                line(&[(7, 0), (1, 6)]);
            }
            "reload" => {
                self.arc((x, y), 7, 16., 298., c, 1.6);
                line(&[(6, -8), (6, -4), (2, -4)]);
            }
            "house" => {
                line(&[(-8, -1), (0, -8), (8, -1)]);
                line(&[
                    (-6, -2),
                    (-6, 6),
                    (-2, 6),
                    (-2, 1),
                    (2, 1),
                    (2, 6),
                    (6, 6),
                    (6, -2),
                ]);
            }
            "music" => {
                line(&[(-5, 5), (-5, -6), (6, -8), (6, 3)]);
                self.circle((x - 8) as f32, (y + 5) as f32, 3., c);
                self.circle((x + 3) as f32, (y + 3) as f32, 3., c);
            }
            "sound" => {
                line(&[
                    (-9, -3),
                    (-5, -3),
                    (0, -7),
                    (0, 7),
                    (-5, 3),
                    (-9, 3),
                    (-9, -3),
                ]);
                self.arc((x, y), 5, -48., 96., c, 1.5);
                self.arc((x, y), 9, -48., 96., c, 1.5);
            }
            "private" => {
                line(&[(-6, -1), (-4, -7), (4, -7), (6, -1)]);
                line(&[(-9, -1), (9, -1)]);
                self.arc((x - 4, y + 5), 3, 0., 360., c, 1.5);
                self.arc((x + 4, y + 5), 3, 0., 360., c, 1.5);
                line(&[(-1, 4), (1, 4)]);
            }
            "import" => {
                line(&[(0, -8), (0, 2)]);
                line(&[(-4, -2), (0, 2), (4, -2)]);
                line(&[(-7, 2), (-7, 7), (7, 7), (7, 2)]);
            }
            "new" => {
                line(&[(-6, 0), (6, 0)]);
                line(&[(0, -6), (0, 6)]);
            }
            "close" => {
                line(&[(-4, -4), (4, 4)]);
                line(&[(-4, 4), (4, -4)]);
            }
            "search" => {
                self.arc((x - 2, y - 2), 6, 0., 360., c, 1.7);
                line(&[(3, 3), (8, 8)]);
            }
            "send" => line(&[
                (-8, -1),
                (8, -8),
                (2, 8),
                (-1, 2),
                (-8, -1),
                (-1, 2),
                (8, -8),
            ]),
            "enter" => {
                line(&[(7, -6), (7, 2), (-7, 2), (-3, -2)]);
                line(&[(-7, 2), (-3, 6)]);
            }
            "save" | "saved" => {
                line(&[(-5, -7), (5, -7), (5, 7), (0, 3), (-5, 7), (-5, -7)]);
                if name == "saved" {
                    self.fill(bx(x - 4, y - 6, 9, 10), c);
                }
            }
            "library" => {
                line(&[(-7, -7), (-7, 7)]);
                line(&[(-3, -7), (-3, 7)]);
                line(&[(1, -6), (4, -7), (8, 6), (5, 7), (1, -6)]);
            }
            "sync" => {
                self.arc((x, y), 7, 195., 128., c, 1.6);
                self.arc((x, y), 7, 15., 128., c, 1.6);
                line(&[(6, -8), (6, -4), (2, -4)]);
                line(&[(-6, 8), (-6, 4), (-2, 4)]);
            }
            "game" => {
                line(&[
                    (-8, -4),
                    (-4, -6),
                    (4, -6),
                    (8, -4),
                    (10, 4),
                    (8, 6),
                    (4, 2),
                    (-4, 2),
                    (-8, 6),
                    (-10, 4),
                    (-8, -4),
                ]);
                line(&[(-6, -2), (-2, -2)]);
                line(&[(-4, -4), (-4, 0)]);
                self.circle((x + 3) as f32, (y - 1) as f32, 1.1, c);
                self.circle((x + 6) as f32, (y - 3) as f32, 1.1, c);
            }
            "full" => {
                for (dx, dy) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
                    line(&[(dx * 7, dy * 3), (dx * 7, dy * 7), (dx * 3, dy * 7)]);
                }
            }
            "more" => {
                for r in [-6, 0, 6] {
                    self.circle((x + r) as f32, y as f32, 1.55, c);
                }
            }
            "pin" => {
                line(&[
                    (-1, -7),
                    (7, 1),
                    (5, 2),
                    (0, 0),
                    (-3, 5),
                    (-6, 2),
                    (-1, -2),
                    (-2, -6),
                    (-1, -7),
                ]);
                line(&[(-4, 4), (-8, 8)]);
            }
            "puzzle" => {
                line(&[
                    (-7, -5),
                    (-2, -5),
                    (-2, -8),
                    (1, -9),
                    (3, -8),
                    (3, -5),
                    (7, -5),
                    (7, -1),
                    (4, -1),
                    (3, 1),
                    (4, 3),
                    (7, 3),
                    (7, 7),
                    (-7, 7),
                    (-7, 3),
                    (-9, 2),
                    (-9, 0),
                    (-7, -1),
                    (-7, -5),
                ]);
            }
            "window" => line(&[(-8, -6), (8, -6), (8, 6), (-8, 6), (-8, -6)]),
            "usage" => {
                line(&[(-8, 1), (-5, 1), (-2, -6), (2, 6), (5, -1), (8, -1)]);
            }
            "timer" => {
                self.arc((x, y + 1), 7, 0., 360., c, 1.6);
                line(&[(-2, -9), (2, -9)]);
                line(&[(0, -9), (0, -6)]);
                line(&[(5, -4), (7, -6)]);
                line(&[(0, 1), (3, -2)]);
                self.circle(x as f32, (y + 1) as f32, 1.2, c);
            }
            "history" => {
                self.arc((x, y), 7, 200., 323., c, 1.6);
                line(&[(0, -4), (0, 0), (4, 2)]);
            }
            "moon" => {
                self.arc((x, y), 7, -40., 286., c, 1.6);
                line(&[(-3, -6), (-5, -2), (-3, 3), (2, 4), (6, 2)]);
            }
            "leaf" => {
                line(&[(-6, 5), (-6, 0), (-3, -4), (7, -8), (6, 2), (2, 6), (-6, 5)]);
                line(&[(-8, 8), (2, -2)]);
            }
            "keyboard" => {
                line(&[(-9, -6), (9, -6), (9, 6), (-9, 6), (-9, -6)]);
                for dx in [-6, -2, 2, 6] {
                    line(&[(dx, -2), (dx + 1, -2)]);
                }
                line(&[(-5, 2), (5, 2)]);
            }
            "settings" => {
                for (dy, xx) in [(-6, 3), (0, -3), (6, 2)] {
                    line(&[(-8, dy), (xx - 3, dy)]);
                    line(&[(xx + 3, dy), (8, dy)]);
                    self.arc((x + xx, y + dy), 2, 0., 360., c, 1.65);
                }
            }
            "popout" => {
                line(&[(-1, -6), (-8, -6), (-8, 7), (6, 7), (6, 1)]);
                line(&[(1, -8), (8, -8), (8, -1)]);
                line(&[(8, -8), (-2, 2)]);
            }
            "split" => {
                line(&[(-8, -7), (8, -7), (8, 7), (-8, 7), (-8, -7)]);
                line(&[(0, -7), (0, 7)]);
            }
            "split-down" => {
                line(&[(-8, -7), (8, -7), (8, 7), (-8, 7), (-8, -7)]);
                line(&[(-8, 0), (8, 0)]);
            }
            "spaces" => {
                line(&[(-8, -3), (0, -8), (8, -3), (0, 2), (-8, -3)]);
                line(&[(-8, 1), (0, 6), (8, 1)]);
                line(&[(-8, 5), (0, 10), (8, 5)]);
            }
            "rail" => {
                line(&[(-8, -6), (8, -6), (8, 6), (-8, 6), (-8, -6)]);
                line(&[(-2, -6), (-2, 6)]);
                line(&[(-6, -2), (-5, -2)]);
                line(&[(-6, 1), (-5, 1)]);
            }
            "key" => {
                self.arc((x - 4, y - 3), 4, 0., 360., c, 1.7);
                line(&[(-1, 0), (6, 7), (8, 5)]);
                line(&[(3, 4), (5, 2)]);
            }
            "pencil" => {
                line(&[(-7, 7), (-6, 2), (4, -8), (8, -4), (-2, 6), (-7, 7)]);
                line(&[(2, -6), (6, -2)]);
            }
            "up" => line(&[(-4, 2), (0, -2), (4, 2)]),
            "down" => line(&[(-4, -2), (0, 2), (4, -2)]),
            "prev" => line(&[(3, -6), (-3, 0), (3, 6)]),
            "next-space" => line(&[(-3, -6), (3, 0), (-3, 6)]),
            "next" => line(&[(-2, -4), (2, 0), (-2, 4)]),
            "check" => line(&[(-6, 0), (-2, 4), (6, -5)]),
            "pause" => {
                line(&[(-3, -5), (-3, 5)]);
                line(&[(3, -5), (3, 5)]);
            }
            "globe" => {
                self.arc((x, y), 7, 0., 360., c, 1.4);
                line(&[(-7, 0), (7, 0)]);
                self.pen(c, 1.2, |p| unsafe {
                    GdipDrawEllipseI(self.g, p, x - 3, y - 7, 6, 14);
                });
            }
            _ => {}
        }
    }
    pub fn orbit(&self, x: i32, y: i32, bg: u32) {
        // Fixed illustration. No animation loop, off-screen renderer or texture cache.
        let (x, y) = (x as f32, y as f32);
        let p = self.colors;
        if p.high() {
            self.logo(x as i32, y as i32, 42, bg, p.text);
            return;
        }
        let ring = |original, weight| p.or(original, mix(bg, p.accent, weight));
        for i in 0i32..68 {
            let a = ((i * 187 + 39) % 541 - 270) as f32;
            let b = ((i * i * 89 + 201 * i + 41) % 157 - 78) as f32;
            if a.abs() > 60. || b.abs() > 50. {
                self.circle(
                    x + a,
                    y + b,
                    if i % 8 == 0 { 1.25 } else { 0.72 },
                    ring(
                        [0x204139, 0x394746, 0x39504a, 0x284842][(i % 4) as usize],
                        60,
                    ),
                );
            }
        }
        for (a, b, r) in [
            (83., -43., 4.),
            (-103., 17., 3.),
            (148., 14., 2.5),
            (-56., -43., 2.),
        ] {
            self.glint(x + a, y + b, r, p.secondary_or(0xd2be98));
        }
        let ellipse = |start: i32, end: i32, r: f32, minor: f32, col: u32, stroke: f32| {
            let pts = (start..=end)
                .step_by(2)
                .map(|i| {
                    let t = (i as f32).to_radians();
                    let (u, v) = (r * t.cos(), minor * t.sin());
                    (x + u * 0.953 + v * 0.303, y - u * 0.303 + v * 0.953)
                })
                .collect::<Vec<_>>();
            self.poly(&pts, col, stroke);
        };
        for (r, h, c) in [
            (102., 21., 0x1e3d35),
            (90., 18., 0x36564b),
            (78., 14., 0x1c3630),
        ] {
            ellipse(180, 360, r, h, ring(c, 85), 1.);
        }
        unsafe {
            let mut b = null_mut();
            GdipCreateLineBrush(
                &PointF {
                    X: x - 29.,
                    Y: y - 35.,
                },
                &PointF {
                    X: x + 8.,
                    Y: y + 44.,
                },
                rgb(p.or(0xb7f1d3, p.accent)),
                rgb(p.or(0x214638, mix(bg, p.secondary, 138))),
                WrapModeTile,
                &mut b,
            );
            GdipFillEllipse(self.g, b.cast(), x - 45., y - 45., 90., 90.);
            GdipDeleteBrush(b.cast());
            GdipCreateLineBrush(
                &PointF {
                    X: x - 35.,
                    Y: y - 38.,
                },
                &PointF {
                    X: x + 24.,
                    Y: y + 12.,
                },
                rgb(ring(0x1e3f34, 72)),
                rgb(bg),
                WrapModeTileFlipXY,
                &mut b,
            );
            GdipFillEllipse(self.g, b.cast(), x - 33., y - 43., 79., 79.);
            GdipDeleteBrush(b.cast());
        }
        self.glint(x + 13., y - 13., 8., p.secondary_or(0xe6cf9f));
        ellipse(0, 180, 78., 14., ring(0x294b42, 92), 0.85);
        ellipse(0, 180, 90., 18., ring(0x8ab7a5, 186), 1.1);
        ellipse(0, 180, 102., 21., ring(0x315e4f, 112), 0.85);
        self.circle(x - 63., y + 34., 2.5, p.secondary_or(0xe6cf9f));
    }
}
