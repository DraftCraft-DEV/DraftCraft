//! Lasso selection (PICKAUTO bit 4): pressing on the drawing and dragging draws a freehand shape
//! that selects like a window when dragged rightwards (what is entirely inside) and like a
//! crossing window when dragged leftwards (what it touches). Space while dragging steps through
//! Window, Crossing and Fence. A click-click window is unchanged.

use serde::Serialize;

use super::{Input, Result, Session, Vec2, cmd, select};

/// Most points one lasso keeps (a long drag is thinned past it).
const MAX_POINTS: usize = 10_000;

/// How a lasso selects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum LassoMode {
    /// By the direction of the drag: rightwards a window, leftwards a crossing.
    #[default]
    Auto,
    Window,
    Crossing,
    /// What the drawn line crosses.
    Fence,
}

/// A lasso being dragged.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct PendingLasso {
    pub pts: Vec<Vec2>,
    pub during_command: bool,
    pub mode: LassoMode,
}

impl Session {
    /// Whether a press-and-drag draws a lasso (PICKAUTO bit 4). Selecting with two clicks only
    /// (PICKDRAG 0) turns press-and-drag selection off, the lasso included.
    pub fn lasso_on(&self) -> bool {
        self.settings.pickauto & 4 != 0 && self.settings.pickdrag
    }

    /// Start a lasso at `at` (where the button went down), only while objects are being selected:
    /// no command running, or a command asking for objects. Returns whether one was started.
    pub fn begin_lasso(&mut self, at: Vec2) -> bool {
        let during_command = self.running.is_some();
        if !self.lasso_on()
            || !at.is_finite()
            || self.select_mode.is_some()
            || (during_command && !self.current_prompt().is_some_and(|p| p.accept.select))
        {
            return false;
        }
        self.pending_window = None;
        self.pending_lasso = Some(PendingLasso { pts: vec![at], during_command, mode: LassoMode::Auto });
        true
    }

    /// The pointer moved to `p` while the lasso is dragged.
    pub fn lasso_to(&mut self, p: Vec2) {
        let step = self.pixel_size() * 2.0;
        let Some(l) = self.pending_lasso.as_mut() else { return };
        if !p.is_finite() || l.pts.last().is_some_and(|q| q.dist(p) < step) {
            return;
        }
        if l.pts.len() >= MAX_POINTS {
            // Keep every other point: the shape stays, the count halves.
            let first = l.pts.first().copied();
            l.pts = l.pts.iter().copied().step_by(2).collect();
            if l.pts.first().copied() != first
                && let Some(f) = first
            {
                l.pts.insert(0, f);
            }
        }
        l.pts.push(p);
    }

    /// Space while dragging: Window, Crossing, Fence, then Window again.
    pub fn cycle_lasso_mode(&mut self) {
        let crossing = self.lasso_crossing();
        let Some(l) = self.pending_lasso.as_mut() else { return };
        l.mode = match l.mode {
            LassoMode::Auto if crossing => LassoMode::Fence,
            LassoMode::Auto => LassoMode::Crossing,
            LassoMode::Window => LassoMode::Crossing,
            LassoMode::Crossing => LassoMode::Fence,
            LassoMode::Fence => LassoMode::Window,
        };
    }

    /// How the open lasso selects now: (crossing, fence).
    pub fn lasso_kind(&self) -> (bool, bool) {
        match self.pending_lasso.as_ref().map(|l| l.mode) {
            Some(LassoMode::Window) | None => (false, false),
            Some(LassoMode::Crossing) => (true, false),
            Some(LassoMode::Fence) => (true, true),
            Some(LassoMode::Auto) => (self.lasso_crossing(), false),
        }
    }

    /// Auto mode: whether the drag went leftwards (on screen) first, past a few pixels.
    fn lasso_crossing(&self) -> bool {
        let Some(l) = self.pending_lasso.as_ref() else { return false };
        let Some(&start) = l.pts.first() else { return false };
        let far = self.pixel_size() * 4.0;
        l.pts.iter().find(|q| q.dist(start) > far).is_some_and(|q| self.window_is_crossing(start, *q))
    }

    /// The objects the lasso would select if let go now (for the highlight while dragging).
    pub fn lasso_selection(&self) -> Vec<super::Handle> {
        let Some(l) = self.pending_lasso.as_ref() else { return Vec::new() };
        let Ok(d) = self.doc() else { return Vec::new() };
        if l.pts.len() < 3 {
            return Vec::new();
        }
        let space = self.space();
        match self.lasso_kind() {
            (_, true) => select::select_fence(d, &space, &l.pts),
            (crossing, false) => match thin_drag(&l.pts) {
                // A drag that encloses next to nothing was meant as a window, corner to corner.
                Some(corners) => select::select_polygon(d, &space, &corners, crossing),
                None => select::select_polygon(d, &space, &l.pts, crossing),
            },
        }
    }

    /// Let go: select what the lasso holds. While a command asks for objects they go to it;
    /// otherwise they join the selection by PICKADD and Shift as a window would (Shift with
    /// PICKADD takes them out). A lasso too small to be a shape is a click where it started.
    pub fn finish_lasso(&mut self, shift: bool) -> Result<()> {
        let Some(l) = self.pending_lasso.clone() else { return Ok(()) };
        let tiny = self.pixel_size() * 4.0;
        let start = l.pts.first().copied();
        let spread = start.map_or(0.0, |s| l.pts.iter().map(|q| q.dist(s)).fold(0.0, f64::max));
        if l.pts.len() < 3 || spread < tiny {
            self.pending_lasso = None;
            let Some(s) = start else { return Ok(()) };
            return if l.during_command { self.input(Input::Point(s)) } else { self.idle_click(s, shift) };
        }
        let hs = self.lasso_selection();
        self.pending_lasso = None;
        let hs = cmd::groups::expand(self, hs);
        if l.during_command {
            if self.running.is_some() {
                return self.input(Input::Pick(hs));
            }
            return Ok(());
        }
        let pickadd = self.settings.pickadd;
        let mut sel = if pickadd || shift { self.selection() } else { Vec::new() };
        if shift && pickadd {
            sel.retain(|h| !hs.contains(h));
        } else {
            for h in hs {
                if !sel.contains(&h) {
                    sel.push(h);
                }
            }
        }
        self.set_selection(sel);
        Ok(())
    }

    /// Drop the lasso without selecting (Esc).
    pub fn cancel_lasso(&mut self) {
        self.pending_lasso = None;
    }
}

/// A lasso that encloses less than a tenth of the box round it and ends well away from where it
/// began (a drag along a line): the rectangle from its first point to its last, so it selects as
/// the window it was meant to be. A loop that comes back to its start stays a lasso even when its
/// signed area is small: a figure-eight's two lobes cancel, and a thin L-shaped loop encloses
/// little of its box, yet both surround what they were drawn round.
fn thin_drag(pts: &[Vec2]) -> Option<Vec<Vec2>> {
    let (&a, &b) = (pts.first()?, pts.last()?);
    let (mut lo, mut hi) = (a, a);
    for q in pts {
        lo = Vec2::new(lo.x.min(q.x), lo.y.min(q.y));
        hi = Vec2::new(hi.x.max(q.x), hi.y.max(q.y));
    }
    let boxed = (hi.x - lo.x) * (hi.y - lo.y);
    let twice: f64 = pts.iter().zip(pts.iter().cycle().skip(1)).map(|(p, q)| p.x * q.y - q.x * p.y).sum();
    let enclosed = (twice / 2.0).abs();
    let thin = !boxed.is_finite() || boxed <= 0.0 || enclosed < boxed * 0.1;
    let diagonal = lo.dist(hi);
    let open = a.dist(b) > 0.0 && (!diagonal.is_finite() || a.dist(b) >= diagonal * 0.5);
    (thin && open).then(|| vec![a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y)])
}
