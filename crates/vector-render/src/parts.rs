//! What of a picture can be drawn on its own.
//!
//! A part of the window can be drawn like a smaller window: several at the same time, each by a
//! processor core, or after an edit only the one where something changed. The pixels come out the
//! same, except for the few effects that look at more than the pixel they make. Those say here what
//! has to be drawn in one piece.

use crate::RenderOptions;
use kurbo::{Affine, Rect, Shape};
use vector_core::document::Document;
use vector_core::object::{ObjKind, Object};
use vector_core::style::{ArrowHead, LineJoin};

/// The boxes, in pixels, that a part has to contain or leave out when page `page` is drawn with
/// `view`: a part border through one of them would show. `None` when only the whole window will do.
pub fn undivided(doc: &Document, page: usize, view: Affine, opts: &RenderOptions) -> Option<Vec<Rect>> {
    let mut boxes = vec![];
    if opts.wireframe {
        return Some(boxes);
    }
    let zoom = crate::view_scale(view);
    for (_, _, layer) in doc.layers_on_page(page) {
        if !layer.visible {
            continue;
        }
        for o in &layer.objects {
            let mut whole = false;
            let mut found: Option<Rect> = None;
            o.walk(&mut |x| match look(doc, x, zoom, 0) {
                Look::Point => {}
                Look::Window => whole = true,
                Look::Around => {
                    let e = &x.effects;
                    let vb = view.transform_rect_bbox(crate::known::visual_bounds(opts.known.as_deref(), x));
                    // (as the renderer makes the layers of these effects)
                    let layer = if e.bitmap.is_empty() { 4.0 } else { (vb.width().max(vb.height()) * 0.08).clamp(4.0, 256.0) };
                    let inner = e.inner_shadow.as_ref().map_or(0.0, |s| (s.feather * 2.0 + s.offset.hypot()) * zoom + 4.0);
                    let b = vb.inflate(layer.max(inner), layer.max(inner));
                    found = Some(found.map_or(b, |f| f.union(b)));
                }
            });
            if whole {
                return None;
            }
            boxes.extend(found.map(|b| b.union(view.transform_rect_bbox(crate::known::visual_bounds(opts.known.as_deref(), o)))));
        }
    }
    Some(boxes)
}

/// An inner shadow softer than this many pixels ends its blur at the borders of the window.
pub(crate) const WIDE_BLUR: f64 = 600.0;

enum Look {
    /// Each pixel is made of what is at its own place.
    Point,
    /// The pixels around it count too.
    Around,
    /// Pixels anywhere in the window can count.
    Window,
}

/// Whether each pixel of `o` is made of what is at its own place, however its picture is cut.
pub(crate) fn is_plain(doc: &Document, o: &Object, zoom: f64) -> bool {
    let mut plain = true;
    o.walk(&mut |x| plain = plain && matches!(look(doc, x, zoom, 0), Look::Point));
    plain
}

fn look(doc: &Document, o: &Object, zoom: f64, depth: usize) -> Look {
    if o.shown_lens().is_some() {
        return Look::Window;
    }
    if let ObjKind::Symbol(id) = &o.kind {
        // a symbol doesn't know its box
        let mut plain = depth < 8;
        if let Some(def) = doc.symbols.iter().find(|s| s.id == *id).filter(|_| plain) {
            for c in &def.objects {
                c.walk(&mut |x| plain &= matches!(look(doc, x, zoom, depth + 1), Look::Point));
            }
        }
        if !plain {
            return Look::Window;
        }
    }
    let e = &o.effects;
    let around = !e.bitmap.is_empty() || e.bevel.is_some() || e.inner_shadow.as_ref().is_some_and(|s| s.feather * zoom > WIDE_BLUR);
    match (around, &o.kind) {
        (true, ObjKind::Symbol(_)) => Look::Window,
        (true, _) => Look::Around,
        _ => Look::Point,
    }
}

/// Where `o`, an object of a layer, puts pixels when it is drawn with `view`. Bigger than what the
/// renderer asks to leave out objects that are out of sight: nothing of an object that was moved
/// away may stay. `None` when that can't be told.
pub fn ink(doc: &Document, o: &Object, view: Affine, opts: &RenderOptions) -> Option<Rect> {
    if doc.has_symbols(o) {
        return None;
    }
    let vb = |x: &Object| crate::known::visual_bounds(opts.known.as_deref(), x);
    let root_vb = vb(o);
    let mut b = root_vb;
    let mut told = true;
    o.walk(&mut |x| {
        if !told {
            return;
        }
        let ol = &x.style.outline;
        let mut reach = 0.0;
        if ol.is_visible() {
            told &= ol.profile.is_none() && ![ol.start_arrow, ol.end_arrow].iter().any(|a| matches!(a, Some(ArrowHead::Custom(_))));
            let miter = if ol.join == LineJoin::Miter { ol.miter_limit.max(1.0) } else { 1.0 };
            // an outline outside the shape is drawn twice as wide, an arrowhead is up to four times as long
            reach = ol.width.max(1.0) * (ol.stretch / 100.0).max(1.0) * miter.max(5.0);
        }
        // the letters of a font can be larger than its line
        if let ObjKind::Text(t) = &x.kind {
            // (each page has its own number)
            told &= !t.page_number;
        }
        if !told {
            return;
        }
        let text = matches!(x.kind, ObjKind::Text(_) | ObjKind::Dimension(_) | ObjKind::Table(_) | ObjKind::Connector(_));
        let fx = x.effects.contour.is_some() || x.effects.extrude.is_some() || x.effects.block_shadow.is_some();
        if reach > 0.0 || text || opts.editing_powerclip.is_some() || fx {
            let mut r = if std::ptr::eq(x, o) { root_vb } else { vb(x) };
            if text {
                r = r.union(x.world_path().bounding_box());
            }
            if fx || r.width() > 0.0 || r.height() > 0.0 {
                b = b.union(r.inflate(reach, reach));
            }
        }
    });
    let r = view.transform_rect_bbox(b);
    let spread = if o.effects.bitmap.is_empty() { 0.0 } else { (r.width().max(r.height()) * 0.08).clamp(4.0, 256.0) };
    // hairlines, whole pixels (Object Hinting, dimensions) and the soft edge of the shapes
    let ok = told && [r.x0, r.y0, r.x1, r.y1].iter().all(|v| v.is_finite());
    ok.then(|| r.inflate(spread + 4.0, spread + 4.0))
}

/// The part of a window of `size` pixels to draw again when something changed in the boxes
/// `changed`: whole pixels as left, top, width and height, and all of each undivided box it touches.
pub fn to_draw(changed: &[Rect], undivided: &[Rect], size: (u32, u32)) -> [u32; 4] {
    let window = Rect::new(0.0, 0.0, size.0 as f64, size.1 as f64);
    let overlap = |a: Rect, b: Rect| a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1;
    let mut part: Option<Rect> = None;
    for c in changed.iter().filter(|c| overlap(**c, window)) {
        part = Some(part.map_or(*c, |p| p.union(*c)));
    }
    let Some(mut part) = part.map(|p| p.intersect(window)) else { return [0; 4] };
    loop {
        let grown = undivided.iter().map(|u| u.intersect(window)).filter(|u| overlap(*u, part)).fold(part, |p, u| p.union(u));
        if grown == part {
            break;
        }
        part = grown;
    }
    let r = part.expand().intersect(window);
    [r.x0 as u32, r.y0 as u32, r.width() as u32, r.height() as u32]
}

/// Maximum number of disjoint parts `to_draw_many` returns.
const MAX_PARTS: usize = 32;
/// Above this many dirty boxes, coarse grid binning groups nearby boxes in O(n) first.
const BIN_THRESHOLD: usize = 64;
const BIN_GRID: usize = 8;
/// Non-overlapping boxes within this many pixels are coalesced if wasted area stays small.
const NEAR_MARGIN: u32 = 16;
const MERGE_WASTE: u64 = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct IRect {
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
}

impl IRect {
    fn from_rect(r: Rect, window: Rect) -> Option<IRect> {
        if !(r.x0 < r.x1 && r.y0 < r.y1) {
            return None;
        }
        let c = r.intersect(window);
        if !(c.x0 < c.x1 && c.y0 < c.y1) {
            return None;
        }
        let e = c.expand().intersect(window);
        let (x0, y0, x1, y1) = (e.x0 as u32, e.y0 as u32, e.x1 as u32, e.y1 as u32);
        (x0 < x1 && y0 < y1).then_some(IRect { x0, y0, x1, y1 })
    }

    fn overlaps(self, o: IRect) -> bool {
        self.x0 < o.x1 && o.x0 < self.x1 && self.y0 < o.y1 && o.y0 < self.y1
    }

    fn contains(self, o: IRect) -> bool {
        self.x0 <= o.x0 && self.y0 <= o.y0 && self.x1 >= o.x1 && self.y1 >= o.y1
    }

    fn union(self, o: IRect) -> IRect {
        IRect { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }

    fn area(self) -> u64 {
        (self.x1 - self.x0) as u64 * (self.y1 - self.y0) as u64
    }

    fn to_part(self) -> [u32; 4] {
        [self.x0, self.y0, self.x1 - self.x0, self.y1 - self.y0]
    }
}

fn absorb_undivided(r: &mut IRect, und: &[IRect]) {
    if und.is_empty() {
        return;
    }
    loop {
        let mut grew = false;
        for &u in und {
            if u.y0 >= r.y1 {
                break;
            }
            if r.overlaps(u) && !r.contains(u) {
                *r = r.union(u);
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
}

fn near_mergeable(a: IRect, b: IRect, und: &[IRect]) -> bool {
    let close = a.x0 <= b.x1.saturating_add(NEAR_MARGIN)
        && b.x0 <= a.x1.saturating_add(NEAR_MARGIN)
        && a.y0 <= b.y1.saturating_add(NEAR_MARGIN)
        && b.y0 <= a.y1.saturating_add(NEAR_MARGIN);
    if !close {
        return false;
    }
    let u = a.union(b);
    if u.area().saturating_sub(a.area().saturating_add(b.area())) > MERGE_WASTE {
        return false;
    }
    for &box_u in und {
        if box_u.y0 >= u.y1 {
            break;
        }
        if u.overlaps(box_u) && !u.contains(box_u) {
            return false;
        }
    }
    true
}

/// Pairwise disjoint parts of a window of `size` pixels to draw again when something changed in
/// `changed`: whole pixels as `[x, y, w, h]`, covering every clipped box in `changed` without ever
/// cutting across an `undivided` box.
pub fn to_draw_many(changed: &[Rect], undivided: &[Rect], size: (u32, u32)) -> Vec<[u32; 4]> {
    if size.0 == 0 || size.1 == 0 || changed.is_empty() {
        return vec![];
    }
    let window = Rect::new(0.0, 0.0, size.0 as f64, size.1 as f64);
    let mut rects: Vec<IRect> = changed.iter().filter_map(|&r| IRect::from_rect(r, window)).collect();
    if rects.is_empty() {
        return vec![];
    }
    let mut und: Vec<IRect> = undivided.iter().filter_map(|&r| IRect::from_rect(r, window)).collect();
    und.sort_unstable_by_key(|r| r.y0);

    if rects.len() == 1 && und.is_empty() {
        return vec![rects[0].to_part()];
    }

    if rects.len() > BIN_THRESHOLD {
        let bb = rects.iter().copied().reduce(IRect::union).unwrap();
        let bw = (bb.x1 - bb.x0).max(1) as u64;
        let bh = (bb.y1 - bb.y0).max(1) as u64;
        let mut cells: [Option<IRect>; BIN_GRID * BIN_GRID] = [None; BIN_GRID * BIN_GRID];
        for r in rects.drain(..) {
            let cx = ((r.x0 - bb.x0) as u64 + (r.x1 - bb.x0) as u64) / 2;
            let cy = ((r.y0 - bb.y0) as u64 + (r.y1 - bb.y0) as u64) / 2;
            let gx = ((cx * BIN_GRID as u64) / bw).min((BIN_GRID - 1) as u64) as usize;
            let gy = ((cy * BIN_GRID as u64) / bh).min((BIN_GRID - 1) as u64) as usize;
            let slot = &mut cells[gy * BIN_GRID + gx];
            *slot = Some(slot.map_or(r, |s| s.union(r)));
        }
        rects.extend(cells.into_iter().flatten());
    }

    let mut out: Vec<IRect> = Vec::with_capacity(rects.len());
    for mut r in rects {
        absorb_undivided(&mut r, &und);
        let mut k = 0;
        while k < out.len() {
            if r.overlaps(out[k]) || near_mergeable(r, out[k], &und) {
                r = r.union(out.swap_remove(k));
                absorb_undivided(&mut r, &und);
                k = 0;
            } else {
                k += 1;
            }
        }
        out.push(r);
    }

    while out.len() > MAX_PARTS {
        let mut best = (0, 1);
        let mut best_waste = u64::MAX;
        for i in 0..out.len() {
            for j in (i + 1)..out.len() {
                let u = out[i].union(out[j]);
                let waste = u.area().saturating_sub(out[i].area().saturating_add(out[j].area()));
                if waste < best_waste {
                    best_waste = waste;
                    best = (i, j);
                }
            }
        }
        let (i, j) = best;
        let b = out.swap_remove(j);
        let mut merged = out.swap_remove(i).union(b);
        absorb_undivided(&mut merged, &und);
        let mut k = 0;
        while k < out.len() {
            if merged.overlaps(out[k]) {
                merged = merged.union(out.swap_remove(k));
                absorb_undivided(&mut merged, &und);
                k = 0;
            } else {
                k += 1;
            }
        }
        out.push(merged);
    }

    out.sort_unstable_by_key(|r| (r.y0, r.x0));
    out.into_iter().map(IRect::to_part).collect()
}

/// Divides `height` rows into up to `n` bands, none of them lower than `least` rows and none
/// ending inside an undivided box: the first row of each band, and the end.
pub fn bands(height: u32, n: u32, least: u32, undivided: &[Rect]) -> Vec<u32> {
    let n = n.min(height / least.max(1)).max(1);
    let mut cuts = vec![0];
    for i in 1..n {
        let y = (height as u64 * i as u64 / n as u64) as u32;
        if !undivided.iter().any(|b| b.y0 < y as f64 && b.y1 > y as f64) {
            cuts.push(y);
        }
    }
    cuts.push(height);
    cuts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_takes_in_what_must_not_be_divided() {
        let r = Rect::new;
        let size = (100, 80);
        assert_eq!(to_draw(&[r(10.2, 10.0, 20.0, 19.5)], &[], size), [10, 10, 10, 10]);
        // one box leads to the next one; the far one stays out
        let und = [r(30.0, 0.0, 40.0, 12.0), r(15.0, 15.0, 32.0, 30.0), r(60.0, 60.0, 70.0, 70.0)];
        assert_eq!(to_draw(&[r(10.0, 10.0, 20.0, 20.0)], &und, size), [10, 0, 30, 30]);
        // nothing of the window changed
        assert_eq!(to_draw(&[r(-50.0, 0.0, -10.0, 20.0)], &und, size), [0; 4]);
        assert_eq!(to_draw(&[], &und, size), [0; 4]);
        // both places of an object that was moved
        assert_eq!(to_draw(&[r(-5.0, 2.0, 5.0, 6.0), r(90.0, 40.0, 200.0, 50.0)], &[], size), [0, 2, 100, 48]);
    }

    #[test]
    fn bands_end_beside_what_must_not_be_divided() {
        assert_eq!(bands(100, 4, 10, &[]), [0, 25, 50, 75, 100]);
        assert_eq!(bands(100, 4, 10, &[Rect::new(0.0, 20.0, 5.0, 60.0)]), [0, 75, 100]);
        assert_eq!(bands(100, 4, 40, &[]), [0, 50, 100]);
        assert_eq!(bands(5, 4, 10, &[]), [0, 5]);
    }

    fn check_invariants(changed: &[Rect], undivided: &[Rect], size: (u32, u32), parts: &[[u32; 4]]) {
        assert!(parts.len() <= MAX_PARTS, "too many parts: {}", parts.len());
        let window = Rect::new(0.0, 0.0, size.0 as f64, size.1 as f64);
        let mut iparts = Vec::with_capacity(parts.len());
        for &[x, y, w, h] in parts {
            assert!(w > 0 && h > 0, "empty part: [{x}, {y}, {w}, {h}]");
            assert!(x + w <= size.0 && y + h <= size.1, "out of bounds: [{x}, {y}, {w}, {h}] in {size:?}");
            iparts.push(IRect { x0: x, y0: y, x1: x + w, y1: y + h });
        }
        // Strictly pairwise disjoint.
        for i in 0..iparts.len() {
            for j in (i + 1)..iparts.len() {
                assert!(!iparts[i].overlaps(iparts[j]), "parts overlap: {:?} and {:?}", iparts[i], iparts[j]);
            }
        }
        // Every clipped input box is fully covered by at least one part.
        for &c in changed {
            if let Some(ic) = IRect::from_rect(c, window) {
                assert!(iparts.iter().any(|p| p.contains(ic)), "changed box {:?} not covered by {:?}", ic, iparts);
            }
        }
        // No part partially cuts across an undivided box.
        for &u in undivided {
            if let Some(iu) = IRect::from_rect(u, window) {
                for &p in &iparts {
                    assert!(!p.overlaps(iu) || p.contains(iu), "part {:?} splits undivided box {:?}", p, iu);
                }
            }
        }
    }

    #[test]
    fn to_draw_many_keeps_far_apart_objects_separate() {
        let r = Rect::new;
        let size = (400, 300);
        let changed = [r(10.2, 10.0, 20.0, 19.5), r(360.0, 260.0, 380.4, 280.0)];
        let got = to_draw_many(&changed, &[], size);
        assert_eq!(got, vec![[10, 10, 10, 10], [360, 260, 21, 20]]);
        check_invariants(&changed, &[], size, &got);

        // Edge cases: empty, outside, zero-size window, NaN/inverted rects.
        assert!(to_draw_many(&[], &[], size).is_empty());
        assert!(to_draw_many(&[r(-50.0, 0.0, -10.0, 20.0)], &[], size).is_empty());
        assert!(to_draw_many(&[r(10.0, 10.0, 10.0, 20.0), r(20.0, 10.0, 10.0, 20.0), r(f64::NAN, 0.0, 5.0, 5.0)], &[], size).is_empty());
        assert!(to_draw_many(&changed, &[], (0, 300)).is_empty());
        assert!(to_draw_many(&changed, &[], (400, 0)).is_empty());

        // Diagonal L-shaped bars close at a corner should not blow up into a giant union.
        let diag = [r(0.0, 0.0, 300.0, 10.0), r(304.0, 10.0, 314.0, 280.0)];
        let got = to_draw_many(&diag, &[], size);
        assert_eq!(got.len(), 2);
        check_invariants(&diag, &[], size, &got);
    }

    #[test]
    fn to_draw_many_respects_undivided_chains() {
        let r = Rect::new;
        let size = (100, 80);
        // Chained undivided boxes on the left; a far dirty rect on the right stays small.
        let und = [r(30.0, 0.0, 40.0, 12.0), r(15.0, 15.0, 32.0, 30.0), r(60.0, 60.0, 70.0, 70.0)];
        let changed = [r(10.0, 10.0, 20.0, 20.0), r(85.0, 65.0, 95.0, 75.0)];
        let got = to_draw_many(&changed, &und, size);
        assert_eq!(got, vec![[10, 0, 30, 30], [85, 65, 10, 10]]);
        check_invariants(&changed, &und, size, &got);

        // Subpixel expansion stepping onto an undivided pixel column absorbs the undivided box.
        let und_sub = [r(10.2, 10.2, 20.8, 20.8)];
        let changed_sub = [r(9.1, 10.5, 10.1, 15.0)];
        let got = to_draw_many(&changed_sub, &und_sub, size);
        assert_eq!(got, vec![[9, 10, 12, 11]]);
        check_invariants(&changed_sub, &und_sub, size, &got);

        // Two dirty boxes separated by a tall untouched undivided strip stay separate.
        let und_wall = [r(15.0, 0.0, 17.0, 80.0)];
        let changed_wall = [r(2.0, 10.0, 12.0, 20.0), r(20.0, 10.0, 30.0, 20.0)];
        let got = to_draw_many(&changed_wall, &und_wall, size);
        assert_eq!(got, vec![[2, 10, 10, 10], [20, 10, 10, 10]]);
        check_invariants(&changed_wall, &und_wall, size, &got);

        // Two dirty boxes touching the same undivided box merge into one disjoint part.
        let changed_both = [r(5.0, 10.0, 16.0, 20.0), r(16.0, 50.0, 25.0, 60.0)];
        let got = to_draw_many(&changed_both, &und_wall, size);
        assert_eq!(got, vec![[5, 0, 20, 80]]);
        check_invariants(&changed_both, &und_wall, size, &got);
    }

    #[test]
    fn to_draw_many_caps_and_keeps_invariants_on_large_inputs() {
        let size = (1920, 1080);
        // 50 scattered rects (below BIN_THRESHOLD, exercises exact cap loop).
        let mut scattered50 = Vec::new();
        for i in 0..50u32 {
            let x = ((i * 373 + 29) % 1860) as f64;
            let y = ((i * 211 + 17) % 1020) as f64;
            scattered50.push(Rect::new(x, y, x + 18.0, y + 14.0));
        }
        let got = to_draw_many(&scattered50, &[], size);
        assert!(!got.is_empty() && got.len() <= MAX_PARTS);
        check_invariants(&scattered50, &[], size, &got);

        // 1000 scattered rects + 100 undivided boxes (exercises binning + undivided + cap).
        let mut scattered1000 = Vec::with_capacity(1000);
        for i in 0..1000u32 {
            let x = ((i * 757 + 13) % 1900) as f64 - 5.0;
            let y = ((i * 431 + 7) % 1060) as f64 - 5.0;
            scattered1000.push(Rect::new(x, y, x + 22.5, y + 19.3));
        }
        let mut und100 = Vec::with_capacity(100);
        for i in 0..100u32 {
            let x = ((i * 541 + 41) % 1800) as f64;
            let y = ((i * 317 + 19) % 980) as f64;
            und100.push(Rect::new(x, y, x + 65.0, y + 55.0));
        }
        let got = to_draw_many(&scattered1000, &und100, size);
        assert!(!got.is_empty() && got.len() <= MAX_PARTS);
        check_invariants(&scattered1000, &und100, size, &got);

        // 200 rects clustered in two opposite corners stay two small parts.
        let mut corners = Vec::with_capacity(200);
        for i in 0..100u32 {
            let dx = (i % 10) as f64 * 4.0;
            let dy = (i / 10) as f64 * 4.0;
            corners.push(Rect::new(10.0 + dx, 10.0 + dy, 16.0 + dx, 16.0 + dy));
            corners.push(Rect::new(1800.0 + dx, 980.0 + dy, 1806.0 + dx, 986.0 + dy));
        }
        let got = to_draw_many(&corners, &[], size);
        assert_eq!(got.len(), 2);
        let total_area: u64 = got.iter().map(|p| p[2] as u64 * p[3] as u64).sum();
        assert!(total_area < (size.0 as u64 * size.1 as u64) / 50);
        check_invariants(&corners, &[], size, &got);
    }
}
