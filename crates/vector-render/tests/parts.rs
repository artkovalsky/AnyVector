//! A picture drawn in parts, by several cores or after an edit, is the one drawn as a whole.

use kurbo::{Affine, Vec2};
use tiny_skia as sk;
use vector_core::object::*;
use vector_core::style::*;
use vector_core::text::{CharFormat, TextObj};
use vector_core::{Color, Document};
use vector_render::{parts, RenderOptions, Renderer};

const SIZE: (u32, u32) = (420, 360);

/// The library that fills the shapes cuts a curve at the border of a picture and then draws it with
/// other steps: a few pixels of its smooth edge come out a little lighter or darker.
const FEW: usize = 60;
const SLIGHT: u8 = 72;

/// Objects with everything that looks at more than its own pixels, or could.
fn objects() -> Vec<(&'static str, Object)> {
    let mut id = 100;
    let mut shape = |change: &dyn Fn(&mut Object)| {
        id += 1;
        let mut st = Style { fill: Fill::Solid(Color::rgb(220, 120, 90)), ..Default::default() };
        st.outline.width = 5.0;
        st.outline.color = Some(Color::rgb(0, 60, 120));
        let kind = ObjKind::Polygon(PolygonShape { w: 180.0, h: 150.0, sides: 5, kind: PolygonKind::Star, sharpness: 53.0, nodes: Default::default() });
        let mut o = Object::new(id, kind, Affine::translate((60.3, 50.7)), st);
        change(&mut o);
        o
    };
    let gradient = |kind: GradientKind| Fill::Gradient(Gradient { kind, ..Gradient::linear(Color::BLACK, Color::rgb(250, 200, 0)) });
    let mut v: Vec<(&'static str, Object)> = vec![
        ("plain", shape(&|_| {})),
        ("hairline", shape(&|o| o.style.outline.width = 0.0)),
        ("dashes", shape(&|o| o.style.outline.dash = vec![3.0, 2.0])),
        ("inside", shape(&|o| o.style.outline.position = OutlinePosition::Inside)),
        ("outside", shape(&|o| o.style.outline.position = OutlinePosition::Outside)),
        ("nib", shape(&|o| (o.style.outline.stretch, o.style.outline.nib_angle) = (30.0, 40.0))),
        ("inner shadow", shape(&|o| o.effects.inner_shadow = Some(DropShadow { inner: true, ..Default::default() }))),
        ("drop shadow", shape(&|o| o.effects.drop_shadow = Some(DropShadow::default()))),
        ("perspective shadow", shape(&|o| o.effects.drop_shadow = Some(DropShadow { perspective: true, angle: 40.0, ..Default::default() }))),
        ("bevel", shape(&|o| o.effects.bevel = Some(BevelEffect::default()))),
        ("block shadow", shape(&|o| o.effects.block_shadow = Some(BlockShadow::default()))),
        ("extrude", shape(&|o| o.effects.extrude = Some(ExtrudeEffect::default()))),
        ("contour", shape(&|o| o.effects.contour = Some(ContourEffect::default()))),
        ("table", shape(&|o| o.kind = ObjKind::Table(TableObj::new(3, 3, 180.0, 150.0)))),
        ("linear", shape(&|o| o.style.fill = gradient(GradientKind::Linear))),
        ("radial", shape(&|o| o.style.fill = gradient(GradientKind::Elliptical))),
        ("conical", shape(&|o| o.style.fill = gradient(GradientKind::Conical))),
        ("transparent", shape(&|o| o.style.transparency = Transparency::Uniform(40.0))),
        ("text", shape(&|o| o.kind = ObjKind::Text(TextObj::artistic("Agf", CharFormat { size: 90.0, ..Default::default() })))),
        ("text without outline", shape(&|o| {
            o.kind = ObjKind::Text(TextObj::artistic("Agf", CharFormat { size: 90.0, ..Default::default() }));
            o.style.outline = Outline::none();
        })),
    ];
    let group = |id: ObjId, objs: Vec<Object>| Object::new(id, ObjKind::Group(objs), Affine::IDENTITY, Style::default());
    let mut g = group(900, vec![v[0].1.clone(), v[14].1.clone()]);
    g.style.transparency = Transparency::Uniform(30.0);
    v.push(("transparent group", g));
    let mut frame = v[0].1.clone();
    frame.id = 901;
    v.push(("PowerClip", Object::new(902, ObjKind::PowerClip { frame: Box::new(frame), contents: vec![v[15].1.clone(), v[18].1.clone()] }, Affine::IDENTITY, Style::default())));
    let mut end = v[0].1.clone();
    end.apply_transform(Affine::translate((90.0, 60.0)));
    v.push(("blend", Object::new(903, ObjKind::Blend(BlendObj { start: Box::new(v[0].1.clone()), end: Box::new(end), steps: 5, ..Default::default() }), Affine::IDENTITY, Style::default())));
    v
}

fn opts() -> RenderOptions {
    RenderOptions { page_border: true, ..Default::default() }
}

fn draw(doc: &Document, view: Affine, part: [u32; 4]) -> sk::Pixmap {
    let mut pm = sk::Pixmap::new(part[2], part[3]).unwrap();
    Renderer::new().render_page(doc, 0, Affine::translate((-(part[0] as f64), -(part[1] as f64))) * view, &mut pm, &opts());
    pm
}

fn put(part: &sk::Pixmap, x: u32, y: u32, over: &mut sk::Pixmap) {
    let paint = sk::PixmapPaint { blend_mode: sk::BlendMode::Source, ..Default::default() };
    over.draw_pixmap(x as i32, y as i32, part.as_ref(), &paint, sk::Transform::identity(), None);
}

/// The largest difference of a value, how many differ by more than the smoothing of an edge rounds
/// (one of its 16 steps), and the rows they are in.
fn apart(a: &sk::Pixmap, b: &sk::Pixmap) -> (u8, usize, Option<(usize, usize)>) {
    let (mut most, mut n, mut rows) = (0, 0, None);
    for (i, (x, y)) in a.data().iter().zip(b.data()).enumerate() {
        let d = x.abs_diff(*y);
        most = most.max(d);
        if d > 20 {
            n += 1;
            let row = i / 4 / a.width() as usize;
            rows = Some(rows.map_or((row, row), |(f, _)| (f, row)));
        }
    }
    (most, n, rows)
}

fn page(o: &Object) -> Document {
    let mut doc = Document::new(300.0, 260.0);
    doc.reserve_ids_below(2000);
    doc.pages[0].layers[0].objects = vec![o.clone()];
    doc
}

fn views() -> [Affine; 3] {
    [Affine::translate((15.4, 12.3)) * Affine::scale(1.31), Affine::translate((-160.7, -140.1)) * Affine::scale(2.6), Affine::translate((-20.3, 5.8)) * Affine::scale(0.4)]
}

#[test]
fn bands_make_the_whole_picture() {
    let mut wrong = vec![];
    for (what, o) in objects() {
        let doc = page(&o);
        for (i, view) in views().into_iter().enumerate() {
            let whole = draw(&doc, view, [0, 0, SIZE.0, SIZE.1]);
            let mut got = sk::Pixmap::new(SIZE.0, SIZE.1).unwrap();
            let Some(und) = parts::undivided(&doc, 0, view, &opts()) else { continue };
            for c in parts::bands(SIZE.1, 9, 10, &und).windows(2) {
                put(&draw(&doc, view, [0, c[0], SIZE.0, c[1] - c[0]]), 0, c[0], &mut got);
            }
            let (most, n, rows) = apart(&got, &whole);
            if n > FEW || most > SLIGHT {
                wrong.push(format!("{what}, view {i}: {n} values differ, the most by {most}, rows {rows:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Only what an edit changed is drawn again: nothing of the object stays where it was.
#[test]
fn an_edit_is_drawn_where_it_shows() {
    let mut wrong = vec![];
    for (what, o) in objects() {
        let mut under = objects()[0].1.clone();
        under.id = 1500;
        under.apply_transform(Affine::translate((40.0, -20.0)));
        let mut before = page(&o);
        before.pages[0].layers[0].objects.push(under);
        let mut after = before.clone();
        after.pages[0].layers[0].objects[0].apply_transform(Affine::translate(Vec2::new(23.0, 31.5)));
        for (i, view) in views().into_iter().enumerate() {
            let list = |d: &Document| parts::ink(d, &d.pages[0].layers[0].objects[0], view, &opts());
            let (Some(a), Some(b), Some(und)) = (list(&before), list(&after), parts::undivided(&after, 0, view, &opts())) else { continue };
            let part = parts::to_draw(&[a, b], &und, SIZE);
            let mut got = draw(&before, view, [0, 0, SIZE.0, SIZE.1]);
            if part[2] > 0 {
                put(&draw(&after, view, part), part[0], part[1], &mut got);
            }
            let (most, n, rows) = apart(&got, &draw(&after, view, [0, 0, SIZE.0, SIZE.1]));
            if n > FEW || most > SLIGHT {
                wrong.push(format!("{what}, view {i}: {n} values differ, the most by {most}, rows {rows:?}, part {part:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Scattered edits drawn as multiple disjoint parts match rendering the whole page.
#[test]
fn scattered_edits_in_parts_match_whole() {
    let mut wrong = vec![];
    for (what, o) in objects() {
        let mut second = objects()[0].1.clone();
        second.id = 1500;
        second.apply_transform(Affine::translate((180.0, 140.0)));
        let mut middle = objects()[0].1.clone();
        middle.id = 1501;
        middle.apply_transform(Affine::translate((90.0, 60.0)));

        let mut before = page(&o);
        before.pages[0].layers[0].objects.push(middle);
        before.pages[0].layers[0].objects.push(second);

        let mut after = before.clone();
        after.pages[0].layers[0].objects[0].apply_transform(Affine::translate(Vec2::new(19.0, 23.5)));
        after.pages[0].layers[0].objects[2].apply_transform(Affine::translate(Vec2::new(-14.0, 17.0)));

        for (i, view) in views().into_iter().enumerate() {
            let ink_of = |d: &Document, idx: usize| parts::ink(d, &d.pages[0].layers[0].objects[idx], view, &opts());
            let (Some(a0), Some(b0), Some(a2), Some(b2), Some(und)) =
                (ink_of(&before, 0), ink_of(&after, 0), ink_of(&before, 2), ink_of(&after, 2), parts::undivided(&after, 0, view, &opts()))
            else {
                continue;
            };
            let rects = parts::to_draw_many(&[a0, b0, a2, b2], &und, SIZE);
            for (p, r1) in rects.iter().enumerate() {
                assert!(r1[2] > 0 && r1[3] > 0 && r1[0] + r1[2] <= SIZE.0 && r1[1] + r1[3] <= SIZE.1);
                for r2 in &rects[p + 1..] {
                    let overlap = r1[0] < r2[0] + r2[2] && r2[0] < r1[0] + r1[2] && r1[1] < r2[1] + r2[3] && r2[1] < r1[1] + r1[3];
                    assert!(!overlap, "{what}, view {i}: overlapping parts {r1:?} and {r2:?}");
                }
            }
            let mut got = draw(&before, view, [0, 0, SIZE.0, SIZE.1]);
            for part in &rects {
                put(&draw(&after, view, *part), part[0], part[1], &mut got);
            }
            let (most, n, rows) = apart(&got, &draw(&after, view, [0, 0, SIZE.0, SIZE.1]));
            if n > FEW || most > SLIGHT {
                wrong.push(format!("{what}, view {i}: {n} values differ, the most by {most}, rows {rows:?}, parts {rects:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Two far-apart plain objects redraw as two small disjoint regions instead of one big bounding box.
#[test]
fn far_apart_edits_redraw_two_small_parts() {
    let mut doc = Document::new(400.0, 340.0);
    doc.reserve_ids_below(100);
    let st = Style { fill: Fill::Solid(Color::rgb(200, 60, 40)), ..Default::default() };
    let rect = |w, h| ObjKind::Rect(RectShape { w, h, radii: [0.0; 4], corner: CornerType::Round });
    let a = Object::new(100, rect(24.0, 20.0), Affine::translate((15.0, 15.0)), st.clone());
    let b = Object::new(101, rect(24.0, 20.0), Affine::translate((350.0, 290.0)), st);
    doc.pages[0].layers[0].objects = vec![a, b];

    let mut after = doc.clone();
    after.pages[0].layers[0].objects[0].apply_transform(Affine::translate((5.0, 4.0)));
    after.pages[0].layers[0].objects[1].apply_transform(Affine::translate((-5.0, -4.0)));

    let view = Affine::IDENTITY;
    let boxes = [
        parts::ink(&doc, &doc.pages[0].layers[0].objects[0], view, &opts()).unwrap(),
        parts::ink(&after, &after.pages[0].layers[0].objects[0], view, &opts()).unwrap(),
        parts::ink(&doc, &doc.pages[0].layers[0].objects[1], view, &opts()).unwrap(),
        parts::ink(&after, &after.pages[0].layers[0].objects[1], view, &opts()).unwrap(),
    ];
    let und = parts::undivided(&after, 0, view, &opts()).unwrap();
    let single = parts::to_draw(&boxes, &und, SIZE);
    let many = parts::to_draw_many(&boxes, &und, SIZE);
    assert_eq!(many.len(), 2, "expected 2 disjoint parts, got {many:?}");
    let many_area: u64 = many.iter().map(|p| p[2] as u64 * p[3] as u64).sum();
    let single_area = single[2] as u64 * single[3] as u64;
    assert!(many_area * 5 < single_area, "many_area={many_area}, single_area={single_area}");

    let mut got = draw(&doc, view, [0, 0, SIZE.0, SIZE.1]);
    for part in &many {
        put(&draw(&after, view, *part), part[0], part[1], &mut got);
    }
    let (most, n, _) = apart(&got, &draw(&after, view, [0, 0, SIZE.0, SIZE.1]));
    assert!(n <= FEW && most <= SLIGHT, "most={most}, n={n}");
}
