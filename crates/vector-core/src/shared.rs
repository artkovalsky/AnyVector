//! A state of a document that shares the objects it has in common with other states of it.
//!
//! Undo keeps many states of a drawing, and one step changes a few of its objects. A copy of the
//! whole document for each step took hundreds of megabytes with a large drawing and the time to copy
//! it with every edit (#168, #200). A shared state holds each object once for all the states that
//! have it as it is.

use crate::dimensions::Trail;
use crate::document::{Document, PatternTile, SymbolDef};
use crate::object::{ObjId, Object};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

#[derive(Clone)]
pub struct SharedDoc {
    /// The document without its objects, symbols and pattern tiles.
    rest: Arc<Document>,
    /// (not in `rest`: documents that differ only here are equal)
    trail: Trail,
    /// The objects of each layer, page by page.
    layers: Vec<Arc<Vec<Arc<Object>>>>,
    symbols: Arc<Vec<SymbolDef>>,
    tiles: Arc<BTreeMap<u64, PatternTile>>,
}

/// `new`, or `old` when it is the same.
fn shared<T: PartialEq + Clone>(new: &T, old: Option<&Arc<T>>) -> Arc<T> {
    old.filter(|o| ***o == *new).cloned().unwrap_or_else(|| Arc::new(new.clone()))
}

impl SharedDoc {
    /// The state `doc` is in. What it has in common with `before`, an earlier or later state of the
    /// same document, is shared with it.
    pub fn new(doc: &Document, before: Option<&SharedDoc>) -> SharedDoc {
        // objects that aren't where they were: made when the first one is met
        let mut moved: Option<HashMap<ObjId, &Arc<Object>>> = None;
        let mut layers = vec![];
        for (at, l) in doc.pages.iter().flat_map(|p| &p.layers).enumerate() {
            let old = before.and_then(|b| b.layers.get(at));
            let mut same = old.is_some_and(|v| v.len() == l.objects.len());
            // an object put in or taken out moves the ones after it
            let mut shift = 0isize;
            let mut list = Vec::with_capacity(l.objects.len());
            for (i, o) in l.objects.iter().enumerate() {
                let near = |by: isize| old.and_then(|v| v.get(i.checked_add_signed(by)?)).filter(|x| x.id == o.id);
                let was = near(shift).or_else(|| {
                    let by = [shift + 1, shift - 1].into_iter().find(|by| near(*by).is_some());
                    if let Some(by) = by {
                        shift = by;
                        return near(by);
                    }
                    let b = before?;
                    moved.get_or_insert_with(|| b.layers.iter().flat_map(|v| v.iter()).map(|x| (x.id, x)).collect()).get(&o.id).copied()
                });
                let x = shared(o, was);
                same = same && old.is_some_and(|v| Arc::ptr_eq(&v[i], &x));
                list.push(x);
            }
            layers.push(match old {
                Some(v) if same => v.clone(),
                _ => Arc::new(list),
            });
        }
        SharedDoc {
            rest: shared(&doc.without_objects(), before.map(|b| &b.rest)),
            trail: doc.trail.clone(),
            layers,
            symbols: shared(&doc.symbols, before.map(|b| &b.symbols)),
            tiles: shared(&doc.pattern_tiles, before.map(|b| &b.tiles)),
        }
    }

    /// The document in this state.
    pub fn document(&self) -> Document {
        let mut doc = (*self.rest).clone();
        doc.trail = self.trail.clone();
        doc.symbols = (*self.symbols).clone();
        doc.pattern_tiles = (*self.tiles).clone();
        for (l, objects) in doc.pages.iter_mut().flat_map(|p| p.layers.iter_mut()).zip(&self.layers) {
            l.objects = objects.iter().map(|o| (**o).clone()).collect();
        }
        doc
    }

    /// The objects of the layers, in the order the document has them.
    pub fn objects(&self) -> impl Iterator<Item = &Arc<Object>> {
        self.layers.iter().flat_map(|v| v.iter())
    }

    pub fn find(&self, id: ObjId) -> Option<&Object> {
        self.objects().find_map(|o| o.find(id))
    }

    /// The objects that `self` and `other` don't have in common, as each has them; those that lie in
    /// another order count too. `None` when the documents differ in more than their objects, or
    /// when there are more than `most` of them.
    pub fn changes<'a>(&'a self, other: &'a SharedDoc, most: usize) -> Option<Vec<&'a Object>> {
        let same_rest = Arc::ptr_eq(&self.rest, &other.rest) || self.rest.same_but_ids(&other.rest);
        let same_stores = Arc::ptr_eq(&self.symbols, &other.symbols) && Arc::ptr_eq(&self.tiles, &other.tiles);
        if !same_rest || !same_stores || self.layers.len() != other.layers.len() {
            return None;
        }
        let mut out: Vec<&Object> = vec![];
        for (a, b) in self.layers.iter().zip(&other.layers) {
            if Arc::ptr_eq(a, b) {
                continue;
            }
            let (mut a, mut b) = (&a[..], &b[..]);
            while let (Some((x, ra)), Some((y, rb))) = (a.split_first(), b.split_first()) {
                if !Arc::ptr_eq(x, y) {
                    break;
                }
                (a, b) = (ra, rb);
            }
            while let (Some((x, ra)), Some((y, rb))) = (a.split_last(), b.split_last()) {
                if !Arc::ptr_eq(x, y) {
                    break;
                }
                (a, b) = (ra, rb);
            }
            // the same objects in the same order: those that are different; else all in between
            let in_place = a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.id == y.id);
            if in_place {
                out.extend(a.iter().zip(b).filter(|(x, y)| !Arc::ptr_eq(x, y)).flat_map(|(x, y)| [&**x, &**y]));
            } else {
                out.extend(a.iter().chain(b).map(|x| &**x));
            }
            if out.len() > most {
                return None;
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::object::{ObjKind, RectShape};
    use kurbo::Affine;

    fn rects(n: usize) -> Document {
        let mut doc = Document::new(100.0, 100.0);
        for i in 0..n {
            let id = doc.new_id();
            let shape = RectShape { w: 5.0, h: 5.0, radii: [0.0; 4], corner: Default::default() };
            doc.pages[0].layers[0].objects.push(Object::new(id, ObjKind::Rect(shape), Affine::translate((i as f64, 0.0)), Default::default()));
        }
        doc
    }

    /// How many objects `b` holds that `a` doesn't.
    fn own(a: &SharedDoc, b: &SharedDoc) -> usize {
        let has: Vec<_> = a.layers.iter().flat_map(|v| v.iter()).map(Arc::as_ptr).collect();
        b.layers.iter().flat_map(|v| v.iter()).filter(|o| !has.contains(&Arc::as_ptr(o))).count()
    }

    #[test]
    fn a_state_comes_back_as_it_was_and_holds_only_what_changed() {
        let mut doc = rects(50);
        doc.symbols.push(SymbolDef { id: 900, name: "S".into(), objects: vec![doc.pages[0].layers[0].objects[3].clone()], link: None });
        let first = SharedDoc::new(&doc, None);
        assert!(first.document() == doc);
        type Change = fn(&mut Document);
        let changes: [(&str, usize, usize, Change); 6] = [
            ("one moved", 1, 2, |d| d.pages[0].layers[0].objects[20].apply_transform(Affine::translate((3.0, 4.0)))),
            ("one deleted", 0, 1, |d| drop(d.pages[0].layers[0].objects.remove(7))),
            ("one added in between", 1, 1, |d| {
                let mut o = d.pages[0].layers[0].objects[0].clone();
                o.id = d.new_id();
                d.pages[0].layers[0].objects.insert(30, o);
            }),
            ("one brought up by two", 0, 6, |d| {
                let o = d.pages[0].layers[0].objects.remove(10);
                d.pages[0].layers[0].objects.insert(12, o);
            }),
            ("two far apart", 2, 4, |d| {
                for i in [1, 48] {
                    d.pages[0].layers[0].objects[i].name = "x".into();
                }
            }),
            ("nothing", 0, 0, |_| {}),
        ];
        for (what, held, differ, change) in changes {
            let mut d = doc.clone();
            change(&mut d);
            let s = SharedDoc::new(&d, Some(&first));
            assert!(s.document() == d, "{what}");
            assert_eq!(own(&first, &s), held, "{what}");
            assert_eq!(first.changes(&s, 100).map(|v| v.len()), Some(differ), "{what}");
            assert!(Arc::ptr_eq(&s.symbols, &first.symbols));
        }
    }

    #[test]
    fn more_than_objects_or_too_many_of_them_is_no_list() {
        let doc = rects(10);
        let first = SharedDoc::new(&doc, None);
        let with = |f: fn(&mut Document)| {
            let mut d = doc.clone();
            f(&mut d);
            first.changes(&SharedDoc::new(&d, Some(&first)), 8).is_some()
        };
        assert!(!with(|d| d.pages[0].width = 50.0));
        assert!(!with(|d| d.pages[0].layers[0].visible = false));
        assert!(!with(|d| d.pages[0].layers.push(crate::document::Layer::new(77, "Layer 2"))));
        assert!(!with(|d| d.pages[0].layers[0].objects.reverse()));
        assert!(with(|d| d.pages[0].layers[0].objects.truncate(5)));
        assert!(with(|d| d.reserve_ids_below(5000)), "an id was given: nothing to see");
    }
}
