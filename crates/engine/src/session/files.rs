use super::{DocState, Drawing, EngineError, Result, Session, Space, Value, Vec2, View, cmd};

impl Session {
    /// Append a new untitled drawing (`DrawingN`, metric or imperial default view), end a running command, make it active, bump the document epoch and return its index.
    pub fn new_drawing(&mut self, metric: bool) -> usize {
        self.new_drawing_in(if metric { 4 } else { 1 })
    }

    /// [`Session::new_drawing`] in the units of an INSUNITS code: 1 inches, 2 feet (for 1" = 20'),
    /// 5 centimetres, 6 metres (for 1:100), any other millimetres. A metric drawing opens on its
    /// A3 limits, an imperial one on its 12 x 9 inch sheet, as large as the drawing's sizes.
    pub fn new_drawing_in(&mut self, insunits: i64) -> usize {
        self.untitled_counter += 1;
        // The drawing, whether it is metric, and its sizes against the template's (millimetre or
        // inch), as its LIMMAX has them.
        let (d, metric, k) = match insunits {
            1 => (Drawing::new_imperial(), false, 1.0),
            2 => (Drawing::new_feet(), false, 20.0),
            5 => (Drawing::new_centimetres(), true, 0.1),
            6 => (Drawing::new_metres(), true, 0.1),
            _ => (Drawing::new_metric(), true, 1.0),
        };
        let view = if metric {
            View { center: Vec2::new(210.0 * k, 148.5 * k), height: 297.0 * k, twist: 0.0 }
        } else {
            let v = View::default();
            View { center: v.center * k, height: v.height * k, ..v }
        };
        let mut st = DocState::new(d, &format!("Drawing{}", self.untitled_counter), None);
        st.set_view_quiet(view);
        self.end_running();
        self.docs.push(st);
        self.active = self.docs.len() - 1;
        self.bump_doc_epoch();
        self.active
    }

    /// Append a loaded drawing, fit the view to its model extents (aspect-corrected, minimum height 1e-6) when non-empty, end a running command, make it active, bump the epoch and return its index.
    pub fn open_drawing(&mut self, d: Drawing, title: &str, path: Option<String>) -> usize {
        let mut st = DocState::new(d, title, path);
        #[cfg(feature = "solids")]
        cmd::restore_views(&mut st);
        let ext = st.doc.extents(&Space::Model);
        // The current tile (the first), or the lone untiled view, keeps its saved twist.
        let twist = draftcraft_geom::norm_angle(st.doc.vports.iter().find(|c| c.is_active()).and_then(|c| c.tiles.first()).map_or(0.0, |t| t.twist));
        if ext.is_empty() {
            st.set_view_quiet(View { twist, ..st.view() });
        } else {
            let (center, w, h) = View::twisted_box(ext, twist);
            st.set_view_quiet(View { center, height: (h.max(w * self.viewport_px.1 / self.viewport_px.0.max(1.0)) * 1.1).max(1e-6), twist });
        }
        self.end_running();
        self.docs.push(st);
        self.active = self.docs.len() - 1;
        self.bump_doc_epoch();
        self.active
    }

    /// Record that which drawing is open or active changed (screenshot binding).
    pub fn bump_doc_epoch(&mut self) {
        self.doc_epoch = self.doc_epoch.wrapping_add(1);
    }

    /// A command still waiting for input belongs to the drawing it started in: end it there
    /// before another drawing becomes current, so its undo step lands in that drawing.
    fn end_running(&mut self) {
        if self.running.is_some() {
            self.cancel();
        }
    }

    /// Add a file read off-thread with [`cmd::file::read_file`] as the active drawing (OPEN's fast
    /// half). A panic while adding it is reported as an error, never propagated.
    pub fn finish_open(&mut self, f: cmd::file::ReadFile) -> Result<Value> {
        let n = self.docs.len();
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cmd::file::finish_open(self, f))) {
            Ok(r) => r,
            Err(_) => {
                self.docs.truncate(n);
                self.active = self.active.min(self.docs.len().saturating_sub(1));
                self.bump_doc_epoch();
                Err(EngineError::Internal("open".into(), "panic".into()))
            }
        }
    }
}
