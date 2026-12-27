//! The outlines of objects that are being moved, scaled, turned or skewed, drawn at the pointer in every
//! frame of the drag.
//!
//! The objects don't change until they are dropped, so their outlines are found out once and then only
//! put where the pointer has them. Thousands of outlines are more than a computer draws in a frame
//! (#200), so of that many the smallest are drawn as their frames, and those too small to tell apart not
//! at all: what is large enough to look at stays exact.

use crate::docview::DocView;
use egui::{Color32, Painter, Pos2, Shape, Stroke};
use kurbo::{Affine, CubicBez, Point, Rect, Shape as _};
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use vector_core::geom;
use vector_core::object::{ObjId, ObjKind};
use vector_core::path::NodePath;
use vector_core::{Document, Object};

/// The most points drawn in a frame.
const MOST: usize = 12_000;
/// When there are more: an object smaller than this on the screen isn't drawn, in points.
const TINY: f64 = 3.0;
/// How far a flattened curve may be from the curve on the screen, in points.
const FINE: f64 = 0.35;
/// Above this many objects, extract outlines across CPU cores.
const PAR_THRESHOLD: usize = 64;
/// Above this many objects, extract largest first and frame smaller ones early once `MOST` is full.
const FAST_THRESHOLD: usize = 250;

/// The outline of an object, in document points.
#[derive(Clone)]
struct Outline {
    lines: Vec<(Vec<Point>, bool)>,
    frame: Rect,
    contour: bool,
    /// True when the object's `world_path()` is empty (e.g. groups, PowerClips, blends, symbols)
    /// so its outline is only a bounding-box fallback used during drags, not in highlight mode.
    empty_path: bool,
}

impl Outline {
    fn from_frame(frame: Rect, contour: bool, empty_path: bool) -> Outline {
        let f = frame.abs();
        Outline {
            lines: vec![(
                vec![f.origin(), Point::new(f.x1, f.y0), Point::new(f.x1, f.y1), Point::new(f.x0, f.y1)],
                true,
            )],
            frame: f,
            contour,
            empty_path,
        }
    }

    fn points(&self) -> usize {
        self.lines.iter().map(|l| l.0.len()).sum()
    }

    fn as_frame(&mut self) {
        let f = self.frame;
        self.lines = vec![(vec![f.origin(), Point::new(f.x1, f.y0), Point::new(f.x1, f.y1), Point::new(f.x0, f.y1)], true)];
    }

    /// The larger side.
    fn size(&self) -> f64 {
        self.frame.width().max(self.frame.height())
    }
}

/// Leaves of `all` what a frame has time for, with `most` points; `tiny` is how large in document points
/// the smallest objects drawn are. In the same order.
fn lighten(mut all: Vec<Outline>, most: usize, tiny: f64) -> Vec<Outline> {
    let mut points: usize = all.iter().map(Outline::points).sum();
    if points <= most {
        return all;
    }
    // from the smallest to the largest
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by(|a, b| all[*a].size().total_cmp(&all[*b].size()));
    let mut keep = vec![true; all.len()];
    for &i in order.iter().take_while(|i| all[**i].size() < tiny) {
        points -= all[i].points();
        keep[i] = false;
    }
    for &i in &order {
        if points <= most {
            break;
        }
        let had = all[i].points();
        if keep[i] && had > 4 {
            all[i].as_frame();
            points -= had - 4;
        }
    }
    // even their frames are too many
    for &i in &order {
        if points <= most {
            break;
        }
        if keep[i] {
            points -= all[i].points();
            keep[i] = false;
        }
    }
    let mut keep = keep.into_iter();
    all.retain(|_| keep.next() == Some(true));
    all
}

/// Built outlines for one selection/revision/zoom/detail level, plus the ids of selected objects
/// that carry a contour effect.
struct Built {
    lines: Vec<Outline>,
    contours: Arc<Vec<ObjId>>,
}

/// Cached outlines for one `(uid, revision, zoom, ids)` across up to two `finer` levels
/// (e.g. `finer = 0` for selected-object highlight and `finer > 0` during a scale-up drag).
#[derive(Clone)]
struct Kept {
    base: u64,
    levels: Vec<(i32, Arc<Built>)>,
}

fn id() -> egui::Id {
    egui::Id::unique("outlines of the objects dragged")
}

/// How much larger `a` makes things.
fn scale_of(a: Affine) -> f64 {
    let [a, b, c, d, ..] = a.as_coeffs();
    a.hypot(b).max(c.hypot(d))
}

fn get_or_build(ctx: &egui::Context, d: &DocView, ids: &[ObjId], finer: i32) -> Arc<Built> {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (d.uid, d.history.revision, d.zoom.to_bits(), ids).hash(&mut h);
    let base = h.finish();
    if let Some(found) = ctx.data(|m| {
        m.get_temp::<Kept>(id())
            .filter(|k| k.base == base)
            .and_then(|k| k.levels.iter().find(|(f, _)| *f == finer).map(|(_, b)| b.clone()))
    }) {
        return found;
    }
    let scale = d.zoom * 2f64.powi(finer);
    let built = Arc::new(build(&d.doc, ids, FINE / scale, MOST, TINY / scale));
    ctx.data_mut(|m| {
        let mut kept = m.get_temp::<Kept>(id()).filter(|k| k.base == base).unwrap_or(Kept { base, levels: Vec::new() });
        kept.levels.retain(|(f, _)| *f != finer);
        if kept.levels.len() >= 2 {
            // Keep level 0 (shared by highlight_selected and non-scaling drags) when present.
            if let Some(pos) = kept.levels.iter().position(|(f, _)| *f != 0) {
                kept.levels.remove(pos);
            } else {
                kept.levels.remove(0);
            }
        }
        kept.levels.push((finer, built.clone()));
        m.insert_temp(id(), kept);
    });
    built
}

fn paint(painter: &Painter, d: &DocView, lines: &[Outline], a: Affine, color: Color32, skip_contour: bool, skip_empty_path: bool) {
    let stroke = Stroke::new(1.0, color);
    let to_screen = Affine::translate((d.canvas_rect.min.x as f64, d.canvas_rect.min.y as f64)) * d.view();
    let clip = painter.clip_rect().expand(2.0);
    let a = to_screen * a;
    for o in lines {
        if (skip_contour && o.contour) || (skip_empty_path && o.empty_path) {
            continue;
        }
        let f = a.transform_rect_bbox(o.frame);
        if (f.x1 as f32) < clip.min.x || (f.y1 as f32) < clip.min.y || f.x0 as f32 > clip.max.x || f.y0 as f32 > clip.max.y {
            continue;
        }
        for (pts, closed) in &o.lines {
            let pts: Vec<Pos2> = pts.iter().map(|p| a * *p).map(|p| egui::pos2(p.x as f32, p.y as f32)).collect();
            painter.add(if *closed { Shape::closed_line(pts, stroke) } else { Shape::line(pts, stroke) });
        }
    }
}

/// Draws the outlines of the objects `ids` of `d` as `a` moves them, skipping objects with a
/// contour (which stretch in their own way). Returns the ids of selected objects that have a
/// contour so the caller can draw their transformed outlines without walking the document again
/// when none exist.
pub fn draw(painter: &Painter, d: &DocView, ids: &[ObjId], a: Affine, color: Color32) -> Arc<Vec<ObjId>> {
    if ids.is_empty() {
        return Arc::default();
    }
    // stretched, curves need more points: they are made anew each time the objects get twice as large
    let finer = scale_of(a).max(1.0).log2().ceil().clamp(0.0, 30.0) as i32;
    let built = get_or_build(painter.ctx(), d, ids, finer);
    paint(painter, d, &built.lines, a, color, true, false);
    built.contours.clone()
}

/// Draws the outlines of the selected objects `ids` in place (including those with a contour,
/// skipping containers whose `world_path()` is empty), sharing the same cache as [`draw`].
pub fn draw_selected(painter: &Painter, d: &DocView, ids: &[ObjId], color: Color32) {
    if ids.is_empty() {
        return;
    }
    let built = get_or_build(painter.ctx(), d, ids, 0);
    paint(painter, d, &built.lines, Affine::IDENTITY, color, false, true);
}

/// Draws cached outlines built for `revision` and `ids` transformed by `a`, without rebuilding.
/// Returns `true` when matching cached outlines were found and drawn (used to keep the drag
/// preview on screen while a dropped large edit finishes rendering on a worker thread).
pub fn draw_cached(painter: &Painter, d: &DocView, revision: u64, ids: &[ObjId], a: Affine, color: Color32) -> bool {
    if ids.is_empty() {
        return false;
    }
    let finer = scale_of(a).max(1.0).log2().ceil().clamp(0.0, 30.0) as i32;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (d.uid, revision, d.zoom.to_bits(), ids).hash(&mut h);
    let base = h.finish();
    let found = painter.ctx().data(|m| {
        m.get_temp::<Kept>(id()).filter(|k| k.base == base).and_then(|k| {
            k.levels
                .iter()
                .find(|(f, _)| *f == finer)
                .or_else(|| k.levels.first())
                .map(|(_, b)| b.clone())
        })
    });
    let Some(built) = found else { return false };
    paint(painter, d, &built.lines, a, color, false, false);
    true
}

/// Forgets the cached outlines once nothing is selected or dragged.
pub fn forget(ctx: &egui::Context) {
    ctx.data_mut(|m| m.remove::<Kept>(id()));
}

/// Runs `f` on every item of `items`, in parallel across cores when there are enough of them,
/// preserving the original order.
fn par_map<T: Sync, R: Send>(items: &[T], min_par: usize, f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let n = items.len();
    let cores = crate::picture::cores();
    if n < min_par || cores <= 1 {
        return items.iter().map(f).collect();
    }
    let workers = cores.min(n.div_ceil(16));
    if workers <= 1 {
        return items.iter().map(f).collect();
    }
    let chunk = n.div_ceil(workers);
    let mut chunks = items.chunks(chunk);
    let Some(first) = chunks.next() else { return Vec::new() };
    let mut out = Vec::with_capacity(n);
    std::thread::scope(|s| {
        let handles: Vec<_> = chunks.map(|part| s.spawn(|| part.iter().map(&f).collect::<Vec<R>>())).collect();
        out.extend(first.iter().map(&f));
        for h in handles {
            out.extend(h.join().unwrap());
        }
    });
    out
}

/// Exact bounding box of a `NodePath` under `t`, without allocating a `BezPath`.
fn node_path_bounds(np: &NodePath, t: Affine) -> Option<Rect> {
    let mut r: Option<Rect> = None;
    for sp in &np.subpaths {
        for n in &sp.nodes {
            let p = t * n.p;
            r = Some(match r {
                Some(b) => b.union_pt(p),
                None => Rect::from_points(p, p),
            });
        }
    }
    let mut r = r?;
    for sp in &np.subpaths {
        let count = sp.nodes.len();
        for i in 0..sp.segment_count() {
            let a = &sp.nodes[i];
            if !a.line_out {
                let b = &sp.nodes[(i + 1) % count];
                let (p1, p2) = (t * a.c_out, t * b.c_in);
                if !r.contains(p1) || !r.contains(p2) {
                    r = r.union(CubicBez::new(t * a.p, p1, p2, t * b.p).bounding_box());
                }
            }
        }
    }
    Some(r)
}

/// Fast bounding box of `o` in document points, avoiding glyph path generation for text and
/// curve flattening for paths.
fn fast_bounds(doc: &Document, o: &Object) -> Rect {
    if matches!(o.kind, ObjKind::Group(_) | ObjKind::PowerClip { .. } | ObjKind::Blend(_) | ObjKind::Symbol(_)) {
        return doc.bounds_of(o).abs();
    }
    if !o.effects.warps_geometry() {
        match &o.kind {
            ObjKind::Rect(r) if r.radii == [0.0; 4] => {
                return o.transform.transform_rect_bbox(Rect::new(0.0, 0.0, r.w, r.h)).abs();
            }
            ObjKind::Image(i) => {
                return o.transform.transform_rect_bbox(Rect::new(0.0, 0.0, i.w, i.h)).abs();
            }
            ObjKind::Table(t) => {
                return o.transform.transform_rect_bbox(Rect::new(0.0, 0.0, t.width(), t.height())).abs();
            }
            ObjKind::Text(t) => {
                let l = vector_core::text::layout_shared(t);
                return o.transform.transform_rect_bbox(l.bounds).abs();
            }
            ObjKind::Path(np) => {
                return node_path_bounds(np, o.transform).unwrap_or_else(|| doc.bounds_of(o)).abs();
            }
            _ => {}
        }
    }
    o.bounds().abs()
}

fn has_empty_world_path(o: &Object) -> bool {
    matches!(o.kind, ObjKind::Group(_) | ObjKind::PowerClip { .. } | ObjKind::Blend(_) | ObjKind::Symbol(_))
}

fn exact_outline(doc: &Document, o: &Object, tolerance: f64, contour: bool) -> Option<Outline> {
    if has_empty_world_path(o) {
        return Some(Outline::from_frame(doc.bounds_of(o), contour, true));
    }
    let bp = o.world_path();
    if bp.elements().is_empty() {
        return Some(Outline::from_frame(doc.bounds_of(o), contour, true));
    }
    let lines = geom::flatten_polylines(&bp, tolerance);
    let mut points = lines.iter().flat_map(|l| &l.0);
    let first = *points.next()?;
    let frame = points.fold(Rect::from_points(first, first), |r, p| r.union_pt(*p));
    Some(Outline { lines, frame, contour, empty_path: false })
}

/// For huge selections, extracts exact outlines from largest to smallest in parallel batches
/// and skips path generation/flattening for remaining smaller objects once `most` is exceeded.
fn find_fast(
    doc: &Document,
    objs: &[&Object],
    has_contour: &[bool],
    tolerance: f64,
    most: usize,
    tiny: f64,
) -> Vec<Outline> {
    let n = objs.len();
    let bounds = par_map(objs, PAR_THRESHOLD, |o| fast_bounds(doc, o));
    let sizes: Vec<f64> = bounds.iter().map(|r| r.width().max(r.height())).collect();

    // Largest first so objects that stay detailed are flattened first.
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| sizes[b].total_cmp(&sizes[a]));

    let non_tiny_end = order.partition_point(|&i| sizes[i] >= tiny);
    let batch = (crate::picture::cores() * 16).max(64);
    let mut out: Vec<Option<Outline>> = vec![None; n];
    let mut detailed_points: usize = 0;
    let mut detailed_non_tiny_points: usize = 0;

    // Phase 1: non-tiny objects, largest to smallest.
    let mut pos = 0;
    while pos < non_tiny_end {
        if detailed_non_tiny_points > most {
            // Remaining non-tiny objects are smaller than those already exceeding `most`,
            // so `lighten` will drop all tiny objects and reduce remaining detailed ones to frames.
            for &i in &order[pos..non_tiny_end] {
                out[i] = Some(Outline::from_frame(bounds[i], has_contour[i], has_empty_world_path(objs[i])));
            }
            return out.into_iter().flatten().collect();
        }
        let end = (pos + batch).min(non_tiny_end);
        let chunk = &order[pos..end];
        let computed = par_map(chunk, 16, |&i| exact_outline(doc, objs[i], tolerance, has_contour[i]));
        for (&i, ol) in chunk.iter().zip(computed) {
            if let Some(ol) = ol {
                let pts = ol.points();
                detailed_points += pts;
                if ol.size() >= tiny {
                    detailed_non_tiny_points += pts;
                }
                out[i] = Some(ol);
            }
        }
        pos = end;
    }

    if detailed_non_tiny_points > most {
        return out.into_iter().flatten().collect();
    }

    // Phase 2: tiny objects are kept by `lighten` only if the total stays <= `most`.
    let mut pos = non_tiny_end;
    while pos < n {
        if detailed_points > most {
            break;
        }
        let end = (pos + batch).min(n);
        let chunk = &order[pos..end];
        let computed = par_map(chunk, 16, |&i| exact_outline(doc, objs[i], tolerance, has_contour[i]));
        for (&i, ol) in chunk.iter().zip(computed) {
            if let Some(ol) = ol {
                detailed_points += ol.points();
                out[i] = Some(ol);
            }
        }
        pos = end;
    }

    out.into_iter().flatten().collect()
}

/// Extracts and lightens the outlines of `ids` in `doc`, preserving their order.
fn build(doc: &Document, ids: &[ObjId], tolerance: f64, most: usize, tiny: f64) -> Built {
    let objs = doc.find_all(ids);
    if objs.is_empty() {
        return Built { lines: Vec::new(), contours: Arc::default() };
    }
    let has_contour: Vec<bool> = objs.iter().map(|o| o.shown().effects.contour.is_some()).collect();
    let contours: Vec<ObjId> = objs
        .iter()
        .zip(&has_contour)
        .filter_map(|(o, &c)| c.then_some(o.id))
        .collect();

    let raw = if objs.len() <= FAST_THRESHOLD {
        let items: Vec<(&Object, bool)> = objs.iter().copied().zip(has_contour).collect();
        par_map(&items, PAR_THRESHOLD, |&(o, contour)| exact_outline(doc, o, tolerance, contour))
            .into_iter()
            .flatten()
            .collect()
    } else {
        find_fast(doc, &objs, &has_contour, tolerance, most, tiny)
    };

    Built { lines: lighten(raw, most, tiny), contours: Arc::new(contours) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vector_core::object::{ContourEffect, CornerType, EllipseKind, EllipseShape, RectShape};
    use vector_core::path::{Node, NodeKind, SubPath};
    use vector_core::text::{CharFormat, TextObj};
    use vector_core::Style;

    /// A line of `n` points, `size` long.
    fn outline(n: usize, size: f64) -> Outline {
        let pts: Vec<Point> = (0..n).map(|k| Point::new(size * k as f64 / (n - 1) as f64, 0.0)).collect();
        Outline { lines: vec![(pts, false)], frame: Rect::new(0.0, 0.0, size, size / 2.0), contour: false, empty_path: false }
    }

    fn rect_kind(w: f64, h: f64, r: f64) -> ObjKind {
        ObjKind::Rect(RectShape { w, h, radii: [r; 4], corner: CornerType::Round })
    }

    fn ellipse_kind(w: f64, h: f64) -> ObjKind {
        ObjKind::Ellipse(EllipseShape { w, h, kind: EllipseKind::Ellipse, start: 0.0, end: 360.0, clockwise: false })
    }

    fn text_kind(s: &str, size: f64) -> ObjKind {
        ObjKind::Text(TextObj::artistic(s, CharFormat { size, ..CharFormat::default() }))
    }

    #[test]
    fn only_too_many_outlines_are_made_lighter() {
        let all = || vec![outline(50, 100.0), outline(50, 1.0), outline(50, 10.0), outline(50, 20.0)];
        let sizes = |v: &[Outline]| v.iter().map(|o| (o.size(), o.points())).collect::<Vec<_>>();
        let of = |most| sizes(&lighten(all(), most, 3.0));
        assert_eq!(of(200), [(100.0, 50), (1.0, 50), (10.0, 50), (20.0, 50)], "a frame has time for them");
        assert_eq!(of(199), [(100.0, 50), (10.0, 50), (20.0, 50)], "without the one too small to see");
        assert_eq!(of(110), [(100.0, 50), (10.0, 4), (20.0, 50)], "the smallest is its frame");
        assert_eq!(of(60), [(100.0, 50), (10.0, 4), (20.0, 4)]);
        assert_eq!(of(9), [(100.0, 4), (20.0, 4)], "the largest are left");
        assert_eq!(of(0), []);
    }

    #[test]
    fn a_scale_is_the_larger_one() {
        assert_eq!(scale_of(Affine::scale_non_uniform(2.0, -5.0) * Affine::translate((3.0, 4.0))), 5.0);
        assert!((scale_of(Affine::rotate(0.7)) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn node_path_bounds_matches_bez_bounding_box() {
        let np = NodePath {
            subpaths: vec![SubPath {
                nodes: vec![
                    Node {
                        p: Point::new(0.0, 0.0),
                        c_in: Point::new(0.0, 0.0),
                        c_out: Point::new(0.0, 80.0),
                        kind: NodeKind::Cusp,
                        line_out: false,
                    },
                    Node {
                        p: Point::new(100.0, 0.0),
                        c_in: Point::new(100.0, -60.0),
                        c_out: Point::new(100.0, 0.0),
                        kind: NodeKind::Cusp,
                        line_out: true,
                    },
                ],
                closed: false,
            }],
        };
        let t = Affine::translate((12.0, -5.0)) * Affine::rotate(0.6);
        let got = node_path_bounds(&np, t).unwrap();
        let expected = (t * np.to_bez()).bounding_box();
        assert!((got.x0 - expected.x0).abs() < 1e-9);
        assert!((got.y0 - expected.y0).abs() < 1e-9);
        assert!((got.x1 - expected.x1).abs() < 1e-9);
        assert!((got.y1 - expected.y1).abs() < 1e-9);
    }

    #[test]
    fn parallel_small_selection_matches_serial_exact() {
        let mut doc = Document::default();
        let mut ids = Vec::new();
        for i in 0..80 {
            let id = doc.new_id();
            let kind = if i % 2 == 0 {
                ellipse_kind(40.0 + i as f64, 25.0)
            } else {
                rect_kind(30.0, 20.0, 4.0)
            };
            let xf = Affine::translate((i as f64 * 10.0, (i % 7) as f64 * 15.0)) * Affine::rotate(0.2);
            doc.pages[0].layers[0].objects.push(Object::new(id, kind, xf, Style::default()));
            ids.push(id);
        }
        let built = build(&doc, &ids, FINE, MOST, TINY);
        let serial: Vec<Outline> = doc
            .find_all(&ids)
            .into_iter()
            .filter_map(|o| exact_outline(&doc, o, FINE, false))
            .collect();
        let serial = lighten(serial, MOST, TINY);
        assert_eq!(built.lines.len(), serial.len());
        for (a, b) in built.lines.iter().zip(&serial) {
            assert_eq!(a.frame, b.frame);
            assert_eq!(a.lines, b.lines);
        }
        assert!(built.contours.is_empty());
    }

    #[test]
    fn large_mixed_selection_respects_budget_and_tiny_limit() {
        let mut doc = Document::default();
        let mut ids = Vec::new();
        for i in 0..3000 {
            let id = doc.new_id();
            let kind = match i % 5 {
                0 => text_kind("Hello 123", if i < 20 { 48.0 } else { 10.0 }),
                1 => ellipse_kind(if i < 40 { 120.0 } else { 12.0 }, 10.0),
                2 => rect_kind(1.5, 1.5, 0.0),
                3 => rect_kind(20.0, 15.0, 3.0),
                _ => ellipse_kind(2.0, 2.0),
            };
            let xf = Affine::translate(((i % 60) as f64 * 15.0, (i / 60) as f64 * 15.0));
            doc.pages[0].layers[0].objects.push(Object::new(id, kind, xf, Style::default()));
            ids.push(id);
        }
        let built = build(&doc, &ids, FINE, MOST, TINY);
        let total_pts: usize = built.lines.iter().map(Outline::points).sum();
        assert!(total_pts <= MOST, "total points {total_pts} exceeded MOST {MOST}");
        assert!(!built.lines.is_empty());
        assert!(
            built.lines.iter().all(|o| o.size() >= TINY),
            "tiny objects should be dropped when selection exceeds MOST"
        );
        // The largest objects should stay detailed (> 4 points).
        assert!(
            built.lines.iter().any(|o| o.points() > 4),
            "largest objects should keep detailed outlines"
        );
    }

    #[test]
    fn contours_included_for_selected_and_flagged_for_drag_skip() {
        let mut doc = Document::default();
        let id1 = doc.new_id();
        let plain = Object::new(id1, rect_kind(50.0, 30.0, 0.0), Affine::IDENTITY, Style::default());
        let id2 = doc.new_id();
        let mut contoured = Object::new(id2, ellipse_kind(60.0, 40.0), Affine::IDENTITY, Style::default());
        contoured.effects.contour = Some(ContourEffect::default());
        doc.pages[0].layers[0].objects.push(plain);
        doc.pages[0].layers[0].objects.push(contoured);

        let built = build(&doc, &[id1, id2], FINE, MOST, TINY);
        assert_eq!(built.lines.len(), 2, "draw_selected sees both plain and contoured objects");
        assert!(!built.lines[0].contour);
        assert!(built.lines[1].contour);
        assert_eq!(built.lines.iter().filter(|o| !o.contour).count(), 1, "drag draw skips contoured objects");
        assert_eq!(&*built.contours, &[id2]);
    }

    #[test]
    fn group_has_drag_frame_but_no_highlight_outline() {
        let mut doc = Document::new(400.0, 300.0);
        let c1 = Object::new(doc.new_id(), rect_kind(40.0, 30.0, 0.0), Affine::translate((20.0, 20.0)), Style::default());
        let c2 = Object::new(doc.new_id(), rect_kind(50.0, 25.0, 0.0), Affine::translate((80.0, 60.0)), Style::default());
        let gid = doc.new_id();
        let group = Object::new(gid, ObjKind::Group(vec![c1, c2]), Affine::IDENTITY, Style::default());
        let rid = doc.new_id();
        let plain = Object::new(rid, rect_kind(40.0, 40.0, 0.0), Affine::translate((200.0, 40.0)), Style::default());
        doc.pages[0].layers[0].objects = vec![group, plain];

        let mut d = DocView::new(doc, "Group".into(), 5);
        d.set_canvas(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(400.0, 300.0)), 0.0);

        let count_shapes = |f: &dyn Fn(&Painter)| {
            let ctx = egui::Context::default();
            let mut out = ctx.run_ui(Default::default(), |ui| {
                f(ui.painter());
            });
            out.textures_delta.clear();
            out.shapes.len()
        };

        // Highlight outline for selected objects draws nothing for a group (empty world_path),
        // while still drawing normal shapes.
        assert_eq!(count_shapes(&|p| draw_selected(p, &d, &[gid], Color32::RED)), 0, "group must not get a rectangle in highlight mode");
        assert_eq!(count_shapes(&|p| draw_selected(p, &d, &[rid], Color32::RED)), 1, "normal shape still highlights");
        assert_eq!(count_shapes(&|p| draw_selected(p, &d, &[gid, rid], Color32::RED)), 1, "only the non-group highlights");

        // During a drag, the group's bounding rectangle must still be drawn.
        assert_eq!(count_shapes(&|p| {
            draw(p, &d, &[gid], Affine::translate((10.0, 5.0)), Color32::BLUE);
        }), 1, "group keeps its drag frame");
    }
}
