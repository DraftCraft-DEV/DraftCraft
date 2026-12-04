//! The ribbon's icons, drawn in code (original work, as in `crates/ui-egui/src/icons.rs`).
//!
//! The egui frontend paints its icons with `egui::Painter`; this frontend has a pixel buffer, so each icon here is a
//! short sequence of lines, boxes and dots on a 16×16 grid, scaled to the button (16 for a small button, 32 for a
//! large one). Light strokes are existing geometry, the accent colour is what a command creates, dots are picked
//! points — the same convention the egui set follows.
//!
//! Coverage is stated plainly in `ports/serenity/README.md`: the icons the Home tab, the Quick Access Toolbar and the
//! application menu use are drawn, and anything else falls back to a generic document mark rather than an empty
//! square. Adding one is a match arm here; no image files, no fonts.

use draftcraft_ribbon::Icon;

use crate::Frame;

/// One icon on a 16×16 grid, painted into `(x, y, size, size)`.
///
/// The match in [`draw`] is exhaustive on purpose: a new `Icon` variant upstream fails to compile until it has a
/// drawing, so the ribbon cannot silently show a placeholder square for a command.
pub fn paint(frame: &mut Frame<'_>, x: f64, y: f64, size: f64, icon: Icon, ink: u32, accent: u32) {
    if !size.is_finite() || size < 8.0 {
        return;
    }
    let s = size / 16.0;
    let mut p = Pen { frame, x, y, s, ink, accent };
    draw(&mut p, icon);
}

struct Pen<'a, 'b> {
    frame: &'a mut Frame<'b>,
    x: f64,
    y: f64,
    s: f64,
    ink: u32,
    accent: u32,
}

impl Pen<'_, '_> {
    fn px(&self, ux: f64) -> f64 {
        self.x + ux * self.s
    }
    fn py(&self, uy: f64) -> f64 {
        self.y + uy * self.s
    }
    fn l(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) {
        let (x0, y0, x1, y1) = (self.px(x0), self.py(y0), self.px(x1), self.py(y1));
        self.frame.line(x0, y0, x1, y1, self.ink);
    }
    fn la(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) {
        let (x0, y0, x1, y1) = (self.px(x0), self.py(y0), self.px(x1), self.py(y1));
        self.frame.line(x0, y0, x1, y1, self.accent);
    }
    fn rect(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) {
        self.l(x0, y0, x1, y0);
        self.l(x1, y0, x1, y1);
        self.l(x1, y1, x0, y1);
        self.l(x0, y1, x0, y0);
    }
    fn ra(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) {
        self.la(x0, y0, x1, y0);
        self.la(x1, y0, x1, y1);
        self.la(x1, y1, x0, y1);
        self.la(x0, y1, x0, y0);
    }
    fn dot(&mut self, x: f64, y: f64) {
        let (px, py, r) = (self.px(x), self.py(y), (1.2 * self.s).max(1.0));
        self.frame.dot(px, py, r, self.accent);
    }
    fn poly(&mut self, pts: &[(f64, f64)]) {
        for w in pts.windows(2) {
            self.l(w[0].0, w[0].1, w[1].0, w[1].1);
        }
    }
    fn circle(&mut self, cx: f64, cy: f64, r: f64) {
        self.ellipse(cx, cy, r, r);
    }
    fn ellipse(&mut self, cx: f64, cy: f64, rx: f64, ry: f64) {
        let n = 20;
        let mut prev = (cx + rx, cy);
        for i in 1..=n {
            let a = std::f64::consts::TAU * f64::from(i) / f64::from(n);
            let q = (cx + rx * a.cos(), cy + ry * a.sin());
            self.l(prev.0, prev.1, q.0, q.1);
            prev = q;
        }
    }
    fn arc(&mut self, cx: f64, cy: f64, r: f64, a0: f64, a1: f64) {
        let n = 10;
        let mut prev = (cx + r * a0.to_radians().cos(), cy + r * a0.to_radians().sin());
        for i in 1..=n {
            let a = (a0 + (a1 - a0) * f64::from(i) / f64::from(n)).to_radians();
            let q = (cx + r * a.cos(), cy + r * a.sin());
            self.l(prev.0, prev.1, q.0, q.1);
            prev = q;
        }
    }
    fn arrow(&mut self, x: f64, y: f64, dx: f64, dy: f64) {
        let l = (dx * dx + dy * dy).sqrt().max(1e-6);
        let (ux, uy) = (dx / l, dy / l);
        let (nx, ny) = (-uy, ux);
        self.l(x, y, x - ux * 3.0 + nx * 1.6, y - uy * 3.0 + ny * 1.6);
        self.l(x, y, x - ux * 3.0 - nx * 1.6, y - uy * 3.0 - ny * 1.6);
    }
}

fn draw(p: &mut Pen<'_, '_>, icon: Icon) {
    use Icon::*;
    match icon {
        // ---------- draw ----------
        Line => {
            p.dot(3.0, 12.0);
            p.l(4.0, 11.0, 12.0, 4.0);
            p.dot(13.0, 3.0);
        }
        Polyline => {
            p.dot(2.5, 12.5);
            p.poly(&[(3.0, 11.5), (7.0, 5.0), (10.0, 9.0), (13.5, 3.5)]);
            p.dot(13.5, 3.5);
        }
        Circle => p.circle(8.0, 8.0, 5.5),
        Arc => p.arc(8.0, 11.0, 5.5, 180.0, 360.0),
        Rectangle => p.rect(3.0, 4.5, 13.0, 11.5),
        Polygon => {
            p.poly(&[(8.0, 3.0), (13.5, 6.5), (11.5, 13.0), (4.5, 13.0), (2.5, 6.5), (8.0, 3.0)]);
        }
        Ellipse => p.ellipse(8.0, 8.0, 6.0, 3.5),
        Spline => {
            p.poly(&[(2.0, 11.0), (6.0, 4.0), (10.0, 11.0), (14.0, 4.0)]);
            p.dot(2.0, 11.0);
            p.dot(14.0, 4.0);
        }
        Conic => {
            p.poly(&[(2.0, 12.0), (8.0, 3.0), (14.0, 12.0)]);
            p.dot(2.0, 12.0);
            p.dot(8.0, 3.0);
            p.dot(14.0, 12.0);
        }
        Point => {
            p.l(8.0, 4.0, 8.0, 12.0);
            p.l(4.0, 8.0, 12.0, 8.0);
            p.dot(8.0, 8.0);
        }
        XLine => {
            p.l(1.0, 14.0, 15.0, 2.0);
            p.l(1.0, 2.0, 15.0, 14.0);
        }
        Ray => {
            p.dot(3.0, 13.0);
            p.l(3.0, 13.0, 14.0, 3.0);
            p.arrow(14.0, 3.0, 1.0, -0.9);
        }
        Donut => {
            p.circle(8.0, 8.0, 5.5);
            p.circle(8.0, 8.0, 2.5);
        }
        RevCloud => {
            p.arc(5.0, 8.0, 2.5, 90.0, 300.0);
            p.arc(9.0, 6.5, 2.5, 300.0, 140.0);
            p.arc(11.0, 10.0, 2.5, 200.0, 60.0);
        }
        Hatch => {
            p.rect(3.0, 4.0, 13.0, 12.0);
            p.l(3.5, 11.0, 11.0, 4.5);
            p.l(6.0, 12.0, 12.5, 6.5);
            p.l(3.0, 8.0, 7.0, 4.0);
        }
        Gradient => {
            p.rect(3.0, 4.0, 13.0, 12.0);
            for i in 0..5 {
                let u = 5.0 + f64::from(i) * 1.5;
                p.l(4.0, u, 12.0, u);
            }
        }
        Boundary => {
            p.poly(&[(3.0, 10.0), (3.0, 12.0), (5.0, 12.0)]);
            p.poly(&[(8.0, 12.0), (10.0, 12.0)]);
            p.poly(&[(11.0, 12.0), (13.0, 12.0), (13.0, 10.0)]);
            p.poly(&[(13.0, 8.0), (13.0, 5.0)]);
            p.poly(&[(13.0, 4.0), (11.0, 4.0)]);
            p.poly(&[(10.0, 4.0), (6.0, 4.0)]);
            p.poly(&[(5.0, 4.0), (3.0, 4.0), (3.0, 6.0)]);
            p.poly(&[(3.0, 8.0), (3.0, 9.0)]);
        }
        Region => {
            p.rect(3.0, 4.0, 13.0, 12.0);
            p.ra(5.5, 6.5, 10.5, 9.5);
        }
        Wipeout => {
            p.rect(2.5, 4.5, 13.5, 11.5);
            p.l(2.5, 11.5, 13.5, 4.5);
        }
        Table => {
            p.rect(2.5, 3.5, 13.5, 12.5);
            p.l(2.5, 6.5, 13.5, 6.5);
            p.l(2.5, 9.5, 13.5, 9.5);
            p.l(7.5, 3.5, 7.5, 12.5);
        }

        // ---------- modify ----------
        Move => {
            p.rect(3.0, 6.0, 9.0, 13.0);
            p.arrow(13.0, 5.0, 3.0, -3.0);
        }
        Copy => {
            p.rect(2.0, 2.0, 9.0, 9.0);
            p.ra(6.0, 6.0, 13.0, 13.0);
        }
        Stretch => {
            p.rect(2.5, 6.0, 8.0, 12.0);
            p.la(9.0, 9.0, 13.5, 9.0);
            p.arrow(13.5, 9.0, 2.0, 0.0);
            p.arrow(9.0, 9.0, -1.0, 0.0);
        }
        Rotate => {
            p.circle(8.0, 8.0, 5.0);
            p.arrow(12.0, 4.5, 2.0, 0.5);
            p.dot(8.0, 8.0);
        }
        Mirror => {
            p.rect(1.5, 5.0, 6.0, 12.0);
            p.l(8.0, 2.0, 8.0, 14.0);
            p.rect(10.0, 5.0, 14.5, 12.0);
        }
        Scale => {
            p.rect(2.0, 8.0, 8.0, 14.0);
            p.ra(5.0, 4.0, 14.0, 13.0);
            p.l(2.0, 14.0, 14.0, 4.0);
        }
        Trim => {
            p.l(1.5, 12.0, 14.5, 12.0);
            p.l(9.0, 2.0, 9.0, 12.0);
            p.la(1.5, 8.0, 7.0, 8.0);
        }
        Extend => {
            p.l(1.5, 12.0, 14.5, 12.0);
            p.la(9.0, 8.0, 14.5, 8.0);
            p.dot(14.5, 8.0);
        }
        Fillet => {
            p.l(2.0, 12.0, 8.0, 12.0);
            p.arc(8.0, 8.5, 3.5, 90.0, 0.0);
            p.l(12.0, 8.0, 12.0, 3.0);
        }
        Chamfer => {
            p.poly(&[(2.0, 12.0), (8.0, 12.0), (12.0, 8.0), (12.0, 3.0)]);
        }
        Break => {
            p.l(2.0, 8.0, 6.5, 8.0);
            p.l(9.5, 8.0, 14.0, 8.0);
            p.la(6.5, 5.0, 6.5, 11.0);
            p.la(9.5, 5.0, 9.5, 11.0);
        }
        Join => {
            p.l(2.0, 11.0, 6.0, 11.0);
            p.l(10.0, 5.0, 14.0, 5.0);
            p.arc(8.0, 8.0, 2.5, 200.0, 340.0);
        }
        Lengthen => {
            p.l(2.0, 12.0, 9.0, 12.0);
            p.la(9.0, 12.0, 14.0, 12.0);
            p.arrow(14.0, 12.0, 1.0, 0.0);
        }
        ArrayRect => {
            for r in 0..3 {
                for c in 0..3 {
                    let (x, y) = (2.5 + f64::from(c) * 4.0, 3.0 + f64::from(r) * 4.0);
                    p.rect(x, y, x + 2.0, y + 2.0);
                }
            }
        }
        ArrayPolar => {
            p.circle(8.0, 8.0, 5.5);
            for i in 0..6 {
                let a = std::f64::consts::TAU * f64::from(i) / 6.0;
                p.dot(8.0 + 5.5 * a.cos(), 8.0 + 5.5 * a.sin());
            }
        }
        Erase => {
            p.la(3.0, 12.0, 13.0, 4.0);
            p.la(4.0, 4.0, 12.0, 12.0);
        }
        Explode => {
            p.rect(5.0, 5.0, 11.0, 11.0);
            for (dx, dy) in [(-1.0, -1.0), (0.0, -1.0), (1.0, -1.0), (-1.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (0.0, 1.0), (1.0, 1.0)] {
                p.l(8.0 + dx * 2.0, 8.0 + dy * 2.0, 8.0 + dx * 6.0, 8.0 + dy * 6.0);
            }
        }
        Offset => {
            p.rect(2.0, 2.0, 10.0, 10.0);
            p.ra(4.5, 4.5, 14.0, 14.0);
        }
        MatchProp => {
            p.la(3.0, 13.0, 11.0, 5.0);
            p.circle(11.0, 5.0, 2.0);
        }

        // ---------- annotation ----------
        Text | MText => {
            p.l(3.0, 4.0, 14.0, 4.0);
            p.l(8.5, 4.0, 8.5, 13.0);
        }
        Field => {
            p.rect(1.5, 4.0, 10.0, 10.0);
            p.l(4.0, 7.0, 10.0, 7.0);
            p.l(4.0, 9.0, 10.0, 9.0);
            p.la(11.0, 8.0, 15.0, 8.0);
        }
        DimLinear | DimAligned | DimBaseline | DimContinue | QDim => {
            p.l(2.0, 4.0, 2.0, 12.0);
            p.l(14.0, 4.0, 14.0, 12.0);
            p.la(2.0, 8.0, 14.0, 8.0);
            p.arrow(2.0, 8.0, -1.0, 0.0);
            p.arrow(14.0, 8.0, 1.0, 0.0);
        }
        DimRadius | DimDiameter => {
            p.circle(7.0, 9.0, 4.5);
            p.la(7.0, 9.0, 12.0, 4.0);
            p.arrow(12.0, 4.0, 1.0, -1.0);
        }
        DimAngular | DimArc => {
            p.l(2.0, 13.0, 13.0, 13.0);
            p.l(2.0, 13.0, 11.0, 3.0);
            p.arc(2.0, 13.0, 6.0, 0.0, 42.0);
        }
        DimOrdinate => {
            p.l(3.0, 3.0, 3.0, 13.0);
            p.l(3.0, 13.0, 13.0, 13.0);
            p.la(3.0, 8.0, 10.0, 8.0);
        }
        MLeader | AddLeader | RemoveLeader | AlignLeaders => {
            p.l(2.0, 12.0, 8.0, 6.0);
            p.l(8.0, 6.0, 14.0, 6.0);
            p.arrow(2.0, 12.0, -1.0, 1.0);
        }
        Viewport => {
            p.rect(2.5, 3.5, 13.5, 12.5);
            p.ra(4.5, 5.5, 8.5, 8.5);
            p.ra(9.0, 9.0, 12.0, 11.5);
        }
        NewLayout => {
            p.rect(2.5, 4.5, 11.0, 12.5);
            p.la(11.0, 10.0, 14.0, 7.0);
        }
        InsertView => {
            p.rect(2.5, 3.5, 13.5, 12.5);
            p.la(8.0, 6.0, 8.0, 11.0);
            p.la(5.5, 8.5, 10.5, 8.5);
        }

        // ---------- layers ----------
        Layers | LayerProps => {
            p.l(2.0, 4.0, 14.0, 4.0);
            p.l(2.0, 8.0, 14.0, 8.0);
            p.l(2.0, 12.0, 14.0, 12.0);
        }
        LayerOff | BulbOff => {
            p.circle(8.0, 8.0, 5.0);
            p.la(8.0, 3.0, 8.0, 13.0);
        }
        LayerIso => {
            p.rect(2.0, 3.0, 12.0, 13.0);
            p.ra(4.5, 5.5, 14.0, 11.0);
        }
        LayerFreeze | Snowflake => {
            p.circle(8.0, 8.0, 3.0);
            for a in 0..8 {
                let t = std::f64::consts::TAU * f64::from(a) / 8.0;
                p.l(8.0 + 4.5 * t.cos(), 8.0 + 4.5 * t.sin(), 8.0 + 6.5 * t.cos(), 8.0 + 6.5 * t.sin());
            }
        }
        LayerLock | Lock => {
            p.rect(4.0, 7.0, 12.0, 13.0);
            p.arc(8.0, 7.0, 3.0, 180.0, 360.0);
        }
        Unlock => {
            p.rect(4.0, 7.0, 12.0, 13.0);
            p.arc(8.0, 6.0, 3.0, 180.0, 330.0);
        }
        LayerPrev => {
            p.l(3.0, 8.0, 7.0, 8.0);
            p.arrow(3.0, 8.0, -1.0, 0.0);
            p.rect(8.0, 4.0, 14.0, 12.0);
        }
        MakeCurrent => {
            p.rect(3.0, 3.0, 10.0, 10.0);
            p.la(10.0, 10.0, 14.0, 14.0);
        }
        LayerMatch => {
            p.rect(2.0, 5.0, 7.0, 11.0);
            p.ra(9.0, 5.0, 14.0, 11.0);
            p.l(7.0, 8.0, 9.0, 8.0);
        }
        Bulb | Sun => {
            p.circle(8.0, 8.0, 3.0);
            for a in 0..8 {
                let t = std::f64::consts::TAU * f64::from(a) / 8.0;
                p.l(8.0 + 4.0 * t.cos(), 8.0 + 4.0 * t.sin(), 8.0 + 6.0 * t.cos(), 8.0 + 6.0 * t.sin());
            }
        }
        LayerWalk | LayerTranslate => {
            p.circle(8.0, 4.0, 2.0);
            p.circle(4.0, 12.0, 2.0);
            p.circle(12.0, 12.0, 2.0);
            p.l(8.0, 6.0, 4.0, 10.0);
            p.l(8.0, 6.0, 12.0, 10.0);
        }

        // ---------- blocks ----------
        Blocks => {
            p.rect(2.0, 3.0, 8.0, 9.0);
            p.rect(8.0, 7.0, 14.0, 13.0);
        }
        BlockCreate | Insert => {
            p.rect(3.0, 3.0, 13.0, 13.0);
            p.la(8.0, 6.0, 8.0, 11.0);
            p.la(6.0, 8.0, 11.0, 8.0);
        }
        BlockEdit => {
            p.rect(3.0, 3.0, 12.0, 12.0);
            p.la(9.0, 13.0, 14.0, 8.0);
            p.la(9.0, 13.0, 9.0, 10.0);
        }
        AttDef | AttOut | AttIn => {
            p.rect(2.5, 3.0, 13.0, 13.0);
            p.l(5.0, 6.5, 10.0, 6.5);
        }

        // ---------- files / view / app ----------
        New => {
            p.rect(3.0, 2.0, 11.0, 14.0);
            p.la(11.0, 2.0, 11.0, 5.0);
            p.la(8.0, 8.0, 8.0, 12.0);
        }
        Open => {
            p.l(2.0, 4.0, 6.0, 4.0);
            p.l(6.0, 4.0, 7.5, 6.0);
            p.l(2.0, 4.0, 2.0, 12.0);
            p.l(2.0, 12.0, 14.0, 12.0);
            p.l(14.0, 12.0, 14.0, 6.0);
            p.l(14.0, 6.0, 4.5, 6.0);
        }
        Save => {
            p.rect(2.5, 2.5, 13.5, 13.5);
            p.rect(5.0, 2.5, 11.0, 7.0);
            p.rect(4.5, 9.0, 11.5, 13.5);
        }
        SaveAs => {
            p.rect(2.5, 2.5, 10.5, 10.5);
            p.la(10.0, 13.0, 14.0, 9.0);
            p.la(10.0, 13.0, 10.0, 10.0);
        }
        Undo => {
            p.arc(9.0, 9.0, 5.0, 200.0, 20.0);
            p.arrow(4.0, 9.0, 0.0, -3.0);
        }
        Redo => {
            p.arc(7.0, 9.0, 5.0, 340.0, 160.0);
            p.arrow(12.0, 9.0, 0.0, -3.0);
        }
        Plot | Publish | Pdf | Transmit => {
            p.rect(2.5, 7.0, 13.5, 13.5);
            p.rect(5.0, 2.5, 11.0, 7.0);
        }
        PageSetup => {
            p.rect(3.0, 2.0, 13.0, 14.0);
            p.l(5.5, 5.0, 10.5, 5.0);
            p.l(5.5, 7.5, 10.5, 7.5);
        }
        Preview => {
            p.ellipse(8.0, 8.0, 6.0, 3.5);
            p.dot(8.0, 8.0);
        }
        Attach => {
            p.rect(3.0, 3.0, 13.0, 13.0);
            p.la(8.0, 3.0, 8.0, 10.0);
            p.arrow(8.0, 10.0, 0.0, 1.0);
        }
        Import => {
            p.rect(3.0, 3.0, 13.0, 13.0);
            p.la(8.0, 3.0, 8.0, 9.0);
            p.arrow(8.0, 9.0, 0.0, 1.0);
        }
        Export => {
            p.rect(3.0, 3.0, 13.0, 13.0);
            p.la(8.0, 9.0, 8.0, 3.0);
            p.arrow(8.0, 3.0, 0.0, -1.0);
        }
        Share => {
            p.dot(4.0, 9.0);
            p.dot(12.0, 3.5);
            p.dot(12.0, 13.0);
            p.l(4.0, 9.0, 12.0, 3.5);
            p.l(4.0, 9.0, 12.0, 13.0);
        }
        Close | CloseTab => {
            p.la(3.0, 3.0, 13.0, 13.0);
            p.la(13.0, 3.0, 3.0, 13.0);
        }
        Search | ZoomWindow | ZoomExtents | ZoomIn | ZoomOut | ZoomFit => {
            p.circle(7.0, 7.0, 4.5);
            p.l(10.5, 10.5, 14.0, 14.0);
        }
        Pan => {
            p.l(8.0, 2.0, 8.0, 14.0);
            p.l(2.0, 8.0, 14.0, 8.0);
            p.arrow(8.0, 2.0, 0.0, -1.0);
            p.arrow(8.0, 14.0, 0.0, 1.0);
            p.arrow(2.0, 8.0, -1.0, 0.0);
            p.arrow(14.0, 8.0, 1.0, 0.0);
        }
        Orbit => {
            p.circle(8.0, 8.0, 5.0);
            p.ellipse(8.0, 8.0, 5.5, 2.0);
        }
        Properties => {
            p.l(2.0, 4.0, 14.0, 4.0);
            p.l(2.0, 8.0, 8.0, 8.0);
            p.l(2.0, 12.0, 11.0, 12.0);
            p.dot(11.0, 8.0);
        }
        Help => {
            p.circle(8.0, 8.0, 5.5);
            p.arc(8.0, 6.0, 2.0, 180.0, 20.0);
            p.dot(8.0, 11.0);
        }
        Measure | Distance | Area | AreaTotal | List | Parameters => {
            p.l(2.0, 11.0, 14.0, 11.0);
            p.l(2.0, 8.0, 2.0, 13.0);
            p.l(14.0, 8.0, 14.0, 13.0);
        }
        SelectObjects | PickAdd | QuickSelect => {
            p.rect(2.5, 3.5, 13.5, 12.5);
            p.la(5.0, 8.0, 13.0, 8.0);
            p.dot(4.5, 6.0);
        }
        ChevronDown | Menu | Adjust => {
            p.l(4.0, 6.0, 8.0, 10.0);
            p.l(8.0, 10.0, 12.0, 6.0);
        }
        ChevronUp => {
            p.l(4.0, 10.0, 8.0, 6.0);
            p.l(8.0, 6.0, 12.0, 10.0);
        }
        ChevronLeft => {
            p.l(10.0, 4.0, 6.0, 8.0);
            p.l(6.0, 8.0, 10.0, 12.0);
        }
        ChevronRight => {
            p.l(6.0, 4.0, 10.0, 8.0);
            p.l(10.0, 8.0, 6.0, 12.0);
        }
        Plus => {
            p.l(8.0, 3.0, 8.0, 13.0);
            p.l(3.0, 8.0, 13.0, 8.0);
        }
        Snap | Ortho | Polar | Osnap | OTrack | Grid => {
            p.rect(2.5, 2.5, 13.5, 13.5);
            p.l(2.5, 8.0, 13.5, 8.0);
            p.l(8.0, 2.5, 8.0, 13.5);
        }
        Lineweight => {
            // three strokes, heavier each row
            p.l(2.0, 4.0, 14.0, 4.0);
            p.l(2.0, 7.0, 14.0, 7.0);
            p.l(2.0, 8.0, 14.0, 8.0);
            p.l(2.0, 11.0, 14.0, 11.0);
            p.l(2.0, 12.0, 14.0, 12.0);
            p.l(2.0, 13.0, 14.0, 13.0);
        }
        Transparency => {
            // a checkerboard: half the squares see through
            for (i, (x, y)) in [(2.0, 3.0), (6.5, 3.0), (11.0, 3.0), (2.0, 7.5), (6.5, 7.5), (11.0, 7.5), (2.0, 12.0), (6.5, 12.0), (11.0, 12.0)]
                .into_iter()
                .enumerate()
            {
                if i % 2 == 0 {
                    p.rect(x, y, x + 3.0, y + 3.0);
                } else {
                    p.ra(x, y, x + 3.0, y + 3.0);
                }
            }
        }
        Gear | SettingsImport | SettingsExport => {
            p.circle(8.0, 8.0, 4.0);
            p.circle(8.0, 8.0, 1.5);
            for a in 0..8 {
                let t = std::f64::consts::TAU * f64::from(a) / 8.0;
                p.l(8.0 + 4.0 * t.cos(), 8.0 + 4.0 * t.sin(), 8.0 + 6.0 * t.cos(), 8.0 + 6.0 * t.sin());
            }
            match icon {
                Icon::SettingsImport => {
                    p.la(1.5, 8.0, 5.5, 8.0);
                    p.arrow(5.5, 8.0, 1.0, 0.0);
                }
                Icon::SettingsExport => {
                    p.la(10.5, 8.0, 14.5, 8.0);
                    p.arrow(14.5, 8.0, 1.0, 0.0);
                }
                _ => {}
            }
        }
        // ---------- interface: toggles, workspaces, text and dimension styles ----------
        Isodraft => {
            // an isometric cube: the hexagon's outline and the three edges to its centre
            p.poly(&[(8.0, 2.5), (13.0, 5.0), (13.0, 11.0), (8.0, 13.5), (3.0, 11.0), (3.0, 5.0), (8.0, 2.5)]);
            p.l(8.0, 8.0, 13.0, 5.0);
            p.l(8.0, 8.0, 3.0, 5.0);
            p.l(8.0, 8.0, 8.0, 13.5);
        }
        DynInput => {
            // the dynamic input field with a caret
            p.rect(2.5, 5.0, 13.5, 9.0);
            p.la(4.5, 7.0, 8.5, 7.0);
            p.l(10.0, 6.5, 10.0, 8.5);
        }
        QuickProps => {
            // three sliders
            for (y, x) in [(4.0, 5.0), (8.0, 11.0), (12.0, 7.0)] {
                p.l(2.0, y, 14.0, y);
                p.dot(x, y);
            }
        }
        Annotation => {
            // an "A" over a dimension line
            p.poly(&[(4.5, 10.5), (8.0, 4.0), (11.5, 10.5)]);
            p.l(6.0, 8.0, 10.0, 8.0);
            p.la(2.0, 13.0, 14.0, 13.0);
        }
        Workspace => {
            // two overlapping frames
            p.rect(2.0, 2.5, 9.0, 8.0);
            p.ra(7.0, 7.5, 14.0, 13.5);
        }
        Switcher => {
            // two windows with a cycle arrow
            p.rect(2.0, 3.0, 8.0, 8.0);
            p.rect(8.0, 8.0, 14.0, 13.5);
            p.arc(11.0, 4.0, 2.5, 200.0, 20.0);
            p.arrow(13.2, 4.6, 1.0, 0.2);
        }

        // ---------- parametric constraints ----------
        Constraint => {
            // a chain link: two overlapping rings and the bar through them
            p.circle(6.0, 8.0, 2.5);
            p.circle(10.0, 8.0, 2.5);
            p.l(6.0, 8.0, 10.0, 8.0);
        }
        Coincident => {
            p.l(2.0, 12.0, 8.0, 8.0);
            p.l(8.0, 8.0, 14.0, 4.0);
            p.dot(8.0, 8.0);
        }
        Parallel => {
            p.l(3.0, 12.0, 9.0, 3.0);
            p.l(7.0, 13.0, 13.0, 4.0);
            p.la(4.0, 9.0, 6.0, 9.0);
        }
        Perpendicular => {
            p.l(3.0, 4.0, 3.0, 13.0);
            p.l(3.0, 13.0, 13.0, 13.0);
            p.rect(3.0, 10.5, 5.5, 13.0);
        }
        Horizontal => {
            p.l(2.0, 8.0, 14.0, 8.0);
            p.arrow(2.0, 8.0, -1.0, 0.0);
            p.arrow(14.0, 8.0, 1.0, 0.0);
        }
        Vertical => {
            p.l(8.0, 2.0, 8.0, 14.0);
            p.arrow(8.0, 2.0, 0.0, -1.0);
            p.arrow(8.0, 14.0, 0.0, 1.0);
        }
        Tangent => {
            p.circle(8.0, 9.5, 4.0);
            p.l(2.0, 4.0, 14.0, 4.0);
        }
        Concentric => {
            p.circle(8.0, 8.0, 5.5);
            p.circle(8.0, 8.0, 2.5);
            p.dot(8.0, 8.0);
        }
        Equal => {
            p.l(3.0, 5.5, 13.0, 5.5);
            p.l(3.0, 10.5, 13.0, 10.5);
            p.la(11.0, 7.0, 13.0, 7.0);
            p.la(11.0, 9.0, 13.0, 9.0);
        }
        Fix => {
            // a pin: the anchored point and its stake
            p.circle(8.0, 6.5, 2.0);
            p.l(8.0, 8.5, 8.0, 13.0);
            p.l(5.0, 13.0, 11.0, 13.0);
        }
        Collinear => {
            p.l(2.0, 8.0, 6.5, 8.0);
            p.l(9.5, 8.0, 14.0, 8.0);
            p.dot(2.0, 8.0);
            p.dot(14.0, 8.0);
        }
        Smooth => {
            p.poly(&[(2.0, 11.0), (5.0, 5.0), (8.0, 9.0), (11.0, 4.0), (14.0, 8.0)]);
            p.la(5.5, 7.5, 10.5, 6.0);
        }
        Symmetric => {
            p.poly(&[(2.0, 12.0), (6.0, 4.0), (6.0, 12.0), (2.0, 12.0)]);
            p.poly(&[(14.0, 12.0), (10.0, 4.0), (10.0, 12.0), (14.0, 12.0)]);
            p.l(8.0, 2.5, 8.0, 13.5);
        }
        DelConstraint => {
            p.circle(6.5, 8.0, 2.0);
            p.circle(10.0, 8.0, 2.0);
            p.la(11.5, 11.5, 14.5, 14.5);
            p.la(14.5, 11.5, 11.5, 14.5);
        }

        // ---------- display order ----------
        MoveTop => {
            p.rect(3.0, 3.0, 13.0, 5.0);
            p.l(3.0, 8.0, 13.0, 8.0);
            p.l(3.0, 11.5, 13.0, 11.5);
            p.la(8.0, 14.0, 8.0, 9.0);
            p.arrow(8.0, 9.0, 0.0, -1.0);
        }
        MoveUp => {
            p.l(3.0, 4.0, 13.0, 4.0);
            p.l(3.0, 8.0, 13.0, 8.0);
            p.l(3.0, 12.0, 13.0, 12.0);
            p.la(8.0, 13.5, 8.0, 9.0);
            p.arrow(8.0, 9.0, 0.0, -1.0);
        }
        MoveDown => {
            p.l(3.0, 4.0, 13.0, 4.0);
            p.l(3.0, 8.0, 13.0, 8.0);
            p.l(3.0, 12.0, 13.0, 12.0);
            p.la(8.0, 2.5, 8.0, 7.0);
            p.arrow(8.0, 7.0, 0.0, 1.0);
        }
        MoveBottom => {
            p.rect(3.0, 11.0, 13.0, 13.0);
            p.l(3.0, 8.0, 13.0, 8.0);
            p.l(3.0, 4.5, 13.0, 4.5);
            p.la(8.0, 2.0, 8.0, 7.0);
            p.arrow(8.0, 7.0, 0.0, 1.0);
        }

        // ---------- text styles ----------
        TextStyle => {
            p.l(3.0, 3.5, 13.0, 3.5);
            p.l(8.0, 3.5, 8.0, 11.0);
            p.la(5.0, 13.0, 11.0, 13.0);
        }
        Bold => {
            p.l(4.0, 3.0, 4.0, 13.0);
            p.l(4.0, 3.0, 9.0, 3.0);
            p.l(9.0, 3.0, 10.0, 4.0);
            p.l(10.0, 4.0, 10.0, 6.0);
            p.l(10.0, 6.0, 9.0, 7.0);
            p.l(9.0, 7.0, 4.0, 7.0);
            p.l(4.0, 7.0, 9.5, 7.0);
            p.l(9.5, 7.0, 11.0, 8.5);
            p.l(11.0, 8.5, 11.0, 11.0);
            p.l(11.0, 11.0, 9.5, 13.0);
            p.l(9.5, 13.0, 4.0, 13.0);
        }
        Italic => {
            p.l(6.0, 3.0, 12.0, 3.0);
            p.l(4.0, 13.0, 10.0, 13.0);
            p.la(9.5, 3.0, 6.5, 13.0);
        }
        Underline => {
            p.l(4.0, 3.0, 4.0, 9.0);
            p.arc(8.0, 9.0, 4.0, 180.0, 0.0);
            p.l(12.0, 3.0, 12.0, 9.0);
            p.la(2.0, 14.0, 14.0, 14.0);
        }
        Overline => {
            p.circle(8.0, 9.0, 4.0);
            p.la(2.0, 2.5, 14.0, 2.5);
        }
        AlignLeft => {
            p.l(2.0, 4.0, 10.0, 4.0);
            p.l(2.0, 7.0, 14.0, 7.0);
            p.l(2.0, 10.0, 8.0, 10.0);
            p.l(2.0, 13.0, 12.0, 13.0);
        }
        AlignCenter => {
            p.l(3.0, 4.0, 13.0, 4.0);
            p.l(2.0, 7.0, 14.0, 7.0);
            p.l(4.0, 10.0, 12.0, 10.0);
            p.l(3.0, 13.0, 13.0, 13.0);
        }
        AlignRight => {
            p.l(6.0, 4.0, 14.0, 4.0);
            p.l(2.0, 7.0, 14.0, 7.0);
            p.l(8.0, 10.0, 14.0, 10.0);
            p.l(4.0, 13.0, 14.0, 13.0);
        }
        AlignJustify => {
            for y in [4.0, 7.0, 10.0, 13.0] {
                p.l(2.0, y, 14.0, y);
            }
        }
        Bullets => {
            for y in [4.0, 8.0, 12.0] {
                p.dot(3.0, y);
                p.l(6.0, y, 14.0, y);
            }
        }
        Numbering => {
            // one small "1"-like mark per row: at 16 px a numbered list reads as a stem and a foot
            for y in [4.0, 8.0, 12.0] {
                p.l(2.5, y - 1.5, 3.5, y - 1.5);
                p.l(3.0, y - 1.5, 3.0, y);
                p.l(2.5, y, 3.5, y);
                p.l(5.0, y, 14.0, y);
            }
        }
        Symbol => {
            // the Greek capital omega: a bowl with two feet
            p.arc(8.0, 7.5, 4.0, 200.0, 340.0);
            p.l(4.6, 10.5, 4.6, 12.5);
            p.l(11.4, 10.5, 11.4, 12.5);
            p.l(3.5, 13.5, 12.5, 13.5);
        }

        // ---------- panels and palettes ----------
        ClipFrame => {
            p.rect(3.0, 3.0, 13.0, 13.0);
            p.la(1.0, 1.0, 4.0, 4.0);
            p.la(15.0, 1.0, 12.0, 4.0);
            p.la(1.0, 15.0, 4.0, 12.0);
            p.la(15.0, 15.0, 12.0, 12.0);
        }
        DesignCenter => {
            // a folder with a tree under it
            p.poly(&[(2.0, 4.0), (6.0, 4.0), (7.5, 6.0), (14.0, 6.0), (14.0, 12.0), (2.0, 12.0), (2.0, 4.0)]);
            p.l(4.0, 6.0, 4.0, 9.0);
            p.la(4.0, 9.0, 7.0, 9.0);
            p.la(4.0, 6.0, 7.0, 6.0);
        }
        ToolPalette => {
            p.rect(2.0, 3.0, 9.5, 13.0);
            p.l(4.0, 6.0, 7.5, 6.0);
            p.l(4.0, 8.5, 7.5, 8.5);
            p.la(10.5, 10.0, 14.0, 6.5);
        }
        SheetSet => {
            p.rect(2.0, 5.0, 10.0, 13.0);
            p.ra(4.5, 2.5, 14.0, 11.0);
        }
        GeoLocation => {
            // a globe with its pin
            p.circle(7.0, 7.0, 4.0);
            p.ellipse(7.0, 7.0, 4.0, 1.8);
            p.l(7.0, 3.0, 7.0, 11.0);
            p.dot(12.0, 11.5);
            p.l(12.0, 11.5, 12.0, 14.0);
        }
        PointCloud => {
            p.arc(5.0, 7.0, 2.5, 180.0, 20.0);
            p.arc(9.0, 7.0, 2.5, 160.0, 0.0);
            p.arc(7.0, 10.0, 2.5, 180.0, 0.0);
            p.dot(4.0, 12.0);
            p.dot(11.5, 11.5);
            p.dot(8.0, 13.5);
        }
        Customize => {
            // a spanner over the work it adjusts
            p.circle(5.0, 11.0, 2.5);
            p.l(6.5, 9.5, 13.0, 3.0);
            p.l(11.5, 3.0, 13.0, 3.0);
            p.l(13.0, 3.0, 13.0, 4.5);
        }

        DimStyle | DimUpdate => {
            // a dimension with its style applied again: the line, and the circular "update" arrow when the icon is
            // DimUpdate (they read the same at 16 px, and the Annotate tab has both)
            p.l(2.0, 4.0, 2.0, 9.0);
            p.l(14.0, 4.0, 14.0, 9.0);
            p.la(2.0, 6.5, 14.0, 6.5);
            p.arrow(2.0, 6.5, -1.0, 0.0);
            p.arrow(14.0, 6.5, 1.0, 0.0);
            if matches!(icon, Icon::DimUpdate) {
                p.arc(11.0, 12.0, 2.5, 30.0, 300.0);
                p.arrow(13.2, 12.8, 1.0, 0.3);
            } else {
                p.circle(8.0, 12.0, 2.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use draftcraft_ribbon::{APP_MENU, Col, QAT, TABS};

    /// Every icon the ribbon, the Quick Access Toolbar and the application menu can show.
    fn table_icons() -> Vec<Icon> {
        let mut v = Vec::new();
        for tab in TABS {
            for panel in tab.panels {
                for col in panel.cols {
                    match col {
                        Col::Large(b) => v.push(b.icon),
                        Col::Small(rows) | Col::Icons(rows) => v.extend(rows.iter().map(|b| b.icon)),
                        Col::Layers(rows, own) => {
                            v.extend(rows.iter().flat_map(|r| r.iter()).map(|b| b.icon));
                            v.extend(own.iter().map(|b| b.icon));
                        }
                        Col::Props => {}
                    }
                }
            }
        }
        v.extend(QAT.iter().map(|(icon, _, _)| *icon));
        v.extend(APP_MENU.iter().map(|(icon, _, _)| *icon));
        v
    }

    #[test]
    fn every_ribbon_icon_paints_something() {
        // The match in `draw` is exhaustive, so an icon without a drawing does not compile; this catches the other
        // mistake, an arm that draws outside the box or nothing at all.
        let mut pixels = vec![0u32; 16 * 16];
        let icons = table_icons();
        assert!(icons.len() > 100, "the tables name {} icons", icons.len());
        for icon in icons {
            let mut frame = Frame::new(&mut pixels, 16, 16);
            paint(&mut frame, 0.0, 0.0, 16.0, icon, 0xFFE8E8E8, 0xFF4EA1FF);
            assert!(pixels.iter().any(|p| *p != 0), "{icon:?} painted nothing");
            pixels.fill(0);
        }
    }
}
