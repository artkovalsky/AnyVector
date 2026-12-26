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
                    let vb = view.transform_rect_bbox(x.visual_bounds());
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
            boxes.extend(found.map(|b| b.union(view.transform_rect_bbox(o.visual_bounds()))));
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
    let mut b = o.visual_bounds();
    let mut told = true;
    o.walk(&mut |x| {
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
        let text = matches!(x.kind, ObjKind::Text(_) | ObjKind::Dimension(_) | ObjKind::Table(_) | ObjKind::Connector(_));
        if reach > 0.0 || text || opts.editing_powerclip.is_some() {
            let mut r = x.visual_bounds();
            if text {
                r = r.union(x.world_path().bounding_box());
            }
            if r.width() > 0.0 || r.height() > 0.0 {
                b = b.union(r.inflate(reach, reach));
            }
        }
        if x.effects.contour.is_some() || x.effects.extrude.is_some() || x.effects.block_shadow.is_some() {
            b = b.union(x.visual_bounds().inflate(reach, reach));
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
}
