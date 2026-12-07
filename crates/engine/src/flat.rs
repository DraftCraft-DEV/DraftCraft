//! Modify commands that work on objects in the plane (OFFSET, TRIM, EXTEND, FILLET, CHAMFER,
//! STRETCH, BREAK, LENGTHEN, JOIN) on a tilted UCS: for each step of the command, the objects
//! of model space that lie parallel to the UCS are taken into the UCS's own coordinates, so the
//! plan geometry works on them as on plan objects, and put back afterwards (with what the step
//! made of them). Objects at other heights are seen projected onto the UCS plane, as AutoCAD's
//! TRIM and EXTEND see edges (PROJMODE 1); objects across the plane (a circle or text standing
//! across it) take no part. Lines and points always take part, seen projected onto the plane.
//! Between steps these commands show no preview, which would be worked out in the world.

use std::collections::HashMap;
use std::sync::Arc;

use draftcraft_doc::{Entity, EntityStore, Handle};

use crate::ucs::UcsFrame;
use crate::{EngineError, Result, Session};

/// Model space as a step of a modify command found it, while the step works in the UCS's own
/// coordinates.
pub(crate) struct Flat {
    frame: UcsFrame,
    /// The objects taken into the UCS: as they were, and as the step was given them.
    moved: HashMap<Handle, (Arc<Entity>, Arc<Entity>)>,
    /// The objects set aside (across the UCS plane), each after the object it followed in the
    /// draw order (`None`: first).
    aside: Vec<(Option<Handle>, Arc<Entity>)>,
    /// Model space as it was.
    store: EntityStore,
}

/// The most objects a step takes into the UCS: beyond it the command works in plan, as before.
const MAX_FLAT: usize = 1_000_000;

/// An object in the UCS's own coordinates: `None` when it can't go there or lies across the
/// plane (its own plane not parallel to the UCS's).
fn into_ucs(e: &Entity, f: &UcsFrame) -> Option<Entity> {
    let mut e = e.clone();
    e.kind.transform3(&mut e.common, &f.to_ucs_matrix()).ok()?;
    let n = e.common.extrusion;
    let level = n.x.abs() < 1e-9 && n.y.abs() < 1e-9 && n.z != 0.0;
    level.then_some(e)
}

impl Session {
    /// A command that works in the plane runs in a tilted UCS: its previews, worked out on the
    /// objects as they are in the world, would be wrong in the UCS, so it shows none.
    pub(crate) fn flat_run(&self) -> bool {
        self.ucs_run_frame().is_some() && self.running.as_ref().is_some_and(|r| crate::cmd::FLAT_IN_UCS.contains(&r.id.as_str()))
    }

    /// Take model space into the UCS of the running command for one step, when it is a command
    /// that works on objects in the plane and runs in a tilted UCS. `None`: nothing to do.
    pub(crate) fn flatten_for_step(&mut self, id: &str) -> Option<Flat> {
        if !crate::cmd::FLAT_IN_UCS.contains(&id) {
            return None;
        }
        let frame = self.ucs_run_frame()?;
        let st = self.state_mut().ok()?;
        if st.space != draftcraft_doc::Space::Model || st.doc.model.len() > MAX_FLAT {
            return None;
        }
        let store = st.doc.model.clone();
        let mut flat = EntityStore::new();
        let (mut moved, mut aside) = (HashMap::new(), Vec::new());
        let mut prev = None;
        for e in store.iter() {
            match into_ucs(e, &frame) {
                Some(u) => {
                    let u = Arc::new(u);
                    flat.push_arc(u.clone());
                    moved.insert(e.handle, (e.clone(), u));
                    prev = Some(e.handle);
                }
                None => aside.push((prev, e.clone())),
            }
        }
        Arc::make_mut(&mut st.doc).model = flat;
        Some(Flat { frame, moved, aside, store })
    }

    /// Put model space back in the world after a step ([`Session::flatten_for_step`]): objects
    /// the step left alone as they were, the ones it changed or made out of the UCS, the ones set
    /// aside where they were in the draw order. An object the world can't take back from the
    /// UCS undoes the step and ends the command.
    pub(crate) fn unflatten_after_step(&mut self, flat: Flat, id: &str) -> Result<()> {
        let st = self.state_mut()?;
        let doc = Arc::make_mut(&mut st.doc);
        let stepped = std::mem::take(&mut doc.model);
        let mut aside: HashMap<Option<Handle>, Vec<Arc<Entity>>> = HashMap::new();
        for (after, e) in flat.aside {
            aside.entry(after).or_default().push(e);
        }
        let back = flat.frame.to_wcs_matrix();
        let mut out = EntityStore::new();
        let mut failed = None;
        for e in aside.remove(&None).unwrap_or_default() {
            out.push_arc(e);
        }
        for e in stepped.iter() {
            let h = e.handle;
            match flat.moved.get(&h) {
                Some((was, given)) if Arc::ptr_eq(e, given) => out.push_arc(was.clone()),
                Some(_) | None => {
                    let mut w = (**e).clone();
                    if let Err(err) = w.kind.transform3(&mut w.common, &back) {
                        failed.get_or_insert_with(|| format!("{} can't be put back on a tilted UCS: {}", w.kind.type_name(), err.0));
                    }
                    out.push(w);
                }
            }
            for e in aside.remove(&Some(h)).unwrap_or_default() {
                out.push_arc(e);
            }
        }
        // What followed objects the step removed.
        let mut rest: Vec<Arc<Entity>> = aside.into_values().flatten().collect();
        if !rest.is_empty() {
            let order: HashMap<Handle, usize> = flat.store.iter().enumerate().map(|(i, e)| (e.handle, i)).collect();
            rest.sort_by_key(|e| order.get(&e.handle).copied());
        }
        for e in rest {
            out.push_arc(e);
        }
        match failed {
            None => {
                doc.model = out;
                Ok(())
            }
            Some(m) => {
                doc.model = flat.store;
                Err(EngineError::Internal(id.to_string(), m))
            }
        }
    }
}
