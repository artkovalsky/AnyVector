//! The outlines of objects that are being moved, scaled, turned or skewed, drawn at the pointer in every
//! frame of the drag.
//!
//! The objects don't change until they are dropped, so their outlines are found out once and then only
//! put where the pointer has them. Thousands of outlines are more than a computer draws in a frame
//! (#200), so of that many the smallest are drawn as their frames, and those too small to tell apart not
//! at all: what is large enough to look at stays exact.

use crate::docview::DocView;
use egui::{Color32, Painter, Pos2, Shape, Stroke};
use kurbo::{Affine, Point, Rect, Shape as _};
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use vector_core::geom;
use vector_core::object::ObjId;

/// The most points drawn in a frame.
const MOST: usize = 12_000;
/// When there are more: an object smaller than this on the screen isn't drawn, in points.
const TINY: f64 = 3.0;
/// How far a flattened curve may be from the curve on the screen, in points.
const FINE: f64 = 0.35;

/// The outline of an object, in document points.
#[derive(Clone)]
struct Outline {
    lines: Vec<(Vec<Point>, bool)>,
    frame: Rect,
}

impl Outline {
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

/// The outlines of a drag, and a hash of what they were made from.
#[derive(Clone)]
struct Kept(u64, Arc<Vec<Outline>>);

fn id() -> egui::Id {
    egui::Id::unique("outlines of the objects dragged")
}

/// How much larger `a` makes things.
fn scale_of(a: Affine) -> f64 {
    let [a, b, c, d, ..] = a.as_coeffs();
    a.hypot(b).max(c.hypot(d))
}

/// Draws the outlines of the objects `ids` of `d` as `a` moves them.
pub fn draw(painter: &Painter, d: &DocView, ids: &[ObjId], a: Affine, color: Color32) {
    // stretched, curves need more points: they are made anew each time the objects get twice as large
    let finer = scale_of(a).max(1.0).log2().ceil().clamp(0.0, 30.0) as i32;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (d.uid, d.history.revision, d.zoom.to_bits(), finer, ids).hash(&mut h);
    let key = h.finish();
    let kept = painter.ctx().data(|m| m.get_temp::<Kept>(id())).filter(|k| k.0 == key);
    let lines = kept.map(|k| k.1).unwrap_or_else(|| {
        let scale = d.zoom * 2f64.powi(finer);
        let new = Arc::new(lighten(find(d, ids, FINE / scale), MOST, TINY / scale));
        painter.ctx().data_mut(|m| m.insert_temp(id(), Kept(key, new.clone())));
        new
    });
    let stroke = Stroke::new(1.0, color);
    let to_screen = Affine::translate((d.canvas_rect.min.x as f64, d.canvas_rect.min.y as f64)) * d.view();
    let clip = painter.clip_rect().expand(2.0);
    let a = to_screen * a;
    for o in lines.iter() {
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

/// Forgets the outlines once nothing is dragged.
pub fn forget(ctx: &egui::Context) {
    ctx.data_mut(|m| m.remove::<Kept>(id()));
}

/// The outlines of the objects `ids`, without those that have a contour: they stretch in their own way.
fn find(d: &DocView, ids: &[ObjId], tolerance: f64) -> Vec<Outline> {
    let outline = |o: &vector_core::Object| {
        let mut bp = o.world_path();
        if bp.elements().is_empty() {
            bp = d.doc.bounds_of(o).to_path(0.1);
        }
        let lines: Vec<_> = geom::flatten_polylines(&bp, tolerance);
        let mut points = lines.iter().flat_map(|l| &l.0);
        let first = *points.next()?;
        let frame = points.fold(Rect::from_points(first, first), |r, p| r.union_pt(*p));
        Some(Outline { lines, frame })
    };
    d.doc.find_all(ids).into_iter().filter(|o| o.shown().effects.contour.is_none()).filter_map(outline).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line of `n` points, `size` long.
    fn outline(n: usize, size: f64) -> Outline {
        let pts: Vec<Point> = (0..n).map(|k| Point::new(size * k as f64 / (n - 1) as f64, 0.0)).collect();
        Outline { lines: vec![(pts, false)], frame: Rect::new(0.0, 0.0, size, size / 2.0) }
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
}
