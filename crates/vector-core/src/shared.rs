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
        let layer_count: usize = doc.pages.iter().map(|p| p.layers.len()).sum();
        let mut layers = Vec::with_capacity(layer_count);
        for (at, l) in doc.pages.iter().flat_map(|p| &p.layers).enumerate() {
            let old = before.and_then(|b| b.layers.get(at));
            let start = match old {
                Some(v) if v.len() == l.objects.len() => match v.iter().zip(&l.objects).position(|(a, b)| a.id != b.id || **a != *b) {
                    None => {
                        layers.push(v.clone());
                        continue;
                    }
                    Some(k) => k,
                },
                _ => 0,
            };
            // an object put in or taken out moves the ones after it
            let mut shift = 0isize;
            let mut list = Vec::with_capacity(l.objects.len());
            if start > 0 {
                list.extend(old.unwrap()[..start].iter().cloned());
            }
            for (i, o) in l.objects.iter().enumerate().skip(start) {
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
                list.push(shared(o, was));
            }
            layers.push(Arc::new(list));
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

    /// A document holding only the objects needed to draw `page` (that page's own layers and the
    /// master layers on page 0). Keeps the same page count and metadata while avoiding cloning
    /// every other page of a multipage drawing.
    pub fn document_for_page(&self, page: usize) -> Document {
        let mut doc = (*self.rest).clone();
        doc.trail = self.trail.clone();
        doc.symbols = (*self.symbols).clone();
        doc.pattern_tiles = (*self.tiles).clone();
        let mut at = 0usize;
        for (pi, p) in doc.pages.iter_mut().enumerate() {
            for l in &mut p.layers {
                if let Some(objects) = self.layers.get(at) {
                    if pi == page || (pi == 0 && l.master != 0) {
                        l.objects = objects.iter().map(|o| (**o).clone()).collect();
                    }
                }
                at += 1;
            }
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
            // the same objects in the same order: those that are different
            let in_place = a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.id == y.id);
            if in_place {
                out.extend(a.iter().zip(b).filter(|(x, y)| !Arc::ptr_eq(x, y)).flat_map(|(x, y)| [&**x, &**y]));
            } else if a.len() > b.len() && subseq_diff(a, b, &mut out) {
                // scattered deletions keeping the remaining objects in order
            } else if b.len() > a.len() && subseq_diff(b, a, &mut out) {
                // scattered insertions keeping the existing objects in order
            } else if a.len() == b.len() && a.len() + b.len() > most && reorder_diff(a, b, most.saturating_sub(out.len()), &mut out) {
                // scattered objects moved to the back or to the front: only they changed stacking order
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

/// When `short` is an exact `Arc::ptr_eq` subsequence of `long`, appends the skipped elements of
/// `long` to `out` and returns `true`; otherwise leaves `out` unchanged and returns `false`.
fn subseq_diff<'a>(long: &'a [Arc<Object>], short: &'a [Arc<Object>], out: &mut Vec<&'a Object>) -> bool {
    let start = out.len();
    let mut j = 0;
    for x in long {
        if j < short.len() && Arc::ptr_eq(x, &short[j]) {
            j += 1;
        } else {
            out.push(&**x);
        }
    }
    if j == short.len() {
        true
    } else {
        out.truncate(start);
        false
    }
}

/// Detects a ToBack or ToFront reorder of up to `limit` objects between equal-length slices `a`
/// and `b`: when the remaining objects stay in the exact same relative order (`Arc::ptr_eq`), only
/// pixels covered by the moved objects can differ.
fn reorder_diff<'a>(a: &'a [Arc<Object>], b: &'a [Arc<Object>], limit: usize, out: &mut Vec<&'a Object>) -> bool {
    // ToBack: a suffix of `b` matches a subsequence of `a` (walk backwards)
    {
        let mut bi = b.len();
        let mut skipped: Vec<&Object> = Vec::new();
        for x in a.iter().rev() {
            if bi > 0 && Arc::ptr_eq(x, &b[bi - 1]) {
                bi -= 1;
            } else {
                skipped.push(&**x);
                if skipped.len() > limit {
                    break;
                }
            }
        }
        if skipped.len() == bi && skipped.len() <= limit {
            // Confirm `b[..bi]` contains the exact same pointers as `skipped`
            let same = b[..bi].iter().all(|y| skipped.iter().any(|&s| std::ptr::eq(&**y, s)));
            if same {
                out.extend(skipped);
                return true;
            }
        }
    }
    // ToFront: a prefix of `b` matches a subsequence of `a` (walk forwards)
    {
        let mut bi = 0;
        let mut skipped: Vec<&Object> = Vec::new();
        for x in a {
            if bi < b.len() && Arc::ptr_eq(x, &b[bi]) {
                bi += 1;
            } else {
                skipped.push(&**x);
                if skipped.len() > limit {
                    break;
                }
            }
        }
        let tail = b.len() - bi;
        if skipped.len() == tail && skipped.len() <= limit {
            let same = b[bi..].iter().all(|y| skipped.iter().any(|&s| std::ptr::eq(&**y, s)));
            if same {
                out.extend(skipped);
                return true;
            }
        }
    }
    false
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
        assert!(with(|d| d.palette.push(crate::NamedColor::new("#FF00FF", crate::Color::rgb(255, 0, 255)))), "document palette strip does not affect canvas drawing");
    }

    #[test]
    fn unchanged_layers_reuse_arc_and_partial_prefix_shares_objects() {
        let mut doc = Document::new(100.0, 100.0);
        for p in 0..20 {
            if p > 0 {
                doc.add_page(p, 100.0, 100.0);
            }
            for i in 0..100 {
                let id = doc.new_id();
                let shape = RectShape { w: 5.0, h: 5.0, radii: [0.0; 4], corner: Default::default() };
                doc.pages[p].layers[0].objects.push(Object::new(id, ObjKind::Rect(shape), Affine::translate((i as f64, p as f64)), Default::default()));
            }
        }
        let first = SharedDoc::new(&doc, None);

        // edit one object mid-layer on page 10
        let mut edited = doc.clone();
        edited.pages[10].layers[0].objects[50].name = "changed".into();
        let second = SharedDoc::new(&edited, Some(&first));
        assert!(second.document() == edited);
        for p in 0..20 {
            assert_eq!(Arc::ptr_eq(&first.layers[p], &second.layers[p]), p != 10, "page {p}");
        }
        assert_eq!(own(&first, &second), 1);
        assert_eq!(first.changes(&second, 10).map(|v| v.len()), Some(2));

        // swap two adjacent objects mid-layer (same length, id mismatch at index 50)
        let mut swapped = doc.clone();
        swapped.pages[10].layers[0].objects.swap(50, 51);
        let third = SharedDoc::new(&swapped, Some(&first));
        assert!(third.document() == swapped);
        for p in 0..20 {
            assert_eq!(Arc::ptr_eq(&first.layers[p], &third.layers[p]), p != 10, "swapped page {p}");
        }
        assert_eq!(own(&first, &third), 0);
    }

    #[test]
    fn document_for_page_keeps_target_page_and_master_layers_only() {
        let mut doc = rects(10);
        doc.add_page(1, 100.0, 100.0);
        doc.add_page(2, 100.0, 100.0);
        let m = doc.new_master_layer(1);
        let mid = doc.new_id();
        let shape = RectShape { w: 4.0, h: 4.0, radii: [0.0; 4], corner: Default::default() };
        doc.pages[0].layers[m].objects.push(Object::new(mid, ObjKind::Rect(shape.clone()), Affine::IDENTITY, Default::default()));
        for p in [1, 2] {
            let id = doc.new_id();
            doc.pages[p].layers[0].objects.push(Object::new(id, ObjKind::Rect(shape.clone()), Affine::translate((p as f64, 0.0)), Default::default()));
        }
        let shared = SharedDoc::new(&doc, None);
        let only1 = shared.document_for_page(1);
        assert_eq!(only1.pages.len(), 3);
        assert!(only1.pages[0].layers[0].objects.is_empty());
        assert_eq!(only1.pages[0].layers[m].objects.len(), 1);
        assert_eq!(only1.pages[1].layers[0].objects.len(), 1);
        assert!(only1.pages[2].layers[0].objects.is_empty());
    }

    #[test]
    fn scattered_deletes_and_reorders_report_only_affected_objects() {
        let doc = rects(200);
        let first = SharedDoc::new(&doc, None);

        // Delete every 10th object (20 scattered deletions)
        let mut del = doc.clone();
        let mut idx = 0usize;
        del.pages[0].layers[0].objects.retain(|_| {
            let keep = idx % 10 != 0;
            idx += 1;
            keep
        });
        let s_del = SharedDoc::new(&del, Some(&first));
        let diff = first.changes(&s_del, 100).expect("scattered deletions should produce diff");
        assert_eq!(diff.len(), 20);

        // Send every 10th object to the back (index 0 is already at the back, so 19 move)
        let mut back = doc.clone();
        let ids: Vec<ObjId> = back.pages[0].layers[0].objects.iter().step_by(10).map(|o| o.id).collect();
        crate::ops::reorder(&mut back, &ids, crate::ops::Order::ToBack);
        let s_back = SharedDoc::new(&back, Some(&first));
        let diff = first.changes(&s_back, 100).expect("scattered ToBack should produce diff");
        assert_eq!(diff.len(), 19);

        // Send every 10th object to the front
        let mut front = doc.clone();
        crate::ops::reorder(&mut front, &ids, crate::ops::Order::ToFront);
        let s_front = SharedDoc::new(&front, Some(&first));
        let diff = first.changes(&s_front, 100).expect("scattered ToFront should produce diff");
        assert_eq!(diff.len(), 20);
    }
}
