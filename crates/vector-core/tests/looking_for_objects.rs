//! Looking for an object finds it wherever the last one was, and thousands of them one after the other
//! are found quickly (#200).

use kurbo::Affine;
use std::time::Instant;
use vector_core::document::{Document, Layer};
use vector_core::object::{CornerType, ObjId, ObjKind, Object, RectShape};

fn rect(d: &mut Document) -> Object {
    let shape = RectShape { w: 10.0, h: 10.0, radii: [0.0; 4], corner: CornerType::Round };
    Object::new(d.new_id(), ObjKind::Rect(shape), Affine::IDENTITY, Default::default())
}

/// Two pages with two layers of loose objects, groups and a PowerClip.
fn drawing() -> Document {
    let mut d = Document::new(200.0, 100.0);
    d.add_page(1, 200.0, 100.0);
    for page in 0..2 {
        let id = d.new_id();
        d.pages[page].layers.push(Layer::new(id, "Second"));
        for layer in 0..2 {
            for k in 0..6 {
                let o = match k {
                    2 => {
                        let kids = vec![rect(&mut d), rect(&mut d)];
                        Object::new(d.new_id(), ObjKind::Group(kids), Affine::IDENTITY, Default::default())
                    }
                    4 => {
                        let kind = ObjKind::PowerClip { frame: Box::new(rect(&mut d)), contents: vec![rect(&mut d)] };
                        Object::new(d.new_id(), kind, Affine::IDENTITY, Default::default())
                    }
                    _ => rect(&mut d),
                };
                d.pages[page].layers[layer].objects.push(o);
            }
        }
    }
    d
}

/// Every object: its id, the one it is in, and where it is when it is in none.
fn all(d: &Document) -> Vec<(ObjId, Option<ObjId>, Option<(usize, usize, usize)>)> {
    fn rec(o: &Object, parent: Option<ObjId>, at: Option<(usize, usize, usize)>, out: &mut Vec<(ObjId, Option<ObjId>, Option<(usize, usize, usize)>)>) {
        out.push((o.id, parent, at));
        o.children().into_iter().for_each(|c| rec(c, Some(o.id), None, out));
    }
    let mut out = vec![];
    for (p, page) in d.pages.iter().enumerate() {
        for (l, layer) in page.layers.iter().enumerate() {
            layer.objects.iter().enumerate().for_each(|(i, o)| rec(o, None, Some((p, l, i)), &mut out));
        }
    }
    out
}

#[test]
fn every_object_is_found_after_any_other() {
    let mut d = drawing();
    let check = |d: &mut Document| {
        let all = all(d);
        for &(before, ..) in &all {
            for &(id, parent, at) in &all {
                for missing in [false, true] {
                    // one that isn't there leaves the next to be found too
                    assert!(d.find(if missing { 99999 } else { before }).is_some() != missing);
                    assert_eq!(d.find(id).map(|o| o.id), Some(id));
                }
                d.find(before);
                assert_eq!(d.find_mut(id).map(|o| o.id), Some(id));
                d.find(before);
                assert_eq!((d.locate(id), d.parent_of(id)), (at, parent));
            }
        }
    };
    check(&mut d);
    // the last place is wrong once objects, layers and pages went or changed places
    let last = d.pages[1].layers[1].objects.last().unwrap().id;
    d.find(last);
    d.pages[1].layers[1].objects.truncate(2);
    assert!(d.find(last).is_none() && d.find_mut(last).is_none() && d.locate(last).is_none() && d.parent_of(last).is_none());
    d.pages[0].layers[0].objects.reverse();
    check(&mut d);
    let last = d.pages[1].layers[1].objects[1].id;
    d.find(last);
    d.pages.remove(0);
    d.pages[0].layers.remove(0);
    check(&mut d);
    // and it is no part of the document
    let other = d.clone();
    d.find(d.pages[0].layers[0].objects[0].id);
    assert!(d == other);
}

#[test]
fn thousands_of_objects_are_found_one_after_the_other() {
    let mut d = Document::new(200.0, 100.0);
    let objs: Vec<Object> = (0..20_000).map(|_| rect(&mut d)).collect();
    let mut ids: Vec<ObjId> = objs.iter().map(|o| o.id).collect();
    d.pages[0].layers[0].objects = objs;
    let t = Instant::now();
    for _ in 0..2 {
        assert!(ids.iter().all(|id| d.find_mut(*id).is_some()));
        ids.reverse();
    }
    // 400 million objects looked at when each of them is looked for from the start
    assert!(t.elapsed().as_secs_f64() < 1.0, "{:?}", t.elapsed());
}

#[test]
fn an_object_is_removed_from_where_it_is() {
    let d = drawing();
    for (id, parent, at) in all(&d) {
        let mut e = d.clone();
        e.find(d.pages[1].layers[0].objects[3].id);
        let top = d.top_level_of(id).unwrap();
        assert!(d.pages.iter().flat_map(|p| &p.layers).flat_map(|l| &l.objects).any(|o| o.id == top && o.find(id).is_some()));
        let frame = d.find(parent.unwrap_or(0)).is_some_and(|p| matches!(&p.kind, ObjKind::PowerClip { frame, .. } if frame.id == id));
        let gone = e.remove(id);
        assert_eq!(gone.map(|o| o.id), (!frame).then_some(id), "a PowerClip keeps its frame");
        assert_eq!(e.find(id).is_some(), frame);
        // the other objects are as they were
        let left = all(&e).len();
        assert_eq!(left, all(&d).len() - if frame { 0 } else { d.find(id).unwrap().children().len() + 1 });
        if at.is_some() {
            let mut f = d.clone();
            f.remove_top_level(|o| o.id == id);
            assert!(e == f);
        }
    }
}

#[test]
fn scattered_objects_are_found_quickly() {
    let mut d = Document::new(200.0, 100.0);
    d.add_page(1, 200.0, 100.0);
    let objs: Vec<Object> = (0..10_000).map(|_| rect(&mut d)).collect();
    let ids: Vec<ObjId> = objs.iter().map(|o| o.id).collect();
    d.pages[0].layers[0].objects = objs;
    let p1_obj = rect(&mut d);
    let p1_id = p1_obj.id;
    d.pages[1].layers[0].objects.push(p1_obj);

    let scattered: Vec<ObjId> = ids.iter().step_by(10).copied().collect();
    let t = Instant::now();
    for id in &scattered {
        assert_eq!(d.find(*id).map(|o| o.id), Some(*id));
    }
    assert!(t.elapsed().as_secs_f64() < 1.0, "{:?}", t.elapsed());

    // looking backwards in the same layer and on another page still finds exact locations
    assert_eq!(d.locate(ids[15]), Some((0, 0, 15)));
    assert_eq!(d.locate(p1_id), Some((1, 0, 0)));
    assert_eq!(d.locate(ids[5]), Some((0, 0, 5)));
    assert_eq!(d.locate(999_999), None);
}

#[test]
fn transform_many_scattered_and_nested_objects() {
    use kurbo::{Point, Vec2};
    use vector_core::object::{DimensionKind, DimensionObj};

    let mut d = Document::new(200.0, 100.0);
    d.add_page(1, 200.0, 100.0);
    let mut top_ids = vec![];
    for p in 0..2 {
        for _ in 0..12 {
            let o = rect(&mut d);
            top_ids.push(o.id);
            d.pages[p].layers[0].objects.push(o);
        }
    }
    let child_a = rect(&mut d);
    let child_b = rect(&mut d);
    let (ca_id, cb_id) = (child_a.id, child_b.id);
    let gid = d.new_id();
    d.pages[0].layers[0].objects.push(Object::new(gid, ObjKind::Group(vec![child_a, child_b]), Affine::IDENTITY, Default::default()));

    let child_c = rect(&mut d);
    let cc_id = child_c.id;
    let g2_id = d.new_id();
    d.pages[1].layers[0].objects.push(Object::new(g2_id, ObjKind::Group(vec![child_c]), Affine::IDENTITY, Default::default()));

    // attach a linked dimension to one of the transformed objects
    let mut dim = DimensionObj { kind: DimensionKind::Parallel, points: vec![Point::new(0.0, 0.0), Point::new(10.0, 0.0), Point::new(5.0, -10.0)], ..Default::default() };
    d.attach_dimension(0, &mut dim);
    let dim_id = d.new_id();
    d.pages[0].layers[0].objects.push(Object::new(dim_id, ObjKind::Dimension(dim), Affine::IDENTITY, Default::default()));

    // >8 scattered objects: top-level across pages, a nested child (cc_id), plus a group & its own child (gid + ca_id)
    let mut sel: Vec<ObjId> = top_ids.iter().step_by(2).copied().collect();
    sel.push(gid);
    sel.push(ca_id);
    sel.push(cc_id);
    assert!(sel.len() > 8);

    let shift = Vec2::new(25.0, -10.0);
    d.transform_objects(&sel, Affine::translate(shift));
    d.update_dimensions();

    for (k, &id) in top_ids.iter().enumerate() {
        let b = d.find(id).unwrap().bounds();
        if k % 2 == 0 {
            assert!((b.x0 - 25.0).abs() < 1e-6 && (b.y0 - -10.0).abs() < 1e-6);
        } else {
            assert!(b.x0.abs() < 1e-6 && b.y0.abs() < 1e-6);
        }
    }
    // ca_id was inside gid so it must have moved ONCE, not twice
    let ca_b = d.find(ca_id).unwrap().bounds();
    assert!((ca_b.x0 - 25.0).abs() < 1e-6 && (ca_b.y0 - -10.0).abs() < 1e-6);
    let cb_b = d.find(cb_id).unwrap().bounds();
    assert!((cb_b.x0 - 25.0).abs() < 1e-6 && (cb_b.y0 - -10.0).abs() < 1e-6);
    // nested child cc_id moved even though g2_id wasn't selected
    let cc_b = d.find(cc_id).unwrap().bounds();
    assert!((cc_b.x0 - 25.0).abs() < 1e-6 && (cc_b.y0 - -10.0).abs() < 1e-6);
    // dimension followed top_ids[0]
    let ObjKind::Dimension(dim_after) = &d.find(dim_id).unwrap().kind else { panic!("expected dimension") };
    assert!((dim_after.points[0].x - 25.0).abs() < 1e-6 && (dim_after.points[0].y - -10.0).abs() < 1e-6);
}

#[test]
fn duplicate_many_top_level_and_nested_objects() {
    use kurbo::Vec2;
    use vector_core::ops;

    let mut d = Document::new(200.0, 100.0);
    d.add_page(1, 200.0, 100.0);
    let mut top_ids = vec![];
    for p in 0..2 {
        for _ in 0..10 {
            let o = rect(&mut d);
            top_ids.push(o.id);
            d.pages[p].layers[0].objects.push(o);
        }
    }
    let nested_a = rect(&mut d);
    let nested_b = rect(&mut d);
    let (na_id, nb_id) = (nested_a.id, nested_b.id);
    let gid = d.new_id();
    d.pages[0].layers[0].objects.push(Object::new(gid, ObjKind::Group(vec![nested_a, nested_b]), Affine::IDENTITY, Default::default()));

    // mixed selection in unsorted order: 10 scattered top-level across both pages + 1 nested + 1 missing
    let mut sel: Vec<ObjId> = top_ids.iter().rev().step_by(2).copied().collect();
    sel.push(na_id);
    sel.push(999_999);

    let offset = Vec2::new(15.0, 20.0);
    let copies = ops::duplicate(&mut d, &sel, offset);
    assert_eq!(copies.len(), 11);

    let all = d.all_ids();
    for id in &copies {
        assert!(all.contains(id));
        let b = d.find(*id).unwrap().bounds();
        assert!((b.x0 - 15.0).abs() < 1e-6 && (b.y0 - 20.0).abs() < 1e-6);
    }
    // 5 copies added to page 0, 5 to page 1, and nested_a's copy inserted inside group gid right after nested_a
    assert_eq!(d.pages[0].layers[0].objects.len(), 16);
    assert_eq!(d.pages[1].layers[0].objects.len(), 15);
    let ObjKind::Group(kids) = &d.find(gid).unwrap().kind else { panic!("expected group") };
    assert_eq!(kids.len(), 3);
    assert_eq!(kids[0].id, na_id);
    assert_eq!(kids[1].id, *copies.last().unwrap());
    assert_eq!(kids[2].id, nb_id);
}

#[test]
fn update_dimensions_fast_without_dims_and_updates_symbol_dims() {
    use kurbo::{Point, Vec2};
    use vector_core::document::SymbolDef;
    use vector_core::object::{DimensionKind, DimensionObj};
    use vector_core::ops;

    let mut d = Document::new(200.0, 100.0);
    let ids: Vec<ObjId> = (0..1200)
        .map(|_| {
            let o = rect(&mut d);
            let id = o.id;
            d.pages[0].layers[0].objects.push(o);
            id
        })
        .collect();
    let copies = ops::duplicate(&mut d, &ids, Vec2::new(5.0, 5.0));
    assert_eq!(copies.len(), 1200);
    let t = Instant::now();
    d.update_dimensions();
    assert!(t.elapsed().as_secs_f64() < 1.0, "{:?}", t.elapsed());

    // a dimension inside a symbol (with none on pages) still picks up a scale change
    let dim = DimensionObj { kind: DimensionKind::Parallel, points: vec![Point::new(0.0, 0.0), Point::new(10.0, 0.0), Point::new(5.0, -5.0)], ..Default::default() };
    let sym_dim_id = d.new_id();
    let sym_id = d.new_id();
    d.symbols.push(SymbolDef { id: sym_id, name: "S".into(), objects: vec![Object::new(sym_dim_id, ObjKind::Dimension(dim), Affine::IDENTITY, Default::default())], link: None });
    d.settings.drawing_scale = 2.0;
    d.update_dimensions();
    let ObjKind::Dimension(updated) = &d.symbols[0].objects[0].kind else { panic!("expected dimension") };
    assert_eq!(updated.measure, d.settings.measure());
}

#[test]
fn text_flow_updates_grid_and_clears_wrap_without_walls() {
    use kurbo::Point;
    use vector_core::text::TextObj;

    let mut d = Document::new(200.0, 100.0);
    let mut t = TextObj::paragraph("Hello world", 80.0, 40.0, Default::default());
    t.align_grid = true;
    t.wrap_obstacles = vec![(1, vec![Point::new(0.0, 0.0), Point::new(10.0, 0.0), Point::new(10.0, 10.0)])];
    let tid = d.new_id();
    d.pages[0].layers[0].objects.push(Object::new(tid, ObjKind::Text(t), Affine::translate((0.0, 10.0)), Default::default()));

    // also test a broken link gets cleaned up
    let mut broken = TextObj::paragraph("Orphan", 80.0, 40.0, Default::default());
    broken.link_next = Some(999_999);
    let bid = d.new_id();
    d.pages[0].layers[0].objects.push(Object::new(bid, ObjKind::Text(broken), Affine::IDENTITY, Default::default()));

    d.update_text_flow();
    let ObjKind::Text(t_after) = &d.find(tid).unwrap().kind else { panic!("expected text") };
    assert!(t_after.wrap_obstacles.is_empty());
    assert!(t_after.grid.is_some());
    let ObjKind::Text(b_after) = &d.find(bid).unwrap().kind else { panic!("expected text") };
    assert_eq!(b_after.link_next, None);

    // second call with no links at all still updates align_grid
    d.settings.baseline_spacing = 20.0;
    d.update_text_flow();
    let ObjKind::Text(t_after2) = &d.find(tid).unwrap().kind else { panic!("expected text") };
    assert_eq!(t_after2.grid, Some((20.0, 10.0)));
}
