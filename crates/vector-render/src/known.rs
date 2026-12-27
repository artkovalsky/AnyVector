//! What the renderer found out about the objects of a document, kept while the document stays as it
//! is and only the view changes.
//!
//! The objects outside the window are left out of its picture. That takes the bounds of every object
//! of the page, and those take its path or its text layout: for a large drawing, and once more for
//! each group an object is in, that was much of the time a picture took, also when almost nothing
//! of the drawing was in sight (#174).

use kurbo::Rect;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use vector_core::document::Document;
use vector_core::object::{blend_steps, BlendObj, Object};
use vector_core::ObjId;

/// See the module. Made for one document in memory (not for a copy of it), it is void as soon as
/// anything in that document changes.
#[derive(Debug)]
pub struct Known {
    /// The objects of the pages drawn by their addresses: what the renderer makes for itself (a step
    /// of a blend, an object of a symbol in its place) isn't found here.
    objects: HashMap<usize, Facts>,
}

/// Filled in when first needed.
#[derive(Clone, Debug)]
struct Facts {
    id: ObjId,
    visual: OnceLock<Rect>,
    /// An instance of a symbol: the bounds of each object of the symbol where the instance has it.
    placed: OnceLock<Vec<Rect>>,
    /// A blend: its steps.
    steps: OnceLock<Vec<Object>>,
}

impl Known {
    /// For drawing the pages `pages` of `doc` again and again.
    pub fn new(doc: &Document, pages: impl IntoIterator<Item = usize>) -> Known {
        let mut objects = HashMap::new();
        for page in pages {
            for (_, _, l) in doc.layers_on_page(page) {
                for o in &l.objects {
                    o.walk(&mut |x| {
                        objects.insert(address(x), Facts { id: x.id, visual: OnceLock::new(), placed: OnceLock::new(), steps: OnceLock::new() });
                    });
                }
            }
        }
        Known { objects }
    }

    /// The same for `doc` after an edit that left the objects of its layers as they were, except
    /// `changed`: what is known of the others stays true. (Before, each edit found out everything
    /// again: with thousands of objects that was much of its time, #200.)
    pub fn after(&self, doc: &Document, pages: impl IntoIterator<Item = usize>, changed: &HashSet<ObjId>) -> Known {
        // an id that several objects have tells nothing
        let mut by_id: HashMap<ObjId, Option<&Facts>> = HashMap::with_capacity(self.objects.len());
        for f in self.objects.values() {
            by_id.entry(f.id).and_modify(|x| *x = None).or_insert(Some(f));
        }
        let mut objects = HashMap::with_capacity(self.objects.len());
        for page in pages {
            for (_, _, l) in doc.layers_on_page(page) {
                for o in &l.objects {
                    let keep = !changed.contains(&o.id);
                    o.walk(&mut |x| {
                        let facts = if keep { by_id.get(&x.id).and_then(|f| *f).cloned() } else { None };
                        objects.insert(address(x), facts.unwrap_or_else(|| Facts { id: x.id, visual: OnceLock::new(), placed: OnceLock::new(), steps: OnceLock::new() }));
                    });
                }
            }
        }
        Known { objects }
    }

    fn facts(&self, o: &Object) -> Option<&Facts> {
        self.objects.get(&address(o)).filter(|f| f.id == o.id)
    }

    /// The bounds of the objects of the symbol of which `o` is an instance, which `find` finds.
    /// `None` for an object that isn't known.
    pub(crate) fn placed(&self, o: &Object, find: impl FnOnce() -> Vec<Rect>) -> Option<&[Rect]> {
        Some(self.facts(o)?.placed.get_or_init(find))
    }
}

fn address(o: &Object) -> usize {
    o as *const Object as usize
}

/// `o.visual_bounds()`, at once when `known` has it.
pub(crate) fn visual_bounds(known: Option<&Known>, o: &Object) -> Rect {
    match known.and_then(|k| k.facts(o)) {
        Some(f) => *f.visual.get_or_init(|| o.visual_bounds()),
        None => o.visual_bounds(),
    }
}

/// The steps of the blend `b`, the object `o`.
pub(crate) fn steps<'a>(known: Option<&'a Known>, o: &Object, b: &BlendObj) -> Cow<'a, [Object]> {
    match known.and_then(|k| k.facts(o)) {
        Some(f) => Cow::Borrowed(f.steps.get_or_init(|| blend_steps(b, || 0)).as_slice()),
        None => Cow::Owned(blend_steps(b, || 0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::{Affine, Vec2};
    use vector_core::object::{CornerType, ObjKind, RectShape};
    use vector_core::style::Style;

    fn rect_obj(id: ObjId, x: f64, y: f64) -> Object {
        Object::new(id, ObjKind::Rect(RectShape { w: 20.0, h: 15.0, radii: [0.0; 4], corner: CornerType::Round }), Affine::translate((x, y)), Style::default())
    }

    #[test]
    fn after_preserves_current_page_and_master_layers_in_multipage_doc() {
        let mut doc = Document::new(300.0, 200.0);
        for _ in 0..4 {
            let at = doc.pages.len();
            doc.add_page(at, 300.0, 200.0);
        }
        doc.reserve_ids_below(100);

        // Master layers: all pages (1), odd 1-based / even 0-based (2), even 1-based / odd 0-based (3).
        let m_all = doc.new_master_layer(1);
        let m_odd = doc.new_master_layer(2);
        let m_even = doc.new_master_layer(3);
        doc.pages[0].layers[m_all].objects.push(rect_obj(100, 10.0, 10.0));
        doc.pages[0].layers[m_all].objects.push(rect_obj(101, 40.0, 10.0));
        doc.pages[0].layers[m_odd].objects.push(rect_obj(102, 70.0, 10.0));
        doc.pages[0].layers[m_even].objects.push(rect_obj(103, 100.0, 10.0));

        // Local objects on pages 0..5.
        for p in 0..5 {
            doc.pages[p].layers[0].objects.push(rect_obj(200 + p as u64 * 10, 20.0, 30.0));
            doc.pages[p].layers[0].objects.push(rect_obj(201 + p as u64 * 10, 80.0, 30.0));
        }

        // View page 2 (0-based, so master 1 and master 2 show; master 3 does not).
        let k0 = Known::new(&doc, 2..3);
        for (_, _, l) in doc.layers_on_page(2) {
            for o in &l.objects {
                let _ = visual_bounds(Some(&k0), o);
            }
        }
        assert!(k0.facts(&doc.pages[0].layers[m_all].objects[0]).unwrap().visual.get().is_some());
        assert!(k0.facts(&doc.pages[2].layers[0].objects[0]).unwrap().visual.get().is_some());
        assert!(k0.facts(&doc.pages[0].layers[0].objects[0]).is_none());
        assert!(k0.facts(&doc.pages[4].layers[0].objects[0]).is_none());

        // Edit one local object on page 2 (id 221) and one master-all object (id 101).
        let mut doc2 = doc.clone();
        doc2.pages[2].layers[0].objects[1].apply_transform(Affine::translate(Vec2::new(50.0, 25.0)));
        doc2.pages[0].layers[m_all].objects[1].apply_transform(Affine::translate(Vec2::new(15.0, 0.0)));
        let changed: HashSet<ObjId> = [221, 101].into_iter().collect();

        let k1 = k0.after(&doc2, 2..3, &changed);

        // Unchanged local object on page 2 and unchanged master objects keep cached bounds.
        assert!(k1.facts(&doc2.pages[2].layers[0].objects[0]).unwrap().visual.get().is_some());
        assert!(k1.facts(&doc2.pages[0].layers[m_all].objects[0]).unwrap().visual.get().is_some());
        assert!(k1.facts(&doc2.pages[0].layers[m_odd].objects[0]).unwrap().visual.get().is_some());

        // Changed objects are present in k1, with their stale cached bounds cleared.
        assert!(k1.facts(&doc2.pages[2].layers[0].objects[1]).unwrap().visual.get().is_none());
        assert!(k1.facts(&doc2.pages[0].layers[m_all].objects[1]).unwrap().visual.get().is_none());

        // Unrelated pages and non-matching master layers are absent.
        assert!(k1.facts(&doc2.pages[0].layers[0].objects[0]).is_none());
        assert!(k1.facts(&doc2.pages[1].layers[0].objects[0]).is_none());
        assert!(k1.facts(&doc2.pages[4].layers[0].objects[0]).is_none());
        assert!(k1.facts(&doc2.pages[0].layers[m_even].objects[0]).is_none());

        // Recomputing bounds for a changed object yields its new bounds and caches them.
        let moved = &doc2.pages[2].layers[0].objects[1];
        assert_eq!(visual_bounds(Some(&k1), moved), moved.visual_bounds());
        assert!(k1.facts(moved).unwrap().visual.get().is_some());
    }
}
