//! Frames, zoom speed, pointer, window icon and older hardware (#168, #172, #174, #193).

use super::*;
use std::time::{Duration, Instant};
use vector_core::object::{BlendObj, ContourEffect, DropShadow};
use vector_core::style::Gradient;
use vector_core::text::{CharFormat, TextObj};

// ---- the benchmark of #174 and #168 ----

/// A drawing of `n` objects in rows and columns over the page, of the kinds that cost the most to
/// draw: shapes with outlines, gradients, texts, transparency, shadows, contours, blends, groups
/// and PowerClips.
fn heavy_objects(d: &mut crate::docview::DocView, n: usize) -> Vec<Object> {
    let pr = d.page_ref().rect();
    let cols = ((n as f64 * pr.width() / pr.height()).sqrt().ceil() as usize).max(1);
    let rows = n.div_ceil(cols);
    let (cw, ch) = (pr.width() / cols as f64, pr.height() / rows as f64);
    let color = |i: usize| Color::rgb((i * 53 % 256) as u8, (i * 97 % 256) as u8, (i * 29 % 256) as u8);
    let mut objs = vec![];
    for i in 0..n {
        let at = Affine::translate((pr.x0 + (i % cols) as f64 * cw, pr.y0 + (i / cols) as f64 * ch));
        let (w, h) = (cw * 1.1, ch * 1.1);
        let mut st = Style { fill: Fill::Solid(color(i)), ..Default::default() };
        st.outline.width = 0.35;
        st.outline.color = Some(Color::BLACK);
        let rect = |w: f64, h: f64| ObjKind::Rect(RectShape { w, h, radii: [h * 0.2; 4], corner: CornerType::Round });
        let ellipse = |w: f64, h: f64| ObjKind::Ellipse(EllipseShape { w, h, kind: EllipseKind::Ellipse, start: 90.0, end: 90.0, clockwise: false });
        let star = |w: f64, h: f64| ObjKind::Polygon(PolygonShape { w, h, sides: 5, kind: PolygonKind::Star, sharpness: 53.0, nodes: Default::default() });
        let text = |s: String, size: f64| {
            let mut t = TextObj::artistic(&s, CharFormat { size, ..Default::default() });
            t.format.color = Some(color(i + 1));
            ObjKind::Text(t)
        };
        let mut new = |kind: ObjKind, at: Affine, st: &Style| Object::new(d.doc.new_id(), kind, at, st.clone());
        let mut o = match i % 20 {
            0..=3 => new(rect(w, h), at, &st),
            4..=6 => new(star(w, h), at, &st),
            7 | 8 => {
                st.fill = Fill::Gradient(Gradient::linear(color(i), color(i + 7)));
                new(rect(w, h), at, &st)
            }
            9 | 10 => {
                st.fill = Fill::Gradient(Gradient::radial(color(i), color(i + 7)));
                new(ellipse(w, h), at, &st)
            }
            11..=15 => {
                st.outline = vector_core::Outline::none();
                new(text(format!("Text {i}"), h * 0.4), at * Affine::translate((0.0, h * 0.6)), &st)
            }
            16 => {
                st.outline = vector_core::Outline::none();
                let words = format!("Paragraph number {i} with a few words that wrap in its frame");
                new(ObjKind::Text(TextObj::paragraph(&words, w, h, CharFormat { size: h * 0.18, ..Default::default() })), at, &st)
            }
            17 => {
                st.transparency = vector_core::style::Transparency::Uniform(50.0);
                new(ellipse(w * 1.4, h * 1.4), at, &st)
            }
            18 => {
                let kids = vec![new(rect(w, h), at, &st), new(star(w, h), at, &st), new(text(format!("G{i}"), h * 0.4), at * Affine::translate((0.0, h * 0.6)), &st)];
                new(ObjKind::Group(kids), Affine::IDENTITY, &st)
            }
            _ => new(ellipse(w, h), at, &st),
        };
        match i {
            // the effects: about one object in thirty
            _ if i % 120 == 19 => o.effects.drop_shadow = Some(DropShadow { offset: kurbo::Vec2::new(2.0, 2.0), feather: 2.0, ..Default::default() }),
            _ if i % 120 == 39 => o.effects.contour = Some(ContourEffect { offset: 1.0, steps: 3, ..Default::default() }),
            _ if i % 120 == 59 => {
                let mut end = new(star(w * 0.5, h * 0.5), at * Affine::translate((w * 2.0, 0.0)), &st);
                end.style.fill = Fill::Solid(color(i + 3));
                let kind = ObjKind::Blend(BlendObj { start: Box::new(o.clone()), end: Box::new(end), steps: 8, ..Default::default() });
                o = new(kind, Affine::IDENTITY, &st);
            }
            _ if i % 240 == 79 => {
                let inner = new(star(w * 2.0, h * 2.0), at, &st);
                let kind = ObjKind::PowerClip { frame: Box::new(o.clone()), contents: vec![inner] };
                o = new(kind, Affine::IDENTITY, &st);
            }
            _ => {}
        }
        objs.push(o);
    }
    objs
}

/// Times of a run of frames.
struct Frames(Vec<Duration>);

impl Frames {
    fn say(&self, what: &str) {
        let ms = |d: &Duration| d.as_secs_f64() * 1000.0;
        let mean = self.0.iter().map(ms).sum::<f64>() / self.0.len().max(1) as f64;
        let worst = self.0.iter().map(ms).fold(0.0, f64::max);
        eprintln!("{what:<40} {:>3} frames, mean {mean:>8.1} ms, worst {worst:>8.1} ms", self.0.len());
    }
}

fn timed(h: &mut Harness<'_, AnyVectorApp>, out: &mut Frames) {
    let t = Instant::now();
    h.step();
    out.0.push(t.elapsed());
}

/// A main window with a document, at 60 frames a second.
fn smooth_harness<'a>() -> Harness<'a, AnyVectorApp> {
    smooth_window(egui::vec2(1920.0, 1051.0))
}

fn smooth_window<'a>(size: egui::Vec2) -> Harness<'a, AnyVectorApp> {
    let mut h = Harness::builder().with_accessibility_check(false).with_size(size).with_step_dt(1.0 / 60.0).wgpu_setup(test_wgpu()).build_eframe(|cc| {
        let mut app = AnyVectorApp::new(cc);
        app.splash = None;
        app.pending.clear();
        app
    });
    h.state_mut().new_default_document();
    h.state_mut().dialogs.new_doc = None;
    for _ in 0..3 {
        h.step();
    }
    h
}

fn wheel(h: &mut Harness<'_, AnyVectorApp>, lines: f32) {
    h.input_mut().events.push(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: egui::vec2(0.0, lines), phase: egui::TouchPhase::Move, modifiers: egui::Modifiers::NONE, source: egui::MouseWheelSource::Unknown });
}

/// How long the next frame waits when nothing happens (zero: it is drawn at once).
fn next_frame(h: &Harness<'_, AnyVectorApp>) -> Duration {
    h.output().viewport_output[&egui::ViewportId::ROOT].repaint_delay
}

/// Zooming with the wheel, panning, one edit and idle frames with a drawing of 3000 objects, on
/// the page in view and close up. The times go to the test's output (`--nocapture`).
#[test]
#[ignore]
fn bench_heavy_drawing() {
    let mut h = smooth_harness();
    {
        let d = h.state_mut().doc_mut().unwrap();
        let objs = heavy_objects(d, 3000);
        d.add_objects("Drawing", objs);
        d.selection.clear();
    }
    let mut first = Frames(vec![]);
    timed(&mut h, &mut first);
    first.say("first frame");
    let c = h.state().doc().unwrap().canvas_rect.center();
    move_to(&mut h, c);
    let rest = |h: &mut Harness<'_, AnyVectorApp>| (0..8).for_each(|_| h.step());
    for (place, zoom) in [("whole page", 1.0), ("close up", 8.0)] {
        h.state_mut().doc_mut().unwrap().zoom_at(c, zoom);
        rest(&mut h);
        // two notches in and two out, 4 frames apart
        let mut f = Frames(vec![]);
        for lines in [1.0, 1.0, -1.0, -1.0] {
            wheel(&mut h, lines);
            for _ in 0..4 {
                timed(&mut h, &mut f);
            }
        }
        f.say(&format!("{place}: zoom with the wheel"));
        rest(&mut h);
        // the middle button drags the view
        let mut f = Frames(vec![]);
        let button = |down: bool, pos: egui::Pos2| egui::Event::PointerButton { pos, button: egui::PointerButton::Middle, pressed: down, modifiers: egui::Modifiers::NONE };
        h.input_mut().events.push(button(true, c));
        h.step();
        for k in 1..=12 {
            move_to(&mut h, c + egui::vec2(9.0, 5.0) * (6 - (k - 6i32).abs()) as f32);
            timed(&mut h, &mut f);
        }
        h.input_mut().events.push(button(false, c));
        f.say(&format!("{place}: pan with the middle button"));
        rest(&mut h);
        // the object nearest to the middle moved, as an arrow key does
        let mut f = Frames(vec![]);
        let id = {
            let d = h.state().doc().unwrap();
            let at = d.to_doc(c);
            let far = |o: &Object| (o.bounds().center() - at).hypot();
            d.page_ref().layers[0].objects.iter().min_by(|a, b| far(a).total_cmp(&far(b))).map(|o| o.id).unwrap()
        };
        for dx in [1.0, -1.0, 1.0, -1.0] {
            h.state_mut().doc_mut().unwrap().modify("Nudge", |doc, _| doc.transform_objects(&[id], Affine::translate((dx, 0.0))));
            timed(&mut h, &mut f);
        }
        f.say(&format!("{place}: one edit"));
        rest(&mut h);
        // the pointer moves over the drawing: nothing of it changes
        let mut f = Frames(vec![]);
        for k in 0..10 {
            move_to(&mut h, c + egui::vec2(k as f32 * 7.0, k as f32 * 3.0));
            timed(&mut h, &mut f);
        }
        f.say(&format!("{place}: pointer moves"));
        rest(&mut h);
        // a second with nothing happening: how many frames are drawn?
        let (mut drawn, mut left) = (0, Duration::from_secs(1));
        loop {
            let wait = next_frame(&h).max(Duration::from_secs_f64(1.0 / 60.0));
            if wait > left {
                break;
            }
            left -= wait;
            drawn += 1;
            // the first few tell
            if drawn > 5 && next_frame(&h).is_zero() {
                drawn = 60;
                break;
            }
            h.step();
        }
        eprintln!("{:<40} {drawn:>3} frames drawn in a second", format!("{place}: nothing happens"));
        h.state_mut().doc_mut().unwrap().zoom_page();
    }
}

/// An edit that draws a part of the picture tells how long the whole takes at least: many objects
/// pasted into an empty page are not quick to draw because the empty page was (#200).
#[test]
#[ignore]
fn visual_a_part_that_takes_long_is_remembered() {
    let mut h = smooth_harness();
    let d = h.state_mut().doc_mut().unwrap();
    d.cache.made.as_mut().expect("the empty page was drawn").cost = Duration::ZERO;
    let objs = heavy_objects(d, 300);
    d.add_objects("Pasted", objs);
    h.step();
    assert!(h.state().doc().unwrap().cache.made.unwrap().cost > Duration::ZERO);
}

/// Many objects at once and many pages (#200): selecting, moving, scaling,
/// coloring, undoing, turning pages. The times go to the test's output (`--nocapture`).
/// `ANYVECTOR_BENCH_OBJECTS` is how many objects the drawing has (2000).
#[test]
#[ignore]
fn bench_many_objects() {
    let n = std::env::var("ANYVECTOR_BENCH_OBJECTS").ok().and_then(|v| v.parse().ok()).unwrap_or(2000usize);
    let button = |down: bool, pos: egui::Pos2| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: down, modifiers: egui::Modifiers::NONE };
    let run = |h: &mut Harness<'_, AnyVectorApp>, what: &str, times: usize, act: &mut dyn FnMut(&mut Harness<'_, AnyVectorApp>, usize)| {
        let mut f = Frames(vec![]);
        for k in 0..times {
            let t = Instant::now();
            act(h, k);
            h.step();
            f.0.push(t.elapsed());
        }
        f.say(what);
    };
    let mut h = smooth_harness();
    {
        let d = h.state_mut().doc_mut().unwrap();
        let objs = heavy_objects(d, n);
        d.add_objects("Drawing", objs);
        d.selection.clear();
    }
    (0..8).for_each(|_| h.step());
    let c = h.state().doc().unwrap().canvas_rect.center();
    let ids: Vec<_> = h.state().doc().unwrap().doc.pages[0].layers[0].objects.iter().map(|o| o.id).collect();
    for (name, some) in [("a tenth", ids.iter().copied().step_by(10).collect::<Vec<_>>()), ("all", ids.clone())] {
        run(&mut h, &format!("{name}: selected"), 1, &mut |h, _| h.state_mut().doc_mut().unwrap().selection = some.clone());
        run(&mut h, &format!("{name}: pointer moves"), 10, &mut |h, k| move_to(h, c + egui::vec2(k as f32 * 7.0, k as f32 * 3.0)));
        run(&mut h, &format!("{name}: zoom with the wheel"), 8, &mut |h, k| if k % 4 == 0 { wheel(h, if k == 0 { 1.0 } else { -1.0 }) });
        (0..12).for_each(|_| h.step());
        // dragged by the middle of the selection, then by its corner handle
        let bb = {
            let d = h.state().doc().unwrap();
            let b = d.doc.selection_bounds(&d.selection).unwrap();
            d.to_screen_rect(b)
        };
        for (what, from) in [("moved", c), ("scaled", bb.max + egui::vec2(6.0, 6.0))] {
            h.state_mut().doc_mut().unwrap().selection = some.clone();
            move_to(&mut h, from);
            h.step();
            h.input_mut().events.push(button(true, from));
            h.step();
            run(&mut h, &format!("{name}: being {what}"), 10, &mut |h, k| move_to(h, from + egui::vec2(-4.0, -3.0) * (k + 2) as f32));
            let dragging = matches!(h.state().ts.drag, crate::tools::Drag::Transform { .. });
            run(&mut h, &format!("{name}: {what}, dropped ({dragging})"), 1, &mut |h, _| h.input_mut().events.push(button(false, from + egui::vec2(-44.0, -33.0))));
            (0..4).for_each(|_| h.step());
            run(&mut h, &format!("{name}: {what}, undone"), 1, &mut |h, _| h.state_mut().run(Cmd::Undo));
            (0..4).for_each(|_| h.step());
        }
        h.state_mut().doc_mut().unwrap().selection = some.clone();
        run(&mut h, &format!("{name}: another color"), 2, &mut |h, k| {
            h.state_mut().doc_mut().unwrap().modify("Fill", |doc, sel| {
                for id in sel.iter() {
                    let Some(o) = doc.find_mut(*id) else { continue };
                    o.style.fill = Fill::Solid(Color::rgb(200, 30 * k as u8, 60));
                }
            });
        });
        (0..4).for_each(|_| h.step());
        for (what, cmd) in [("duplicated", Cmd::Duplicate), ("to the back", Cmd::Order(vector_core::ops::Order::ToBack)), ("deleted", Cmd::Delete)] {
            h.state_mut().doc_mut().unwrap().selection = some.clone();
            run(&mut h, &format!("{name}: {what}"), 1, &mut |h, _| h.state_mut().run(cmd.clone()));
            h.state_mut().run(Cmd::Undo);
            (0..4).for_each(|_| h.step());
        }
    }
    // 20 pages
    {
        let d = h.state_mut().doc_mut().unwrap();
        d.selection.clear();
        d.modify("Pages", |doc, _| {
            let (w, hh) = (doc.pages[0].width, doc.pages[0].height);
            for _ in 0..19 {
                let at = doc.pages.len();
                doc.add_page(at, w, hh);
            }
        });
        for page in 1..20 {
            d.page = page;
            let objs = heavy_objects(d, n / 4);
            d.doc.pages[page].layers[0].objects = objs;
        }
        d.after_change();
        d.page = 0;
    }
    (0..8).for_each(|_| h.step());
    run(&mut h, "20 pages: the next page", 5, &mut |h, k| h.state_mut().doc_mut().unwrap().page = k + 1);
    (0..8).for_each(|_| h.step());
    run(&mut h, "20 pages: pointer moves", 10, &mut |h, k| move_to(h, c + egui::vec2(k as f32 * 7.0, k as f32 * 3.0)));
    let one = h.state().doc().unwrap().doc.pages[5].layers[0].objects[n / 8].id;
    run(&mut h, "20 pages: one edit", 4, &mut |h, k| {
        let dx = if k % 2 == 0 { 1.0 } else { -1.0 };
        h.state_mut().doc_mut().unwrap().modify("Nudge", |doc, _| doc.transform_objects(&[one], Affine::translate((dx, 0.0))));
    });
}

/// What everyday work costs with next to nothing in the drawing (#200): the pointer moves, a
/// rectangle is drawn, zoomed, panned and moved. Each frame is timed with the triangles made of it,
/// which the window needs too; the texture bytes are what goes to the graphics card.
/// `ANYVECTOR_BENCH_OBJECTS` puts that many objects on the page first, `ANYVECTOR_BENCH_ROUNDS`
/// repeats it all (for a profiler).
#[test]
#[ignore]
fn bench_everyday_work() {
    let number = |v: &str, or: usize| std::env::var(v).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let mut h = smooth_harness();
    {
        let d = h.state_mut().doc_mut().unwrap();
        let objs = heavy_objects(d, number("ANYVECTOR_BENCH_OBJECTS", 0));
        if !objs.is_empty() {
            d.add_objects("Drawing", objs);
        }
        d.selection.clear();
    }
    (0..60).for_each(|_| h.step());
    let c = h.state().doc().unwrap().canvas_rect.center();
    #[derive(Default)]
    struct Cost(Vec<f64>, Vec<f64>, usize, usize);
    fn frame(h: &mut Harness<'_, AnyVectorApp>, out: &mut Cost) {
        let t = Instant::now();
        h.step();
        out.0.push(t.elapsed().as_secs_f64() * 1000.0);
        let shapes = h.output().shapes.clone();
        let t = Instant::now();
        let made = h.ctx.tessellate(shapes, 1.0);
        out.1.push(t.elapsed().as_secs_f64() * 1000.0);
        out.2 = made.iter().map(|p| if let egui::epaint::Primitive::Mesh(m) = &p.primitive { m.vertices.len() } else { 0 }).sum();
        out.3 = made.len();
    }
    let say = |what: &str, c: &mut Cost| {
        let mid = |v: &mut Vec<f64>| {
            v.sort_by(f64::total_cmp);
            (v[v.len() / 2], v[v.len() - 1])
        };
        let ((a, worst), (b, _)) = (mid(&mut c.0), mid(&mut c.1));
        eprintln!("{what:<28} {:>4} frames: ui+picture {a:>6.2} ms (worst {worst:>6.2}), triangles {b:>5.2} ms, {} vertices, {} meshes", c.0.len(), c.2, c.3);
    };
    let button = |b: egui::PointerButton, down: bool, pos: egui::Pos2| egui::Event::PointerButton { pos, button: b, pressed: down, modifiers: egui::Modifiers::NONE };
    let rounds = number("ANYVECTOR_BENCH_ROUNDS", 1);
    let mut all: [Cost; 6] = Default::default();
    for _ in 0..rounds {
        for k in 0..60 {
            move_to(&mut h, c + egui::vec2(k as f32 * 3.0, k as f32));
            frame(&mut h, &mut all[0]);
        }
        // draw a rectangle
        h.state_mut().set_tool(crate::tools::ToolId::Rectangle);
        move_to(&mut h, c);
        h.step();
        h.input_mut().events.push(button(egui::PointerButton::Primary, true, c));
        h.step();
        for k in 1..=40 {
            move_to(&mut h, c + egui::vec2(k as f32 * 4.0, k as f32 * 3.0));
            frame(&mut h, &mut all[1]);
        }
        h.input_mut().events.push(button(egui::PointerButton::Primary, false, c + egui::vec2(160.0, 120.0)));
        for _ in 0..3 {
            frame(&mut h, &mut all[2]);
        }
        h.state_mut().set_tool(crate::tools::ToolId::Pick);
        h.step();
        for lines in [1.0, 1.0, -1.0, -1.0] {
            wheel(&mut h, lines);
            for _ in 0..8 {
                frame(&mut h, &mut all[3]);
            }
        }
        (0..20).for_each(|_| h.step());
        move_to(&mut h, c);
        h.input_mut().events.push(button(egui::PointerButton::Middle, true, c));
        h.step();
        for k in 1..=40i32 {
            move_to(&mut h, c + egui::vec2(9.0, 5.0) * (20 - (k - 20).abs()) as f32);
            frame(&mut h, &mut all[4]);
        }
        h.input_mut().events.push(button(egui::PointerButton::Middle, false, c));
        (0..20).for_each(|_| h.step());
        // the rectangle, still selected, moved
        let at = c + egui::vec2(60.0, 40.0);
        move_to(&mut h, at);
        h.step();
        h.input_mut().events.push(button(egui::PointerButton::Primary, true, at));
        h.step();
        for k in 1..=40i32 {
            move_to(&mut h, at + egui::vec2(5.0, 3.0) * (20 - (k - 20).abs()) as f32);
            frame(&mut h, &mut all[5]);
        }
        h.input_mut().events.push(button(egui::PointerButton::Primary, false, at));
        h.step();
        h.state_mut().run(Cmd::Undo);
        (0..10).for_each(|_| h.step());
    }
    for (what, c) in ["pointer moves", "rectangle being drawn", "rectangle done", "zoom with the wheel", "pan", "object being moved"].iter().zip(&mut all) {
        say(what, c);
    }
}

// ---- pictures drawn in parts (#200) ----

/// Objects with the effects that need care when a picture is drawn in parts, over the page of `d`.
fn careful_objects(d: &mut crate::docview::DocView) -> Vec<Object> {
    use vector_core::object::{BevelEffect, BlockShadow, ExtrudeEffect, TableObj};
    use vector_core::style::{ArrowHead, OutlinePosition};
    let pr = d.page_ref().rect();
    let mut out = vec![];
    for i in 0..14 {
        let at = Affine::translate((pr.x0 + pr.width() * (0.06 + 0.24 * (i % 4) as f64), pr.y0 + pr.height() * (0.04 + 0.24 * (i / 4) as f64)));
        let (w, h) = (pr.width() * 0.17, pr.height() * 0.15);
        let mut st = Style { fill: Fill::Solid(Color::rgb(220, (i * 17) as u8, 90)), ..Default::default() };
        st.outline.width = 5.0;
        st.outline.color = Some(Color::rgb(0, 60, 120));
        let kind = ObjKind::Polygon(PolygonShape { w, h, sides: 5, kind: PolygonKind::Star, sharpness: 53.0, nodes: Default::default() });
        let mut o = Object::new(d.doc.new_id(), kind, at, st);
        let e = &mut o.effects;
        match i {
            0 => o.style.outline.position = OutlinePosition::Inside,
            1 => o.style.outline.position = OutlinePosition::Outside,
            2 => e.inner_shadow = Some(DropShadow { inner: true, ..Default::default() }),
            3 => e.drop_shadow = Some(DropShadow::default()),
            4 => e.bevel = Some(BevelEffect::default()),
            5 => e.block_shadow = Some(BlockShadow::default()),
            6 => e.extrude = Some(ExtrudeEffect::default()),
            7 => e.contour = Some(ContourEffect::default()),
            8 => o.kind = ObjKind::Table(TableObj::new(3, 3, w, h)),
            9 => o.style.fill = Fill::Gradient(Gradient { kind: vector_core::style::GradientKind::Conical, ..Gradient::linear(Color::BLACK, Color::WHITE) }),
            10 => o.style.transparency = vector_core::style::Transparency::Uniform(40.0),
            11 => (o.style.outline.start_arrow, o.style.outline.end_arrow) = (Some(ArrowHead::Triangle), Some(ArrowHead::Triangle)),
            12 => o.style.outline.dash = vec![3.0, 2.0],
            _ => o.kind = ObjKind::Text(TextObj::artistic("Agf", CharFormat { size: h, ..Default::default() })),
        }
        out.push(o);
    }
    out
}

/// How far two pictures are from each other: the largest difference of a value and how many pixels
/// differ by more than the smoothing of an edge rounds.
fn apart(a: &egui::ColorImage, b: &egui::ColorImage) -> (u8, usize) {
    assert_eq!(a.size, b.size);
    let mut far = (0, 0);
    for (p, q) in a.pixels.iter().zip(&b.pixels) {
        let d = p.to_array().iter().zip(q.to_array()).map(|(x, y)| x.abs_diff(y)).max().unwrap_or(0);
        far = (far.0.max(d), far.1 + (d > 20) as usize);
    }
    far
}

/// Allowed count of differing anti-aliased edge pixels (`d > 20`), proportional to the total length
/// of band and crop borders where `tiny-skia` clips cubics (`EdgeClipper` / `CubicEdge`). Zero
/// cuts require an exact match (0 differing pixels).
fn cut_pixel_limit(before_cuts: &[u32], part_cuts: &[u32], part: [u32; 4], size: (u32, u32)) -> usize {
    let [px, py, pw, ph] = part;
    let (w, h) = size;
    let mut cut_len = 0usize;
    if !before_cuts.is_empty() {
        for &y in &before_cuts[1..before_cuts.len().saturating_sub(1)] {
            if y >= py && y < py + ph {
                cut_len += (w - pw) as usize;
            } else {
                cut_len += w as usize;
            }
        }
    }
    if part_cuts.len() > 2 {
        cut_len += (part_cuts.len() - 2) * pw as usize;
    }
    if py > 0 {
        cut_len += pw as usize;
    }
    if py + ph < h {
        cut_len += pw as usize;
    }
    if px > 0 {
        cut_len += ph as usize;
    }
    if px + pw < w {
        cut_len += ph as usize;
    }
    if cut_len == 0 {
        0
    } else {
        (cut_len / 14).max(60)
    }
}

/// Many cores at once, and only the part where something changed, give the picture that one core
/// draws in one go — across 1, 2, 4 and 8-core band divisions regardless of the host core count.
#[test]
fn a_picture_in_parts_is_the_whole_picture() {
    use crate::picture::{band_cuts, changed_part, image_for_cores, whole, Params};
    use vector_core::shared::SharedDoc;
    let mut d = crate::docview::DocView::new(vector_core::Document::new(600.0, 400.0), "Test".into(), 10);
    let mut objs = heavy_objects(&mut d, 240);
    objs.extend(careful_objects(&mut d));
    let careful: Vec<_> = objs[240..].iter().map(|o| o.id).collect();
    d.doc.pages[0].layers[0].objects = objs;
    let size = (900, 640);
    let r = vector_render::Renderer::new();
    let params = |zoom: f64, x: f64, y: f64, wireframe: bool| {
        let view = Affine::translate((x, y)) * Affine::scale(zoom);
        let opts = vector_render::RenderOptions { wireframe, page_border: true, ..Default::default() };
        Params { page: 0, mode: crate::docview::ViewMode::Enhanced, size, view, scale: zoom, opts, proof: None }
    };
    let views = [params(1.4, 20.3, 30.7, false), params(3.7, -640.2, -410.9, false), params(1.4, 20.3, 30.7, true)];
    for (i, p) in views.iter().enumerate() {
        let want = image_for_cores(&r, &d.doc, p, whole(p), None, 1).unwrap();
        for nc in [1usize, 2, 4, 8] {
            let threads = (nc > 1).then_some(nc);
            let bands = image_for_cores(&r, &d.doc, p, whole(p), threads, nc).unwrap();
            let cuts = if threads.is_some() { band_cuts(&d.doc, p, whole(p), nc) } else { vec![0, size.1] };
            let limit = cut_pixel_limit(&[], &cuts, whole(p), size);
            let (far, n) = apart(&bands, &want);
            eprintln!("view {i}, {nc} cores: {n} pixels differ (limit {limit}), the most by {far}");
            assert!(n <= limit && far <= 80, "view {i}, {nc} cores: {n} pixels differ (limit {limit}), the most by {far}");
            if nc > 1 {
                // Fewer worker threads with the same band division produce the exact same pixels
                assert!(image_for_cores(&r, &d.doc, p, whole(p), Some(nc.min(3)), nc).unwrap() == bands, "view {i}, {nc} cores: fewer threads draw the same");
            }
        }
    }
    // one edit after the other: the picture before it, and over it what the edit changed
    let first = SharedDoc::new(&d.doc, None);
    let mut in_parts = 0;
    for (i, p) in views[..2].iter().enumerate() {
        let befores: [(usize, Vec<u32>, egui::ColorImage); 4] = [1usize, 2, 4, 8].map(|nc| {
            let th = (nc > 1).then_some(nc);
            let cuts = if th.is_some() { band_cuts(&d.doc, p, whole(p), nc) } else { vec![0, size.1] };
            let img = image_for_cores(&r, &d.doc, p, whole(p), th, nc).unwrap();
            (nc, cuts, img)
        });
        for (k, id) in d.doc.pages[0].layers[0].objects.iter().map(|o| o.id).enumerate().filter(|(_, id)| *id % 23 == 0 || careful.contains(id)) {
            let is_careful = careful.contains(&id);
            for edit in ["moved", "deleted", "colored"] {
                let mut doc = d.doc.clone();
                let o = &mut doc.pages[0].layers[0].objects;
                match edit {
                    "moved" => o[k].apply_transform(Affine::translate((31.0, -17.5))),
                    "deleted" => drop(o.remove(k)),
                    _ => o[k].style.fill = Fill::Solid(Color::rgb(10, 200, 30)),
                }
                let now = SharedDoc::new(&doc, Some(&first));
                let changes = first.changes(&now, 1000).expect("only objects changed");
                let Some(part) = changed_part(&changes, &doc, p) else { continue };
                in_parts += 1;
                let want = image_for_cores(&r, &doc, p, whole(p), None, 1).unwrap();
                // Check all 4 core divisions on careful objects (including object 249), and 4 + 8 on the rest
                for (nc, bcuts, before) in &befores {
                    if !is_careful && !matches!(*nc, 4 | 8) {
                        continue;
                    }
                    let th = (*nc > 1).then_some(*nc);
                    let pcuts = if th.is_some() && part[2] > 0 { band_cuts(&doc, p, part, *nc) } else { vec![0, part[3]] };
                    let mut got = before.clone();
                    if part[2] > 0 {
                        let new = image_for_cores(&r, &doc, p, part, th, *nc).unwrap();
                        for (row, from) in new.pixels.chunks_exact(new.size[0]).enumerate() {
                            let at = (part[1] as usize + row) * got.size[0] + part[0] as usize;
                            got.pixels[at..at + from.len()].copy_from_slice(from);
                        }
                    }
                    let limit = cut_pixel_limit(bcuts, &pcuts, part, size);
                    let (far, n) = apart(&got, &want);
                    assert!(n <= limit && far <= 80, "view {i}, object {k} {edit} ({nc} cores): {n} pixels differ (limit {limit}), the most by {far}, part {part:?}");
                }
            }
        }
    }
    assert!(in_parts > 60, "{in_parts} edits were drawn in parts");
}

// ---- frames only when something happens (#174) ----

/// Lets `secs` seconds pass after the last frame as the event loop does: only the frames the window
/// asks for are drawn. How many there were.
pub(super) fn live(h: &mut Harness<'_, AnyVectorApp>, secs: f64) -> usize {
    let (mut drawn, mut left) = (0, secs);
    loop {
        let wait = next_frame(h).as_secs_f64().max(1.0 / 60.0);
        if wait > left {
            return drawn;
        }
        left -= wait;
        h.input_mut().time = Some(h.ctx.input(|i| i.time) + wait);
        h.step();
        h.input_mut().time = None;
        drawn += 1;
    }
}

/// A document with a black square, two curves and a text, drawn; the ids in that order.
fn small_drawing(h: &mut Harness<'_, AnyVectorApp>) -> Vec<vector_core::ObjId> {
    let d = h.state_mut().doc_mut().unwrap();
    let mut black = Style { fill: Fill::Solid(Color::BLACK), ..Default::default() };
    black.outline = vector_core::Outline::none();
    let mut line = Style { fill: Fill::None, ..Default::default() };
    line.outline.width = 1.0;
    line.outline.color = Some(Color::rgb(0x1e, 0x90, 0xff));
    let square = ObjKind::Rect(RectShape { w: 200.0, h: 200.0, radii: [0.0; 4], corner: CornerType::Round });
    let wave = |y: f64| {
        let mut p = kurbo::BezPath::new();
        p.move_to((60.0, y));
        for k in 0..12 {
            let x = 60.0 + 40.0 * k as f64;
            p.curve_to((x + 10.0, y - 30.0), (x + 30.0, y + 30.0), (x + 40.0, y));
        }
        ObjKind::Path(vector_core::path::NodePath::from_bez(&p))
    };
    let text = ObjKind::Text(TextObj::artistic("Idle", CharFormat { size: 60.0, ..Default::default() }));
    let mut objs = vec![];
    for (kind, at, st) in [(square, (200.0, 300.0), &black), (wave(120.0), (0.0, 0.0), &line), (wave(180.0), (0.0, 0.0), &line), (text, (80.0, 640.0), &black)] {
        objs.push(Object::new(d.doc.new_id(), kind, Affine::translate(at), st.clone()));
    }
    let ids = objs.iter().map(|o| o.id).collect();
    d.add_objects("Drawing", objs);
    d.selection.clear();
    h.step();
    ids
}

/// Settings that could not be saved are reported after the message that is open: the window rests
/// until it is closed.
#[test]
fn a_failed_save_waits_for_the_open_message_without_drawing() {
    let mut h = smooth_harness();
    let dir = std::env::temp_dir().join(format!("anyvector-save-waits-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("AnyVector"), b"").unwrap();
    h.state_mut().dialogs.message_box = Some(("Title".into(), "Text".into()));
    live(&mut h, 3.0);
    crate::settings::TEST_FILE.with(|f| *f.borrow_mut() = Some(dir.join("AnyVector").join("settings.json")));
    h.state().settings.save();
    crate::settings::TEST_FILE.with(|f| *f.borrow_mut() = None);
    assert!(crate::settings::save_error_waits());
    live(&mut h, 1.0);
    assert_eq!(live(&mut h, 5.0), 0, "frames while the message is open");
    h.state_mut().dialogs.message_box = None;
    for _ in 0..3 {
        h.step();
    }
    let (_, text) = h.state().dialogs.message_box.clone().expect("the settings error");
    assert!(text.starts_with("The settings could not be saved"), "{text}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Nothing happens: the window draws no frames, whatever it shows, and a click draws a few.
#[test]
#[ignore]
fn visual_idle_window_draws_no_frames() {
    let mut h = smooth_harness();
    let quiet = |h: &mut Harness<'_, AnyVectorApp>, what: &str| {
        // the messages go by the clock on the wall
        h.state_mut().message = None;
        let few = live(h, 3.0);
        assert!(few < 30, "{what}: {few} frames before it rests");
        assert_eq!(live(h, 20.0), 0, "{what}: frames while nothing happens");
    };
    quiet(&mut h, "an empty drawing");
    let ids = small_drawing(&mut h);
    quiet(&mut h, "a drawing");
    h.state_mut().doc_mut().unwrap().selection = ids.clone();
    h.step();
    quiet(&mut h, "a selection");
    let c = h.state().doc().unwrap().canvas_rect.center();
    move_to(&mut h, c);
    h.step();
    quiet(&mut h, "the pointer over the drawing");
    // a curve begun and left
    h.state_mut().set_tool(crate::tools::ToolId::Bezier);
    click(&mut h, c);
    click(&mut h, c + egui::vec2(60.0, 40.0));
    assert!(h.state().ts.is_busy());
    quiet(&mut h, "a curve begun");
    h.state_mut().finish_tool();
    h.state_mut().set_tool(crate::tools::ToolId::Pick);
    h.state_mut().run(Cmd::Undo);
    quiet(&mut h, "after a command");
    h.state_mut().open_options(crate::commands::OptionsPage::App, None);
    quiet(&mut h, "the Options dialog");
    h.state_mut().dialogs = Default::default();
    // two drawings side by side
    h.state_mut().new_default_document();
    h.state_mut().doc_layout = 2;
    quiet(&mut h, "two windows");
    h.state_mut().doc_layout = 0;
    h.state_mut().docs.clear();
    h.state_mut().active = None;
    h.state_mut().home_open = true;
    quiet(&mut h, "the Home screen");
}

/// What goes by time still gets its frames in a window where nothing else happens: the caret, a
/// message, a toolbox button held down, a brush held still, LiveSketch and the backup.
#[test]
#[ignore]
fn visual_timed_things_get_their_frames() {
    use crate::tools::ToolId;
    use egui_kittest::kittest::Queryable;
    let mut h = smooth_harness();
    let ids = small_drawing(&mut h);
    live(&mut h, 2.0);

    // the caret of the text being edited blinks twice a second
    let at = {
        let d = h.state().doc().unwrap();
        let b = d.doc.find(ids[3]).unwrap().bounds();
        to_screen(&h, b.center().x, b.center().y)
    };
    h.state_mut().set_tool(ToolId::Text);
    click(&mut h, at);
    assert!(h.state().doc().unwrap().text_edit.is_some(), "the text is being edited");
    h.state_mut().message = None;
    let mut seen: Vec<image::RgbaImage> = vec![];
    for _ in 0..6 {
        // frames a click still asks for
        while next_frame(&h) < Duration::from_millis(20) {
            h.step();
        }
        let (drawn, wait) = (Instant::now(), next_frame(&h));
        assert!(wait <= Duration::from_millis(520), "the caret blinks in {wait:?}");
        let img = shot(&mut h);
        if !seen.contains(&img) {
            seen.push(img);
        }
        std::thread::sleep(wait.saturating_sub(drawn.elapsed()));
        h.step();
    }
    assert_eq!(seen.len(), 2, "with the caret and without");
    h.state_mut().finish_tool();
    h.state_mut().set_tool(ToolId::Pick);
    live(&mut h, 2.0);

    // a message goes away by itself
    h.state_mut().flash("Done");
    let until = h.state().time() + 0.4;
    h.state_mut().message.as_mut().unwrap().until = until;
    h.step();
    let t = Instant::now();
    while h.state().message.is_some() {
        assert!(t.elapsed() < Duration::from_secs(5), "the message stays");
        std::thread::sleep(next_frame(&h).min(Duration::from_secs(5)));
        h.step();
    }

    // a toolbox button held down opens its flyout, the pointer still
    let r = h.query_by_label("Shape Tool (F10)").map(|n| n.rect()).expect("the Shape tool's button");
    let open = |h: &Harness<'_, AnyVectorApp>| egui::Popup::is_any_open(&h.ctx);
    move_to(&mut h, r.center());
    h.step();
    press(&mut h, r.center(), true);
    h.step();
    live(&mut h, 0.3);
    assert!(!open(&h), "too early");
    live(&mut h, 0.6);
    assert!(open(&h), "the flyout opens while the button is held");
    press(&mut h, r.center(), false);
    h.step();
    close_menu(&mut h);
    live(&mut h, 2.0);

    // the Twirl tool goes on turning while it is held still
    let path = |h: &Harness<'_, AnyVectorApp>| h.state().doc().unwrap().doc.find(ids[1]).unwrap().world_path();
    h.state_mut().doc_mut().unwrap().selection = vec![ids[1]];
    h.state_mut().set_tool(ToolId::Twirl);
    // beside a node of the curve
    let p = to_screen(&h, 256.0, 120.0);
    move_to(&mut h, p);
    h.step();
    press(&mut h, p, true);
    h.step();
    let mut turned = vec![path(&h)];
    for _ in 0..3 {
        let n = live(&mut h, 0.25);
        assert!(n >= 10, "{n} frames in a quarter of a second");
        turned.push(path(&h));
    }
    assert!(turned.windows(2).all(|w| w[0] != w[1]), "it turns all the time");
    press(&mut h, p, false);
    h.step();
    live(&mut h, 2.0);

    // the strokes of LiveSketch become a curve when its timer ends
    h.state_mut().doc_mut().unwrap().selection.clear();
    h.state_mut().settings.topts.ls_timer = 1.5;
    h.state_mut().set_tool(ToolId::LiveSketch);
    let n = |h: &Harness<'_, AnyVectorApp>| h.state().doc().unwrap().page_ref().all_objects().count();
    let had = n(&h);
    drag(&mut h, p + egui::vec2(-80.0, 100.0), p + egui::vec2(120.0, 160.0));
    live(&mut h, 1.0);
    assert_eq!(n(&h), had, "the timer runs");
    live(&mut h, 2.0);
    assert_eq!(n(&h), had + 1, "the timer ended");

    // a changed drawing: a frame comes when its backup is due
    h.state_mut().set_tool(ToolId::Pick);
    h.state_mut().settings.auto_backup = true;
    h.state_mut().settings.auto_backup_minutes = 1;
    h.state_mut().message = None;
    h.step();
    live(&mut h, 2.0);
    let wait = next_frame(&h);
    assert!(wait > Duration::from_secs(1) && wait <= Duration::from_secs(60), "the next backup in {wait:?}");
}

/// The Assets docker makes three thumbnails in a frame. The others come by themselves, without the mouse moving.
#[test]
fn a_folder_of_assets_gets_all_its_thumbnails() {
    let first = temp_file("assets", "00.png");
    for i in 0..24u8 {
        image::RgbImage::from_pixel(8, 8, image::Rgb([i * 10, 90, 40])).save(first.with_file_name(format!("{i:02}.png"))).unwrap();
    }
    let mut h = plain_harness();
    let app = h.state_mut();
    app.settings.asset_folders = vec![first.parent().unwrap().to_string_lossy().into()];
    (app.settings.asset_icon_view, app.settings.asset_thumb) = (true, 32.0);
    app.dockers.show(crate::dockers::DockerId::Assets);
    app.message = None;
    h.step();
    live(&mut h, 3.0);
    assert_eq!(h.state().dockers.ui.assets.thumbs.values().flatten().count(), 24);
    assert_eq!(live(&mut h, 20.0), 0, "frames when all are there");
    let _ = std::fs::remove_dir_all(first.parent().unwrap());
}

// ---- the picture during a gesture (#174) ----

/// As if the picture shown had taken a second to draw, and its next one were held back on its thread.
fn slow_picture(d: &mut crate::docview::DocView, held: bool) {
    d.cache.made.as_mut().unwrap().cost = Duration::from_secs(1);
    d.cache.hold.store(held, std::sync::atomic::Ordering::Relaxed);
}

/// The picture shows the view the window has.
fn exact(d: &crate::docview::DocView) -> bool {
    d.cache.job.is_none() && d.cache.made.is_some_and(|m| m.view == (d.zoom, d.origin))
}

/// A point of the drawing in the window.
fn to_screen(h: &Harness<'_, AnyVectorApp>, x: f64, y: f64) -> egui::Pos2 {
    h.state().doc().unwrap().to_screen(kurbo::Point::new(x, y))
}

fn shot(h: &mut Harness<'_, AnyVectorApp>) -> image::RgbaImage {
    h.render().expect("render")
}

/// The black square shows where the window has it now, within a pixel or two: just inside each
/// edge it is black, just outside the page is white.
fn check_square(h: &mut Harness<'_, AnyVectorApp>, id: vector_core::ObjId, what: &str) {
    let img = shot(h);
    let d = h.state().doc().unwrap();
    let r = d.to_screen_rect(d.doc.find(id).unwrap().bounds());
    let gray = |p: egui::Pos2| img.get_pixel(p.x.round() as u32, p.y.round() as u32)[0];
    // a third along the edges: the handles sit at the corners and in the middle
    let (x, y) = (r.left() + r.width() / 3.0, r.top() + r.height() / 3.0);
    for (edge, out) in [
        (egui::pos2(x, r.top()), egui::vec2(0.0, -1.0)),
        (egui::pos2(x, r.bottom()), egui::vec2(0.0, 1.0)),
        (egui::pos2(r.left(), y), egui::vec2(-1.0, 0.0)),
        (egui::pos2(r.right(), y), egui::vec2(1.0, 0.0)),
    ] {
        let (inside, outside) = (gray(edge - out * 3.0), gray(edge + out * 3.0));
        assert!(inside < 40 && outside > 215, "{what}: the edge at {edge:?} is {inside} inside and {outside} outside");
    }
}

/// Zooming with the wheel and panning a drawing that takes long to draw: the frames in between show
/// its last picture at its place and size, and the exact picture follows, the same as one drawn at once.
#[test]
#[ignore]
fn visual_gestures_reuse_the_last_picture() {
    let mut h = smooth_harness();
    let ids = small_drawing(&mut h);
    h.state_mut().doc_mut().unwrap().selection = vec![ids[0]];
    let c = to_screen(&h, 260.0, 380.0);
    move_to(&mut h, c);
    for _ in 0..5 {
        h.step();
    }
    let finish = |h: &mut Harness<'_, AnyVectorApp>, what: &str| {
        let d = h.state_mut().doc_mut().unwrap();
        assert!(!exact(d) && d.cache.job.is_some(), "{what}: its picture is still being drawn");
        slow_picture(d, false);
        wait_until(h, |a| exact(a.doc().unwrap()));
        live(h, 1.0);
        let followed = shot(h);
        check_square(h, ids[0], &format!("{what}, exact"));
        h.state_mut().doc_mut().unwrap().cache.key = 0;
        h.step();
        live(h, 1.0);
        assert!(followed == shot(h), "{what}: the picture that followed is not the one drawn at once");
    };
    // two notches in: 21 % closer
    slow_picture(h.state_mut().doc_mut().unwrap(), true);
    for _ in 0..2 {
        wheel(&mut h, 1.0);
        for _ in 0..12 {
            h.step();
        }
    }
    save(&mut h, "174_zooming_in");
    check_square(&mut h, ids[0], "zooming in");
    finish(&mut h, "zooming in");
    save(&mut h, "174_zoomed_in");
    // three out: the picture is smaller than the window, the page goes on around it
    slow_picture(h.state_mut().doc_mut().unwrap(), true);
    for _ in 0..3 {
        wheel(&mut h, -1.0);
        for _ in 0..12 {
            h.step();
        }
    }
    save(&mut h, "174_zooming_out");
    check_square(&mut h, ids[0], "zooming out");
    finish(&mut h, "zooming out");
    save(&mut h, "174_zoomed_out");
    // the middle button drags the drawing; so does the Pan tool
    let middle = |down: bool, pos: egui::Pos2| egui::Event::PointerButton { pos, button: egui::PointerButton::Middle, pressed: down, modifiers: egui::Modifiers::NONE };
    let origin = h.state().doc().unwrap().origin;
    slow_picture(h.state_mut().doc_mut().unwrap(), true);
    h.input_mut().events.push(middle(true, c));
    h.step();
    for k in 1..=6 {
        move_to(&mut h, c + egui::vec2(30.0, 12.0) * k as f32);
        h.step();
    }
    let moved = h.state().doc().unwrap().origin - origin;
    assert!((moved - egui::vec2(180.0, 72.0)).length() < 20.0, "the view moved by {moved:?}");
    save(&mut h, "174_panning");
    check_square(&mut h, ids[0], "panning");
    h.input_mut().events.push(middle(false, c + egui::vec2(180.0, 72.0)));
    h.step();
    finish(&mut h, "panning");
    h.state_mut().set_tool(crate::tools::ToolId::Pan);
    slow_picture(h.state_mut().doc_mut().unwrap(), true);
    drag(&mut h, c, c + egui::vec2(-150.0, -60.0));
    h.state_mut().set_tool(crate::tools::ToolId::Pick);
    h.step();
    check_square(&mut h, ids[0], "the Pan tool");
    finish(&mut h, "the Pan tool");
}

/// What isn't a gesture shows at once, also in the middle of one: a zoom command, an edit, undo,
/// another view mode.
#[test]
#[ignore]
fn visual_commands_are_exact_at_once() {
    let mut h = smooth_harness();
    let ids = small_drawing(&mut h);
    let c = to_screen(&h, 260.0, 380.0);
    move_to(&mut h, c);
    h.step();
    let id = ids[0];
    type Act = fn(&mut AnyVectorApp, vector_core::ObjId);
    let acts: [(&str, Act); 7] = [
        ("zoom in", |a, _| a.run(Cmd::ZoomIn)),
        ("zoom to page", |a, _| a.run(Cmd::ZoomToPage)),
        ("an edit", |a, id| a.doc_mut().unwrap().modify("Move", |doc, _| doc.transform_objects(&[id], Affine::translate((20.0, 10.0))))),
        ("undo", |a, _| a.run(Cmd::Undo)),
        ("wireframe", |a, _| a.doc_mut().unwrap().view_mode = crate::docview::ViewMode::Wireframe),
        ("enhanced", |a, _| a.doc_mut().unwrap().view_mode = crate::docview::ViewMode::Enhanced),
        ("a new picture", |a, _| a.run(Cmd::RefreshWindow)),
    ];
    for (what, act) in acts {
        // in the middle of a gesture
        slow_picture(h.state_mut().doc_mut().unwrap(), true);
        wheel(&mut h, 1.0);
        for _ in 0..12 {
            h.step();
        }
        assert!(h.state().doc().unwrap().cache.job.is_some(), "{what}: the gesture's picture is being drawn");
        act(h.state_mut(), id);
        h.step();
        h.step();
        let d = h.state().doc().unwrap();
        assert!(exact(d), "{what}: {:?}, the view is {:?}", d.cache.made.unwrap().view, (d.zoom, d.origin));
        assert!(d.cache.copy.is_none(), "{what}: nothing is kept for the gesture");
        if d.view_mode == crate::docview::ViewMode::Enhanced {
            check_square(&mut h, id, what);
        }
    }
}

/// Options ▸ Display: Manual refresh keeps the last picture until Refresh Window, Interruptible refresh turned off
/// makes the window wait for the picture of a gesture.
#[test]
#[ignore]
fn visual_refresh_options() {
    let mut h = smooth_harness();
    let id = small_drawing(&mut h)[0];
    let nudge = |h: &mut Harness<'_, AnyVectorApp>| {
        h.state_mut().doc_mut().unwrap().modify("Nudge", |doc, _| doc.transform_objects(&[id], Affine::translate((40.0, 0.0))));
        h.step();
        h.step();
    };
    let key = |h: &Harness<'_, AnyVectorApp>| h.state().doc().unwrap().cache.key;
    h.state_mut().settings.manual_refresh = true;
    h.step();
    let before = key(&h);
    nudge(&mut h);
    assert_eq!(key(&h), before, "the last picture stays");
    h.state_mut().run(Cmd::RefreshWindow);
    h.step();
    h.step();
    assert_ne!(key(&h), before);
    check_square(&mut h, id, "Refresh Window");
    h.state_mut().settings.manual_refresh = false;
    nudge(&mut h);
    check_square(&mut h, id, "Manual refresh turned off");

    for interruptible in [true, false] {
        h.state_mut().settings.interruptible_refresh = interruptible;
        slow_picture(h.state_mut().doc_mut().unwrap(), true);
        let c = to_screen(&h, 260.0, 380.0);
        move_to(&mut h, c);
        wheel(&mut h, 1.0);
        for _ in 0..12 {
            h.step();
        }
        let d = h.state().doc().unwrap();
        assert_eq!((d.cache.job.is_some(), exact(d)), (interruptible, !interruptible));
        // the thread that was held is let go
        d.cache.hold.store(false, std::sync::atomic::Ordering::Relaxed);
        h.state_mut().doc_mut().unwrap().cache.key = 0;
        settle(&mut h);
    }
    check_square(&mut h, id, "Interruptible refresh turned off");
}

/// Two drawings side by side, both with a gesture's picture to come: each gets its own.
#[test]
#[ignore]
fn visual_two_windows_get_their_pictures() {
    let mut h = smooth_harness();
    small_drawing(&mut h);
    h.state_mut().new_default_document();
    small_drawing(&mut h);
    h.state_mut().doc_layout = 2;
    for _ in 0..4 {
        h.step();
    }
    for d in h.state_mut().docs.iter_mut() {
        slow_picture(d, true);
        d.zoom_at(d.canvas_rect.center(), 1.3);
        crate::picture::moved(d);
    }
    h.step();
    assert!(h.state().docs.iter().all(|d| d.cache.job.is_some() && !exact(d)), "both are being drawn");
    save(&mut h, "174_two_windows_waiting");
    for d in h.state_mut().docs.iter_mut() {
        slow_picture(d, false);
    }
    wait_until(&mut h, |a| a.docs.iter().all(exact));
    save(&mut h, "174_two_windows");
    // a closed drawing gives its picture up
    let d = &mut h.state_mut().docs[0];
    slow_picture(d, true);
    d.zoom_at(d.canvas_rect.center(), 1.3);
    crate::picture::moved(d);
    h.step();
    assert!(h.state().docs[0].cache.job.is_some());
    h.state_mut().docs.remove(0);
    h.state_mut().active = Some(0);
    h.step();
    wait_until(&mut h, |a| exact(&a.docs[0]));
}

/// What is kept of the objects while only the view changes (their bounds, their layouts, the steps of
/// a blend) goes with every kind of change. Each change here brings something into a close-up it was
/// out of before; seen from the whole page and then from there, the drawing is the one drawn afresh.
#[test]
#[ignore]
fn visual_every_change_shows_from_another_view() {
    use vector_core::document::{Layer, SymbolDef};
    use vector_core::ObjId;
    let mut h = smooth_window(egui::vec2(900.0, 720.0));
    let ids: Vec<ObjId> = {
        let d = h.state_mut().doc_mut().unwrap();
        let ids: Vec<ObjId> = (0..24).map(|_| d.doc.new_id()).collect();
        let st = Style { fill: Fill::Solid(Color::rgb(200, 60, 40)), ..Default::default() };
        let shape = |w: f64, h: f64| ObjKind::Rect(RectShape { w, h, radii: [2.0; 4], corner: CornerType::Round });
        let boxed = |i: usize, x: f64, y: f64, w: f64, h: f64| Object::new(ids[i], shape(w, h), Affine::translate((x, y)), st.clone());
        let text = |i: usize, t: TextObj, x: f64, y: f64| Object::new(ids[i], ObjKind::Text(t), Affine::translate((x, y)), Style::text_default());
        let format = |size: f64| CharFormat { size, ..Default::default() };
        let holder = |i: usize, kind: ObjKind| Object::new(ids[i], kind, Affine::IDENTITY, Style::default());
        let mut first = TextObj::paragraph("Few words", 200.0, 30.0, format(12.0));
        first.link_next = Some(ids[6]);
        let mut second = TextObj::paragraph("", 90.0, 40.0, format(12.0));
        second.link_prev = Some(ids[5]);
        let mut hidden = boxed(17, 470.0, 340.0, 20.0, 12.0);
        hidden.visible = false;
        d.doc.symbols.push(SymbolDef { id: 9001, name: "Dot".into(), objects: vec![boxed(12, 0.0, 0.0, 10.0, 10.0)], link: None });
        let objs = vec![
            boxed(0, 100.0, 100.0, 40.0, 40.0),
            boxed(1, 300.0, 380.0, 50.0, 40.0),
            boxed(2, 300.0, 440.0, 50.0, 10.0),
            boxed(3, 290.0, 340.0, 60.0, 20.0),
            text(4, TextObj::artistic("Text", format(20.0)), 250.0, 360.0),
            text(5, first, 30.0, 600.0),
            text(6, second, 400.0, 345.0),
            holder(9, ObjKind::Blend(BlendObj { start: Box::new(boxed(7, 200.0, 420.0, 8.0, 8.0)), end: Box::new(boxed(8, 700.0, 420.0, 8.0, 8.0)), steps: 1, ..Default::default() })),
            holder(10, ObjKind::Group(vec![Object::new(ids[13], ObjKind::Group(vec![boxed(11, 100.0, 50.0, 15.0, 15.0)]), Affine::IDENTITY, Style::default())])),
            Object::new(ids[14], ObjKind::Symbol(9001), Affine::translate((300.0, 460.0)), Style::default()),
            holder(15, ObjKind::PowerClip { frame: Box::new(boxed(20, 560.0, 440.0, 40.0, 25.0)), contents: vec![Object::new(ids[16], shape(15.0, 15.0), Affine::translate((100.0, 440.0)), Style { fill: Fill::Solid(Color::BLACK), ..Default::default() })] }),
            hidden,
        ];
        d.add_objects("Drawing", objs);
        let mut master = Layer::new(9002, "Master");
        master.master = 1;
        master.objects = vec![boxed(18, 100.0, 700.0, 18.0, 18.0)];
        d.doc.pages[0].layers.push(master);
        d.selection.clear();
        ids
    };
    // the whole page, and a close-up of 250 points from (375, 330) on
    let size = h.state().doc().unwrap().canvas_rect.size();
    let page = (0.4, egui::vec2(100.0, 10.0));
    let zoom = size.x as f64 / 250.0;
    let near = (zoom, -egui::vec2(375.0, 330.0) * zoom as f32);
    let look = |h: &mut Harness<'_, AnyVectorApp>, view: (f64, egui::Vec2)| {
        let d = h.state_mut().doc_mut().unwrap();
        (d.zoom, d.origin) = view;
        h.step();
        assert!(exact(h.state().doc().unwrap()));
    };
    let canvas = |h: &mut Harness<'_, AnyVectorApp>| {
        let r = h.state().doc().unwrap().canvas_rect;
        image::imageops::crop_imm(&shot(h), r.left() as u32, r.top() as u32, r.width() as u32, r.height() as u32).to_image()
    };
    // the close-up after the whole page, by when all is known that is kept
    let seen = |h: &mut Harness<'_, AnyVectorApp>| {
        look(h, page);
        look(h, near);
        assert!(h.state().doc().unwrap().cache.known.is_some());
        canvas(h)
    };
    let afresh = |h: &mut Harness<'_, AnyVectorApp>| {
        h.state_mut().doc_mut().unwrap().cache.key = 0;
        h.step();
        canvas(h)
    };
    type Change = fn(&mut vector_core::Document, &[ObjId]);
    let changes: [(&str, Change); 12] = [
        ("a move", |doc, ids| doc.transform_objects(&[ids[0]], Affine::translate((400.0, 300.0)))),
        ("a shadow", |doc, ids| doc.find_mut(ids[1]).unwrap().effects.drop_shadow = Some(DropShadow { offset: kurbo::Vec2::new(90.0, 0.0), feather: 4.0, ..Default::default() })),
        ("an outline", |doc, ids| doc.find_mut(ids[2]).unwrap().style.outline.width = 80.0),
        ("a contour", |doc, ids| doc.find_mut(ids[3]).unwrap().effects.contour = Some(ContourEffect { offset: 10.0, steps: 4, ..Default::default() })),
        ("a longer text", |doc, ids| {
            let ObjKind::Text(t) = &mut doc.find_mut(ids[4]).unwrap().kind else { panic!() };
            t.content = "Text that is much longer now".into();
        }),
        ("the text of the frame before", |doc, ids| {
            let ObjKind::Text(t) = &mut doc.find_mut(ids[5]).unwrap().kind else { panic!() };
            t.content = "Many words that go on into the next frame, line by line. ".repeat(4);
        }),
        ("the steps of a blend", |doc, ids| {
            let ObjKind::Blend(b) = &mut doc.find_mut(ids[9]).unwrap().kind else { panic!() };
            b.steps = 12;
        }),
        ("an object in groups", |doc, ids| doc.find_mut(ids[11]).unwrap().apply_transform(Affine::translate((420.0, 295.0)))),
        ("a symbol", |doc, ids| {
            let mut o = doc.symbols[0].objects[0].clone();
            (o.id, o.transform) = (ids[19], Affine::translate((120.0, -5.0)));
            doc.symbols[0].objects.push(o);
        }),
        ("the contents of a PowerClip", |doc, ids| doc.find_mut(ids[16]).unwrap().apply_transform(Affine::translate((470.0, 5.0)))),
        ("a master layer", |doc, ids| doc.find_mut(ids[18]).unwrap().apply_transform(Affine::translate((500.0, -350.0)))),
        ("a hidden object shown", |doc, ids| doc.find_mut(ids[17]).unwrap().visible = true),
    ];
    let mut before = seen(&mut h);
    for (what, change) in changes {
        let d = h.state_mut().doc_mut().unwrap();
        let undoable = what != "a hidden object shown";
        if undoable {
            d.modify(what, |doc, _| change(doc, &ids));
        } else {
            // as the Objects docker does it
            change(&mut d.doc, &ids);
            d.cache.key = 0;
        }
        h.step();
        let after = seen(&mut h);
        assert!(after != before, "{what} doesn't show");
        assert!(after == afresh(&mut h), "{what}: the drawing isn't the one drawn afresh");
        if undoable {
            for (cmd, want) in [(Cmd::Undo, &before), (Cmd::Redo, &after)] {
                h.state_mut().run(cmd);
                h.step();
                h.step();
                assert!(seen(&mut h) == *want, "{what}: undone or done again, it shows something else");
            }
        }
        before = after;
    }
    save(&mut h, "174_all_changes");
}

// ---- the pointer (#193) ----

/// The pointer the last frame asks for, and whether a picture of AnyVector's own goes with it.
fn pointer(h: &Harness<'_, AnyVectorApp>) -> (egui::CursorIcon, bool) {
    let out = &h.output().platform_output;
    (out.cursor_icon, out.cursor_image.is_some())
}

/// Every tool has a pointer over the page and over the gray around it, and where Windows would show
/// the colors under it turned around, the crosshair and the text beam, it is AnyVector's own picture. The
/// picture goes when the pointer leaves for a menu, and fields have theirs.
#[test]
fn every_tool_shows_its_pointer() {
    use crate::tools::ToolId;
    use egui::CursorIcon;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    let mut h = smooth_harness();
    h.state_mut().settings.crosshair_cursor = false;
    small_drawing(&mut h);
    let places = [to_screen(&h, 560.0, 60.0), to_screen(&h, -40.0, 300.0)];
    assert!(places.iter().all(|p| h.state().doc().unwrap().canvas_rect.contains(*p)));
    let menu = h.get_by_label("File").rect().center();
    let mut icons = std::collections::HashMap::new();
    for t in crate::tools::TOOLS {
        h.state_mut().set_tool(t.id);
        for at in places {
            move_to(&mut h, at);
            h.step();
            h.step();
            let (icon, own) = pointer(&h);
            assert_eq!(icon, crate::canvas::cursor_for(h.state(), at), "{:?}", t.id);
            assert_ne!(format!("{icon:?}"), "None", "{:?} hides the pointer", t.id);
            assert_eq!(own, matches!(icon, CursorIcon::Crosshair | CursorIcon::Text), "{:?}: {icon:?}", t.id);
            icons.insert(t.id, icon);
        }
        move_to(&mut h, menu);
        h.step();
        h.step();
        assert!(!pointer(&h).1, "{:?}: the picture stays over the menu bar", t.id);
    }
    for (tool, icon) in [(ToolId::Pick, CursorIcon::Default), (ToolId::Rectangle, CursorIcon::Crosshair), (ToolId::Bezier, CursorIcon::Crosshair), (ToolId::Text, CursorIcon::Text), (ToolId::Pan, CursorIcon::Grab), (ToolId::Zoom, CursorIcon::ZoomIn)] {
        assert_eq!(icons[&tool], icon, "{tool:?}");
    }
    assert!(icons.values().filter(|i| **i == CursorIcon::Crosshair).count() > 25, "most drawing tools have the crosshair");
    // the text beam of a field
    h.state_mut().set_tool(ToolId::Pick);
    let field = h.root().children_recursive().find(|n| n.accesskit_node().is_text_input()).expect("a text field").rect();
    move_to(&mut h, field.center());
    h.step();
    h.step();
    assert_eq!(pointer(&h), (CursorIcon::Text, true));
}

/// The crosshair and the text beam at 100, 125, 150, 200 and 300 %, over white, a middle gray and the dark desktop;
/// at the right, what Windows' own crosshair leaves on the gray.
#[test]
#[ignore]
fn visual_pointer_pictures() {
    let picture = |icon: egui::CursorIcon, scale: f32| {
        let ctx = egui::Context::default();
        ctx.add_plugin(crate::pointer::Pointers::default());
        let mut input = egui::RawInput::default();
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
        let mut out = ctx.run_ui(input, |ui| ui.ctx().set_cursor_icon(icon));
        out.textures_delta.clear();
        out.platform_output.cursor_image.expect("a picture")
    };
    let mut sheet = image::RgbaImage::new(760, 240);
    for (row, gray) in [255u8, 128, 0x26].into_iter().enumerate() {
        for y in 0..80 {
            for x in 0..760 {
                sheet.put_pixel(x, row as u32 * 80 + y, image::Rgba([gray, gray, gray, 255]));
            }
        }
        let mut x0 = 5;
        for scale in [1.0, 1.25, 1.5, 2.0, 3.0] {
            for icon in [egui::CursorIcon::Crosshair, egui::CursorIcon::Text] {
                let p = picture(icon, scale);
                let [w, h] = p.size.map(u32::from);
                for (i, c) in p.rgba.chunks_exact(4).enumerate().filter(|(_, c)| c[3] == 255) {
                    let (x, y) = (i as u32 % w, i as u32 / w);
                    sheet.put_pixel(x0 + x, row as u32 * 80 + 4 + y, image::Rgba([c[0], c[1], c[2], 255]));
                    assert!(y < h);
                }
                x0 += w + 14;
            }
        }
        for k in 0..23 {
            for (x, y) in [(700 + k, 15), (711, 4 + k)] {
                sheet.put_pixel(x, row as u32 * 80 + y, image::Rgba([255 - gray, 255 - gray, 255 - gray, 255]));
            }
        }
    }
    sheet.save(out_dir().join("193_pointers.png")).unwrap();
}

// ---- older hardware (#168) ----

/// Options ▸ Global ▸ General: "Use hardware acceleration" turned off draws the window without the graphics card from
/// the next start on. The adapters are this PC's own.
#[test]
#[ignore]
fn visual_hardware_acceleration() {
    use crate::renderer::{ways, Way};
    use eframe::egui_wgpu::wgpu::{Adapter, DeviceType};
    use egui_kittest::kittest::Queryable;
    let mut adapters: Vec<Adapter> = vec![];
    let mut h = Harness::builder().with_accessibility_check(false).with_size(egui::vec2(1280.0, 800.0)).wgpu_setup(test_wgpu()).build_eframe(|cc| {
        adapters = cc.wgpu_render_state.as_ref().expect("wgpu draws the tests").available_adapters.clone();
        let mut app = AnyVectorApp::new(cc);
        app.splash = None;
        app.pending.clear();
        app
    });
    let kind = |way: Way| way.selector(Default::default())(&adapters, None).map(|a| a.get_info().device_type);
    let software = adapters.iter().any(|a| a.get_info().device_type == DeviceType::Cpu);
    let card = adapters.iter().any(|a| a.get_info().device_type != DeviceType::Cpu);
    eprintln!("card: {:?}, software: {:?}", kind(Way::Card), kind(Way::Software));
    assert_eq!(kind(Way::Software).is_ok_and(|k| k == DeviceType::Cpu), software);
    assert_eq!(kind(Way::Card).is_ok_and(|k| k != DeviceType::Cpu), card);
    if cfg!(windows) {
        assert!(software, "Windows always has a software adapter");
    }
    assert_eq!(h.state().has_software_gpu, software);

    assert!(crate::settings::Settings::default().hardware_accel);
    h.state_mut().settings.hardware_accel = true;
    h.state_mut().open_options(crate::commands::OptionsPage::Global, Some("General"));
    settle(&mut h);
    let gpu = h.state().gpu.clone();
    assert!(h.query_by_label_contains(&gpu).is_some(), "the adapter in use: {gpu}");
    save(&mut h, "168_hardware_acceleration");
    // the graphics card, on a computer with two
    use crate::settings::GraphicsCard;
    let kinds: Vec<_> = adapters.iter().map(|a| a.get_info().device_type).collect();
    eprintln!("adapters: {:?}", adapters.iter().map(|a| (a.get_info().name, a.get_info().device_type)).collect::<Vec<_>>());
    assert_eq!(h.state().has_two_gpus, kinds.contains(&DeviceType::DiscreteGpu) && kinds.contains(&DeviceType::IntegratedGpu));
    if h.state().has_two_gpus {
        for (card, kind) in [(GraphicsCard::Integrated, DeviceType::IntegratedGpu), (GraphicsCard::Dedicated, DeviceType::DiscreteGpu)] {
            assert!(Way::Card.selector(card)(&adapters, None).is_ok_and(|a| a.get_info().device_type == kind), "{card:?}");
        }
    }
    for two in [false, true] {
        h.state_mut().has_two_gpus = two;
        h.step();
        h.get_all_by_value("Automatic").next().unwrap().click();
        settle(&mut h);
        assert_eq!(h.query_by_label("Integrated").is_some(), two);
    }
    h.get_by_label("Integrated").click();
    settle(&mut h);
    assert_eq!(h.state().settings.graphics_card, GraphicsCard::Integrated);
    save(&mut h, "200_graphics_card");
    // what it draws with
    h.get_by_value("Automatic").click();
    settle(&mut h);
    h.get_by_label("OpenGL").click();
    settle(&mut h);
    assert_eq!(h.state().settings.draw_with, crate::settings::DrawWith::OpenGl);
    save(&mut h, "drawing_method");
    // a system without a software adapter leaves nothing to choose
    h.state_mut().has_software_gpu = false;
    h.step();
    h.get_by_label("Use hardware acceleration").click();
    settle(&mut h);
    assert!(h.state().settings.hardware_accel);
    h.state_mut().has_software_gpu = true;
    h.step();
    h.get_by_label("Use hardware acceleration").click();
    settle(&mut h);
    assert!(!h.state().settings.hardware_accel);
    assert_eq!(ways(None, h.state().settings.hardware_accel, Default::default())[0], Way::Software);
    // it can always be turned on again
    h.state_mut().has_software_gpu = false;
    h.step();
    h.get_by_label("Use hardware acceleration").click();
    settle(&mut h);
    assert!(h.state().settings.hardware_accel);
}

/// Files open one after the other, read on a thread: the window goes on drawing, after a moment it says which file is
/// being opened, and Cancel gives them up.
#[test]
#[ignore]
fn visual_files_open_on_a_thread() {
    use egui_kittest::kittest::Queryable;
    use std::sync::atomic::Ordering;
    let mut h = smooth_harness();
    h.state_mut().docs.clear();
    h.state_mut().active = None;
    h.state_mut().home_open = true;
    // a large drawing, two small ones, a damaged one and two PDFs
    let large = temp_file("open_on_a_thread", "Large drawing.cdr");
    let file = |name: &str| large.with_file_name(name);
    let mut d = crate::docview::DocView::new(vector_core::Document::default(), "Large".into(), 1);
    let objs = heavy_objects(&mut d, 3000);
    d.doc.pages[0].layers.last_mut().unwrap().objects.extend(objs);
    vector_io::cdr::save(&d.doc, &large, &Default::default()).unwrap();
    for name in ["One.svg", "Two.svg"] {
        std::fs::write(file(name), "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100\" height=\"50\"><rect width=\"80\" height=\"40\" fill=\"red\"/></svg>").unwrap();
    }
    std::fs::write(file("Damaged.cdr"), b"nothing of a drawing").unwrap();
    for name in ["A.pdf", "B.pdf"] {
        std::fs::rename(two_page_pdf(name), file(name)).unwrap();
    }
    let titles = |h: &Harness<'_, AnyVectorApp>| h.state().docs.iter().map(|d| d.title.clone()).collect::<Vec<_>>();
    let note = |h: &Harness<'_, AnyVectorApp>, name: &str| h.query_by_label(&format!("Opening {name}...")).is_some();

    // the note comes after a moment, the window lives, and a click on Cancel stops it all
    let hold = h.state().dialogs.opening.hold.clone();
    hold.store(true, Ordering::Relaxed);
    h.state_mut().open_later(&large);
    h.state_mut().open_later(&file("One.svg"));
    h.step();
    h.step();
    assert!(!note(&h, "Large drawing.cdr"), "nothing to see for a file that is quickly open");
    assert!(h.state().dialogs.any_modal_open(), "the rest of the window waits");
    std::thread::sleep(Duration::from_millis(320));
    h.step();
    assert!(next_frame(&h) <= Duration::from_millis(100), "it goes on drawing");
    std::thread::sleep(Duration::from_millis(600));
    settle(&mut h);
    assert!(note(&h, "Large drawing.cdr"));
    save(&mut h, "168_opening");
    click_label(&mut h, "Cancel");
    settle(&mut h);
    assert!(!note(&h, "Large drawing.cdr") && !h.state().dialogs.any_modal_open());
    hold.store(false, Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(50));
    settle(&mut h);
    assert!(h.state().docs.is_empty(), "neither this file nor the next one opened");

    // open, but not drawn yet: its empty page, and the note stays
    h.state_mut().open_later(&large);
    hold.store(true, Ordering::Relaxed);
    h.step();
    h.step();
    std::thread::sleep(Duration::from_millis(320));
    let t = Instant::now();
    while h.state().docs.is_empty() {
        assert!(t.elapsed() < Duration::from_secs(30));
        // lets go of the thread that reads, not of the one that draws, which starts in the next frame
        hold.store(false, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(50));
        hold.store(true, Ordering::Relaxed);
        h.step();
    }
    std::thread::sleep(Duration::from_millis(600));
    settle(&mut h);
    assert_eq!(titles(&h), ["Large drawing.cdr"]);
    assert_eq!(h.state().doc().unwrap().path.as_deref(), Some(large.as_path()));
    assert_eq!(h.state().settings.recent_files.first(), Some(&large));
    let c = &h.state().doc().unwrap().cache;
    assert!(c.opened && c.job.is_some() && c.tex.is_none());
    assert!(note(&h, "Large drawing.cdr"));
    save(&mut h, "168_opened");
    hold.store(false, Ordering::Relaxed);
    wait_opened(&mut h);
    settle(&mut h);
    let d = h.state().doc().unwrap();
    assert!(exact(d) && d.cache.tex.is_some() && !d.cache.opened);
    save(&mut h, "168_drawn");
    let shown = shot(&mut h);
    h.state_mut().doc_mut().unwrap().cache.key = 0;
    h.step();
    assert!(shot(&mut h) == shown, "the picture drawn on the window's thread is the same");

    // for real: the window draws frames all the time
    h.state_mut().docs.clear();
    h.state_mut().active = None;
    h.step();
    h.state_mut().open_later(&large);
    let (t, mut frames) = (Instant::now(), Frames(vec![]));
    while h.state().dialogs.opening.busy() {
        timed(&mut h, &mut frames);
        std::thread::sleep(next_frame(&h).min(Duration::from_millis(16)));
    }
    frames.say(&format!("opened in {:?}", t.elapsed()));
    let picture = h.state().doc().unwrap().cache.made.unwrap().cost;
    let longest = *frames.0.iter().max().unwrap();
    assert!(longest < picture, "a frame took {longest:?}, the picture {picture:?}");

    // several files: in their order; one that is open already comes to the front
    for name in ["One.svg", "Large drawing.cdr", "Two.svg", "Large drawing.cdr"] {
        h.state_mut().open_later(&file(name));
    }
    wait_opened(&mut h);
    assert_eq!(titles(&h), ["Large drawing.cdr", "One.cdr", "Two.cdr"]);
    assert_eq!(h.state().active, Some(0));

    // what there is to say or ask about a file comes before the next one
    for name in ["Damaged.cdr", "A.pdf", "B.pdf", "Two.svg"] {
        h.state_mut().open_later(&file(name));
    }
    let until = |h: &mut Harness<'_, AnyVectorApp>, there: fn(&crate::dialogs::Dialogs) -> bool| {
        let t = Instant::now();
        while !there(&h.state().dialogs) {
            assert!(t.elapsed() < Duration::from_secs(30));
            std::thread::sleep(Duration::from_millis(2));
            h.step();
        }
        settle(h);
    };
    until(&mut h, |d| d.message_box.is_some());
    assert!(h.state().dialogs.message_box.as_ref().unwrap().1.contains("Damaged.cdr was not written by"));
    assert_eq!(h.state().docs.len(), 3);
    h.state_mut().message = None;
    live(&mut h, 3.0);
    assert_eq!(live(&mut h, 20.0), 0, "frames while the message is there");
    click_label(&mut h, "OK");
    for (n, name) in ["A.pdf", "B.pdf"].into_iter().enumerate() {
        until(&mut h, |d| d.pdf_import.is_some());
        assert_eq!(h.state().dialogs.pdf_import.as_ref().unwrap().path, file(name));
        assert_eq!(h.state().docs.len(), 3 + n);
        click_label(&mut h, "OK");
    }
    wait_opened(&mut h);
    assert_eq!(titles(&h)[3..], ["A.cdr", "B.cdr", "Two.cdr"]);

    // a reader that fails is a damaged file, not the end of the program
    let ctx = h.ctx.clone();
    h.state_mut().dialogs.opening.read(&ctx, file("Fails.svg"), || panic!("a bug in the reader"));
    until(&mut h, |d| d.message_box.is_some());
    assert!(h.state().dialogs.message_box.as_ref().unwrap().1.contains("the file is damaged"));
    click_label(&mut h, "OK");

    // several files dropped on the empty window: the first opens, the others go into it
    h.state_mut().docs.clear();
    h.state_mut().active = None;
    for name in ["One.svg", "Two.svg"] {
        h.input_mut().dropped_files.push(std::sync::Arc::new(DroppedPath(file(name))));
    }
    h.step();
    assert!(next_frame(&h).is_zero(), "their turn comes without the mouse moving");
    wait_opened(&mut h);
    assert_eq!(titles(&h), ["One.cdr"]);
    assert_eq!(h.state().doc().unwrap().page_ref().all_objects().count(), 2);

    // a recorded script: what comes after an Open waits for it, and is done to the drawing it opens
    let mut script = crate::scripting::Recorder::new(false);
    for c in [Cmd::OpenRecent(0), Cmd::SelectAll, Cmd::Delete] {
        script.record(&c);
    }
    let objects = |h: &Harness<'_, AnyVectorApp>| h.state().docs.iter().map(|d| d.page_ref().all_objects().count()).collect::<Vec<_>>();
    h.state_mut().settings.recent_files = vec![file("Two.svg")];
    hold.store(true, Ordering::Relaxed);
    crate::scripting::run_script(h.state_mut(), &script.script()).unwrap();
    h.step();
    h.step();
    std::thread::sleep(Duration::from_millis(320));
    settle(&mut h);
    click_label(&mut h, "Cancel");
    settle(&mut h);
    assert_eq!(objects(&h), [2], "Cancel gives up the rest of the script too");
    crate::scripting::run_script(h.state_mut(), &script.script()).unwrap();
    settle(&mut h);
    assert_eq!(objects(&h), [2], "nothing is done to the drawing that was open");
    hold.store(false, Ordering::Relaxed);
    wait_opened(&mut h);
    settle(&mut h);
    assert_eq!(objects(&h), [2, 0]);

    // a file given at the start is read behind the splash
    h.state_mut().docs.clear();
    h.state_mut().active = None;
    h.state_mut().splash = Some(crate::splash::Splash::new(false));
    h.state_mut().open_later(&file("Two.svg"));
    let t = Instant::now();
    while h.state().docs.is_empty() {
        assert!(h.state().splash.is_some() && t.elapsed() < Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(2));
        h.step();
    }
    assert_eq!(titles(&h), ["Two.cdr"]);
    wait_opened(&mut h);
    assert!(h.state().splash.is_none() && h.state().doc().unwrap().cache.tex.is_some());
    // the messages go by the clock on the wall
    h.state_mut().message = None;
    live(&mut h, 3.0);
    assert_eq!(live(&mut h, 20.0), 0, "frames once the file is open");
}

// ---- consecutive large edits, delayed dimming, page prefetch & final-image timings ----

/// Consecutive large edits while drawing is slow: the in-flight job is not canceled by newer
/// edits, the screen advances through an intermediate state (including undo in between), and
/// finishes at the exact image of the final state. A zoom or page change cancels a pending edit.
#[test]
fn consecutive_large_edits_advance_and_reach_final_state() {
    use std::sync::atomic::Ordering;
    let mut h = smooth_window(egui::vec2(640.0, 480.0));
    let ids = small_drawing(&mut h);
    h.state_mut().doc_mut().unwrap().selection = ids.clone();
    h.step();

    let nudge_all = |h: &mut Harness<'_, AnyVectorApp>, dx: f64| {
        let sel = h.state().doc().unwrap().selection.clone();
        h.state_mut().doc_mut().unwrap().modify("Nudge", |doc, _| doc.transform_objects(&sel, Affine::translate((dx, 0.0))));
        h.step();
    };

    // Three consecutive edits arrive while the worker is held: the first job stays running.
    // (Retry once if a parallel test bumped the global font list version mid-sequence.)
    let mut first_rev = 0;
    for attempt in 0..3 {
        let fv = vector_core::text::fonts_version();
        slow_picture(h.state_mut().doc_mut().unwrap(), true);
        nudge_all(&mut h, 15.0);
        assert!(crate::picture::is_edit_pending(h.state().doc().unwrap()), "edit 1 queued on worker");
        first_rev = h.state().doc().unwrap().history.revision;
        nudge_all(&mut h, 15.0);
        nudge_all(&mut h, 15.0);
        if vector_core::text::fonts_version() != fv && attempt < 2 {
            h.state_mut().doc_mut().unwrap().cache.hold.store(false, Ordering::Relaxed);
            wait_until(&mut h, |a| a.doc().unwrap().cache.job.is_none());
            continue;
        }
        assert!(crate::picture::is_edit_pending(h.state().doc().unwrap()), "first job was not canceled by newer edits");
        break;
    }
    let held_key = h.state().doc().unwrap().cache.key;
    assert_ne!(held_key, 0);

    // Release the worker until edit 1 finishes and advances the screen to an intermediate state.
    h.state_mut().doc_mut().unwrap().cache.hold.store(false, Ordering::Relaxed);
    let t = Instant::now();
    let mut advanced = false;
    while t.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(2));
        h.step();
        let d = h.state().doc().unwrap();
        if d.cache.key != held_key {
            advanced = true;
            break;
        }
    }
    assert!(advanced, "screen advanced to intermediate edit picture");
    assert!(h.state().doc().unwrap().cache.state.as_ref().is_some_and(|(r, _)| *r >= first_rev));

    // Wait for the sequence to settle, then start another slow edit and Undo while it is still
    // pending; verify it finishes at the exact image of the undone state.
    wait_until(&mut h, |a| {
        let d = a.doc().unwrap();
        d.cache.job.is_none() && d.cache.edit_since.is_none()
    });
    slow_picture(h.state_mut().doc_mut().unwrap(), true);
    nudge_all(&mut h, 15.0);
    assert!(crate::picture::is_edit_pending(h.state().doc().unwrap()), "edit before undo queued on worker");
    h.state_mut().run(Cmd::Undo);
    h.step();
    assert!(crate::picture::is_edit_pending(h.state().doc().unwrap()), "latest state queued on worker");
    h.state_mut().doc_mut().unwrap().cache.hold.store(false, Ordering::Relaxed);
    wait_until(&mut h, |a| {
        let d = a.doc().unwrap();
        d.cache.job.is_none() && d.cache.edit_since.is_none()
    });
    live(&mut h, 1.0);
    let final_shot = shot(&mut h);
    h.state_mut().doc_mut().unwrap().cache.key = 0;
    h.step();
    live(&mut h, 1.0);
    assert!(final_shot == shot(&mut h), "final image after consecutive edits + undo matches fresh draw");

    // Zoom while an edit is pending cancels the edit job immediately.
    slow_picture(h.state_mut().doc_mut().unwrap(), true);
    nudge_all(&mut h, 20.0);
    assert!(crate::picture::is_edit_pending(h.state().doc().unwrap()));
    h.state_mut().run(Cmd::ZoomIn);
    h.step();
    assert!(!crate::picture::is_edit_pending(h.state().doc().unwrap()), "zoom cancels pending edit");
    assert!(exact(h.state().doc().unwrap()));

    // Page change cancels a pending edit too.
    {
        let d = h.state_mut().doc_mut().unwrap();
        let (w, hh) = (d.doc.pages[0].width, d.doc.pages[0].height);
        d.doc.add_page(1, w, hh);
        slow_picture(d, true);
    }
    nudge_all(&mut h, 10.0);
    assert!(crate::picture::is_edit_pending(h.state().doc().unwrap()));
    h.state_mut().run(Cmd::NextPage);
    h.step();
    assert!(!crate::picture::is_edit_pending(h.state().doc().unwrap()), "page switch cancels pending edit");
    assert_eq!(h.state().doc().unwrap().page, 1);
    h.state_mut().doc_mut().unwrap().cache.hold.store(false, Ordering::Relaxed);
}

/// Delayed dimming on slow edits: short waits (< 100 ms) do not dim (no flicker), long waits
/// schedule a repaint and dim once, consecutive edits do not alternate normal/dimmed, and idle
/// windows draw no continuous frames after finishing.
#[test]
fn edit_dimming_waits_for_delay_and_stays_steady() {
    use std::sync::atomic::Ordering;
    let mut h = smooth_window(egui::vec2(640.0, 480.0));
    let ids = small_drawing(&mut h);
    h.state_mut().doc_mut().unwrap().selection = ids.clone();
    h.step();

    slow_picture(h.state_mut().doc_mut().unwrap(), true);
    h.state_mut().doc_mut().unwrap().modify("Color", |doc, sel| {
        for id in sel.iter() {
            if let Some(o) = doc.find_mut(*id) {
                o.style.fill = Fill::Solid(Color::rgb(20, 120, 220));
            }
        }
    });
    h.step();
    let d = h.state().doc().unwrap();
    assert!(crate::picture::is_edit_pending(d));
    assert!(!crate::picture::should_ghost_edit(d), "short wait must not dim immediately");
    assert!(next_frame(&h) <= crate::picture::EDIT_FADE_DELAY, "repaint scheduled for fade-in");

    // Simulate > 100 ms elapsed: dimming activates and stays steady across a consecutive edit.
    h.state_mut().doc_mut().unwrap().cache.edit_since = Some(Instant::now() - Duration::from_millis(130));
    h.step();
    assert!(crate::picture::should_ghost_edit(h.state().doc().unwrap()), "long wait dims stale picture");

    // A second edit arrives while dimmed: dimming must remain steady (no toggle back to normal).
    h.state_mut().doc_mut().unwrap().modify("Color 2", |doc, sel| {
        for id in sel.iter() {
            if let Some(o) = doc.find_mut(*id) {
                o.style.fill = Fill::Solid(Color::rgb(220, 120, 20));
            }
        }
    });
    h.step();
    assert!(crate::picture::should_ghost_edit(h.state().doc().unwrap()), "stays dimmed across consecutive edits");

    // Let all edits finish: dimming clears and the idle window draws 0 frames.
    h.state_mut().doc_mut().unwrap().cache.hold.store(false, Ordering::Relaxed);
    wait_until(&mut h, |a| {
        let d = a.doc().unwrap();
        d.cache.job.is_none() && d.cache.edit_since.is_none()
    });
    assert!(!crate::picture::should_ghost_edit(h.state().doc().unwrap()));
    h.state_mut().message = None;
    live(&mut h, 2.0);
    assert_eq!(live(&mut h, 10.0), 0, "no continuous frames once idle");
}

/// Measures final-image time (edit → exact picture on screen) for 300 and 3000 objects, plus
/// paused page switches and neighbor-prefetch memory/CPU cost. Run in `--release -- --ignored --nocapture`.
#[test]
#[ignore]
fn bench_perf_details() {
    let n = std::env::var("ANYVECTOR_BENCH_OBJECTS").ok().and_then(|v| v.parse().ok()).unwrap_or(3000usize);
    let mut h = smooth_harness();
    {
        let d = h.state_mut().doc_mut().unwrap();
        let objs = heavy_objects(d, n);
        d.add_objects("Drawing", objs);
        d.selection.clear();
    }
    (0..8).for_each(|_| h.step());
    let ids: Vec<_> = h.state().doc().unwrap().doc.pages[0].layers[0].objects.iter().map(|o| o.id).collect();
    let tenth: Vec<_> = ids.iter().copied().step_by(10).collect();

    for (mode_name, interruptible) in [("sync (PR 201 style)", false), ("async (current)", true)] {
        h.state_mut().settings.interruptible_refresh = interruptible;
        eprintln!("--- {mode_name} ---");
        for (name, some) in [("300 of 3000", &tenth), ("all 3000", &ids)] {
            for (what, act) in [
                ("recolor", Box::new(|h: &mut Harness<'_, AnyVectorApp>, sel: &[vector_core::ObjId]| {
                    h.state_mut().doc_mut().unwrap().modify("Fill", |doc, _| {
                        for id in sel {
                            if let Some(o) = doc.find_mut(*id) {
                                o.style.fill = Fill::Solid(Color::rgb(180, 70, 50));
                            }
                        }
                    });
                }) as Box<dyn Fn(&mut Harness<'_, AnyVectorApp>, &[vector_core::ObjId])>),
                ("duplicate", Box::new(|h: &mut Harness<'_, AnyVectorApp>, sel: &[vector_core::ObjId]| {
                    h.state_mut().doc_mut().unwrap().selection = sel.to_vec();
                    h.state_mut().run(Cmd::Duplicate);
                })),
            ] {
                let t = Instant::now();
                act(&mut h, some);
                h.step();
                let frame_ms = t.elapsed().as_secs_f64() * 1000.0;
                while h.state().doc().unwrap().cache.job.is_some() {
                    std::thread::sleep(Duration::from_millis(5));
                    h.step();
                }
                let final_ms = t.elapsed().as_secs_f64() * 1000.0;
                eprintln!("  {name:<12} {what:<10}: frame {frame_ms:>6.1} ms, final image {final_ms:>6.1} ms");
                h.state_mut().run(Cmd::Undo);
                h.step();
                while h.state().doc().unwrap().cache.job.is_some() {
                    std::thread::sleep(Duration::from_millis(5));
                    h.step();
                }
            }
        }
    }

    // 20 pages: paused page turns (where neighbor prefetch has finished) + memory/CPU cost
    h.state_mut().settings.interruptible_refresh = true;
    {
        let d = h.state_mut().doc_mut().unwrap();
        d.selection.clear();
        d.modify("Pages", |doc, _| {
            let (w, hh) = (doc.pages[0].width, doc.pages[0].height);
            for _ in 0..19 {
                let at = doc.pages.len();
                doc.add_page(at, w, hh);
            }
        });
        for page in 1..20 {
            d.page = page;
            let objs = heavy_objects(d, n / 4);
            d.doc.pages[page].layers[0].objects = objs;
        }
        d.after_change();
        d.page = 0;
    }
    (0..4).for_each(|_| h.step());
    let mut paused = Frames(vec![]);
    let mut prefetch_costs = vec![];
    let mut ready_bytes = 0usize;
    for k in 1..=5 {
        // Simulate a user pausing briefly on the page so the deferred neighbor prefetch runs and finishes
        std::thread::sleep(Duration::from_millis(130));
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            h.step();
            let d = h.state().doc().unwrap();
            if !d.cache.prefetch_deferred && d.cache.neighbor_job.is_none() && !d.cache.neighbor_ready.is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let d = h.state().doc().unwrap();
        ready_bytes = ready_bytes.max(d.cache.neighbor_ready.iter().map(|r| r.image.pixels.len() * 4).sum());
        for r in &d.cache.neighbor_ready {
            prefetch_costs.push(r.made.cost.as_secs_f64() * 1000.0);
        }
        let t = Instant::now();
        h.state_mut().doc_mut().unwrap().page = k;
        h.step();
        paused.0.push(t.elapsed());
    }
    paused.say("20 pages: next page (with pause)");
    let avg_prefetch = if prefetch_costs.is_empty() { 0.0 } else { prefetch_costs.iter().sum::<f64>() / prefetch_costs.len() as f64 };
    eprintln!("  neighbor prefetch cache peak: {:.1} MB, avg background draw: {:.1} ms", ready_bytes as f64 / (1024.0 * 1024.0), avg_prefetch);
}

/// A test renderer with these options (`HarnessBuilder::wgpu_setup` has its own, whatever `with_render_options` says).
fn drawn_with(setup: eframe::egui_wgpu::WgpuSetup, options: eframe::egui_wgpu::RendererOptions) -> egui_kittest::wgpu::WgpuTestRenderer {
    egui_kittest::wgpu::WgpuTestRenderer::from_render_state(egui_kittest::wgpu::create_render_state(setup, options))
}

/// Windows' software adapter draws the window without a sampler (`renderer::quicken_software`): the same picture, also of
/// scaled, repeated and unfiltered textures.
#[cfg(windows)]
#[test]
fn the_software_adapter_draws_the_same_without_the_sampler() {
    use eframe::egui_wgpu::{RendererOptions, WgpuSetup};
    use egui::{TextureOptions, TextureWrapMode};
    let picture = |without_sampler: bool| {
        let mut setup = test_wgpu();
        if let WgpuSetup::CreateNew(s) = &mut setup {
            s.native_adapter_selector = Some(crate::renderer::Way::Software.selector(Default::default()));
        }
        let options = RendererOptions { without_sampler, ..Default::default() };
        let mut texture = vec![];
        let mut h = Harness::builder().with_accessibility_check(false).with_size(egui::vec2(420.0, 300.0)).renderer(drawn_with(setup, options)).build_ui(move |ui| {
            if texture.is_empty() {
                let pixels = (0..64 * 48).flat_map(|i| [(i * 7 % 256) as u8, (i * 31 % 256) as u8, (i / 13 % 256) as u8]).collect::<Vec<_>>();
                let image = egui::ColorImage::from_rgb([64, 48], &pixels);
                let of = |o: TextureOptions, wrap_mode| TextureOptions { wrap_mode, ..o };
                texture = [
                    TextureOptions::LINEAR,
                    TextureOptions::NEAREST,
                    of(TextureOptions::LINEAR, TextureWrapMode::Repeat),
                    of(TextureOptions::LINEAR, TextureWrapMode::MirroredRepeat),
                ]
                .into_iter()
                .map(|o| ui.ctx().load_texture("t", image.clone(), o))
                .collect();
            }
            ui.heading("AnyVector 0123");
            let _ = ui.button("Rectangle");
            let p = ui.painter();
            p.circle(egui::pos2(380.0, 30.0), 20.0, egui::Color32::from_rgba_unmultiplied(200, 40, 40, 120), (1.5, egui::Color32::BLACK));
            for (i, t) in texture.iter().enumerate() {
                let x = 8.0 + 100.0 * i as f32;
                let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
                // in its own size, scaled, and beyond its borders
                p.image(t.id(), egui::Rect::from_min_size(egui::pos2(x, 70.0), egui::vec2(64.0, 48.0)), uv, egui::Color32::WHITE);
                p.image(t.id(), egui::Rect::from_min_size(egui::pos2(x, 125.0), egui::vec2(91.3, 71.7)), uv, egui::Color32::WHITE);
                p.image(t.id(), egui::Rect::from_min_size(egui::pos2(x, 205.0), egui::vec2(90.0, 80.0)), uv.expand(0.8), egui::Color32::LIGHT_YELLOW);
            }
        });
        h.step();
        h.step();
        h.render().expect("render")
    };
    let (with, without) = (picture(false), picture(true));
    let far = with.as_raw().iter().zip(without.as_raw()).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    assert!(with.pixels().collect::<std::collections::HashSet<_>>().len() > 1000, "something is drawn");
    eprintln!("at most {far} of 255 apart");
    assert!(far <= 3, "{far} of 255");
}

/// How often the pixels of the window are painted for one picture: the area of all triangles, in windows.
fn overdraw(h: &Harness<'_, AnyVectorApp>, size: egui::Vec2) -> f32 {
    let mut area = 0.0;
    for p in h.ctx.tessellate(h.output().shapes.clone(), 1.0) {
        let egui::epaint::Primitive::Mesh(m) = p.primitive else { continue };
        let clip = p.clip_rect.intersect(egui::Rect::from_min_size(egui::Pos2::ZERO, size));
        for t in m.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| clip.clamp(m.vertices[t[i] as usize].pos));
            area += ((b - a).x * (c - a).y - (b - a).y * (c - a).x).abs() / 2.0;
        }
    }
    area / size.x / size.y
}

/// What a picture of the main window costs without the graphics card (WARP, lavapipe), next to the graphics card, drawn
/// as the released program does. Reading the picture back counts in all.
#[test]
#[ignore]
fn bench_software_adapter() {
    use crate::renderer::Way;
    let size = egui::vec2(1920.0, 1051.0);
    for (way, without_sampler) in [(Way::Card, false), (Way::Software, false), (Way::Software, true)] {
        let mut setup = test_wgpu();
        if let eframe::egui_wgpu::WgpuSetup::CreateNew(s) = &mut setup {
            s.native_adapter_selector = Some(way.selector(Default::default()));
            // (a debug program's shaders aren't optimized)
            s.instance_descriptor.flags = eframe::egui_wgpu::wgpu::InstanceFlags::empty();
        }
        let options = eframe::egui_wgpu::RendererOptions { without_sampler, ..Default::default() };
        let mut h = Harness::builder().with_accessibility_check(false).with_size(size).renderer(drawn_with(setup, options)).build_eframe(|cc| {
            let mut app = AnyVectorApp::new(cc);
            app.splash = None;
            app.pending.clear();
            app
        });
        settle(&mut h);
        for state in ["start", "drawing"] {
            if state == "drawing" {
                if h.state().doc().is_none() {
                    h.state_mut().new_default_document();
                    h.state_mut().dialogs.new_doc = None;
                    settle(&mut h);
                }
                let d = h.state_mut().doc_mut().unwrap();
                let objs = heavy_objects(d, 300);
                d.add_objects("Drawing", objs);
                d.selection.clear();
                settle(&mut h);
            }
            let mut ms: Vec<(f64, f64)> = (0..15)
                .map(|i| {
                    h.hover_at(egui::pos2(500.0 + i as f32 * 7.0, 400.0));
                    let t = Instant::now();
                    h.step();
                    let ui = t.elapsed().as_secs_f64() * 1000.0;
                    let t = Instant::now();
                    h.render().expect("render");
                    (ui, t.elapsed().as_secs_f64() * 1000.0)
                })
                .collect();
            ms.sort_by(|a, b| a.1.total_cmp(&b.1));
            eprintln!("{way:?}, without the sampler {without_sampler}, {state}: ui {:.1} ms, picture {:.1} ms (median), painted {:.1} times", ms[7].0, ms[7].1, overdraw(&h, size));
        }
    }
}
