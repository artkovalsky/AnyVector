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
