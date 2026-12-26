//! The picture of a drawing window: its page drawn into a texture as large as the window, made
//! again when anything it shows changes (`canvas::render_cache`).
//!
//! A heavy drawing takes much longer to draw than one frame may last. While the wheel, a pinch, a
//! pan or a scrollbar moves the view, its last picture is therefore shown scaled and moved to where
//! it belongs, and the exact one is drawn on a worker thread (#174), which gives it up when the
//! drawing changes meanwhile. The first picture of a file that was opened is drawn there too, and
//! the window shows its empty pages until then (#168). Everything else, an edit or a zoom command
//! for example, draws the exact picture at once, and so does a drawing that is quick to draw.
//!
//! The picture is drawn in bands, by all the cores of the processor at the same time, and an edit
//! draws only the part of it again where something changed (see `vector_render::parts`).

use crate::docview::{DocView, ViewMode};
use crate::settings::Settings;
use egui::{pos2, vec2, Color32, Painter, Rect, Stroke, Vec2};
use kurbo::Affine;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use vector_core::cms;
use vector_core::shared::SharedDoc;
use vector_core::{Color, Document, Object};
use vector_render::known::Known;
use vector_render::{parts, RenderOptions, Renderer};

/// A picture drawn in less than this is drawn in every frame of a gesture: it still leaves time for
/// the rest of a 60th of a second.
const QUICK: Duration = Duration::from_millis(6);

/// And only when the whole frame then takes less than this, with the interface and the picture sent
/// to the graphics card: on a slow computer those can take longer than the drawing (#200).
const FRAME: Duration = Duration::from_millis(13);

/// The zoom and the origin of a drawing window.
pub type View = (f64, Vec2);

/// What a picture shows.
#[derive(Clone, Copy, Debug)]
pub struct Made {
    /// A hash of the window, its size, its page and its view mode.
    pub scene: u64,
    /// A hash of all it depends on besides the view.
    pub content: u64,
    /// A hash of all it depends on besides the view and the document.
    pub look: u64,
    pub view: View,
    /// The time it took to draw.
    pub cost: Duration,
}

/// What a picture depends on besides the document.
#[derive(Clone)]
pub struct Params {
    pub page: usize,
    pub mode: ViewMode,
    /// The picture's size in pixels.
    pub size: (u32, u32),
    /// Document points to pixels of the picture, and how many pixels a point has.
    pub view: Affine,
    pub scale: f64,
    pub opts: RenderOptions,
    /// View ▸ Proof Colors and the gamut warning.
    pub proof: Option<Proof>,
}

#[derive(Clone)]
pub struct Proof {
    pub lut: Option<Arc<cms::ProofLut>>,
    pub colors: bool,
    pub gamut: Option<[u8; 4]>,
}

/// The document as the worker threads draw it, and what they found out about it. The first of them
/// makes it.
pub type Copy = (SharedDoc, Arc<OnceLock<(Document, Arc<Known>)>>);

/// The picture a worker thread is drawing for a drawing window. Dropped, the thread gives it up.
pub struct Job {
    key: u64,
    /// What it draws; `cost` is known when it is done.
    made: Made,
    stop: Arc<AtomicBool>,
    rx: Receiver<(egui::ColorImage, Duration)>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The view follows the wheel, a pinch, a pan or a scrollbar: its picture may come a moment later.
pub fn moved(d: &mut DocView) {
    d.cache.moved = Some((d.zoom, d.origin));
}

/// Tells `d` how long the frame before the frame `now` took, in seconds, in case it got its picture.
pub fn frame_took(d: &mut DocView, now: u64, took: Option<f32>) {
    let Some((_, drawing)) = d.cache.shown.take_if(|s| s.0 < now) else { return };
    let Some(took) = took.and_then(|t| Duration::try_from_secs_f32(t).ok()) else { return };
    let rest = took.saturating_sub(drawing);
    // one slow frame alone doesn't tell much
    d.cache.rest = Some(d.cache.rest.map_or(rest, |r| (r * 3 + rest) / 4));
}

/// Whether the picture of `d` may come later: it is the first one of a file that was opened, or it
/// shows the drawing as it is (`content`) from another view, which a gesture left, and drawing it
/// again takes long.
pub fn may_wait(d: &DocView, content: u64) -> bool {
    let c = &d.cache;
    let long = |cost: Duration| cost > QUICK || c.rest.is_some_and(|rest| rest + cost > FRAME);
    c.opened || c.key != 0 && c.tex.is_some() && c.moved == Some((d.zoom, d.origin)) && c.made.is_some_and(|m| m.content == content && long(m.cost))
}

/// Draws the picture `made` of `d` on a worker thread, unless one is being drawn: that one is shown
/// first, also when the view has moved on. `false` when no thread could be started.
pub fn draw_later(renderer: &Renderer, ctx: &egui::Context, d: &mut DocView, key: u64, made: Made, mut p: Params) -> bool {
    if d.cache.job.is_some() {
        return true;
    }
    // 0 is for a drawing that changed: its picture would be given up
    d.cache.key = d.cache.key.max(1);
    // one copy of the document lasts for all the pictures of a gesture
    if d.cache.copy.is_none() {
        d.cache.copy = Some((d.history.share(&d.doc), Default::default()));
    }
    let Some((state, copy)) = d.cache.copy.clone() else { return false };
    let page = d.page;
    let stop = Arc::new(AtomicBool::new(false));
    let mut renderer = renderer.clone();
    renderer.stop = Some(stop.clone());
    let (tx, rx) = channel();
    let (flag, ctx, engine) = (stop.clone(), ctx.clone(), cms::current());
    #[cfg(test)]
    let hold = d.cache.hold.clone();
    let work = move || {
        #[cfg(test)]
        while hold.load(Ordering::Relaxed) && !flag.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(1));
        }
        let (doc, k) = copy.get_or_init(|| {
            let doc = state.document();
            let known = known(&doc, page);
            (doc, known)
        });
        p.opts.known = Some(k.clone());
        let t = Instant::now();
        // the window keeps a core for itself
        let img = cms::with_engine(engine, || image(&renderer, doc, &p, whole(&p), threads(1)));
        drop(copy);
        if let Some(img) = img.filter(|_| !flag.load(Ordering::Relaxed)) {
            let _ = tx.send((img, t.elapsed()));
        }
        // when nothing was sent, the window finds that out
        drop(tx);
        ctx.request_repaint();
    };
    // the stack of the main thread: groups are drawn one call inside the other
    if std::thread::Builder::new().name("picture".into()).stack_size(8 << 20).spawn(work).is_err() {
        return false;
    }
    d.cache.job = Some(Job { key, made, stop, rx });
    true
}

/// Shows the picture a worker thread has finished for `d`. When the drawing changed meanwhile, the
/// picture is given up.
pub fn take_finished(ctx: &egui::Context, d: &mut DocView, content: u64) {
    let Some(j) = &d.cache.job else { return };
    if d.cache.key == 0 || j.made.content != content {
        (d.cache.job, d.cache.copy) = (None, None);
        return;
    }
    let (key, made) = (j.key, j.made);
    match j.rx.try_recv() {
        Ok((img, cost)) => {
            d.cache.job = None;
            d.cache.state = d.cache.copy.as_ref().map(|c| c.0.clone());
            show(ctx, d, img, key, Made { cost, ..made });
            if d.cache.moved.is_none_or(|v| v == made.view) {
                // the gesture has its exact picture
                d.cache.copy = None;
            }
        }
        Err(TryRecvError::Empty) => {}
        Err(TryRecvError::Disconnected) => {
            // the thread failed: the next picture is drawn here
            (d.cache.job, d.cache.copy, d.cache.opened) = (None, None, false);
            d.cache.key = 0;
        }
    }
}

/// Makes `img` the picture of `d`.
pub fn show(ctx: &egui::Context, d: &mut DocView, img: egui::ColorImage, key: u64, made: Made) {
    match &mut d.cache.tex {
        // (a texture of the right size is filled again, not made anew)
        Some(t) if t.size() == img.size => t.set_partial([0, 0], img, egui::TextureOptions::NEAREST),
        Some(t) => t.set(img, egui::TextureOptions::NEAREST),
        None => d.cache.tex = Some(ctx.load_texture(format!("canvas{}", d.uid), img, egui::TextureOptions::NEAREST)),
    }
    d.cache.key = key;
    d.cache.made = Some(made);
    d.cache.opened = false;
    d.cache.shown = Some((ctx.cumulative_frame_nr(), Duration::ZERO));
}

/// How many threads draw a picture: one for each core, and no more than have something to do.
pub fn cores() -> usize {
    static N: OnceLock<usize> = OnceLock::new();
    *N.get_or_init(|| std::thread::available_parallelism().map_or(1, |n| n.get()).min(8))
}

/// The threads that draw a picture in bands when `spare` cores are left for something else. `None`
/// on a processor with one core: it draws the picture in one piece.
pub fn threads(spare: usize) -> Option<usize> {
    (cores() > 1).then(|| (cores() - spare).max(1))
}

/// All of the picture, as a part of it.
pub fn whole(p: &Params) -> [u32; 4] {
    [0, 0, p.size.0, p.size.1]
}

/// The pages the window shows and where each lies.
fn pages_shown(doc: &Document, p: &Params) -> Vec<(usize, Affine)> {
    if doc.settings.multipage_view && p.mode != ViewMode::Pixels {
        crate::canvas::page_offsets(doc, p.page).into_iter().map(|(i, dv)| (i, p.view * Affine::translate(dv))).collect()
    } else {
        vec![(p.page, p.view)]
    }
}

/// What of the picture must not be divided (see `parts`); `None` when it can't be drawn in parts.
fn undivided(doc: &Document, p: &Params) -> Option<Vec<kurbo::Rect>> {
    if matches!(p.mode, ViewMode::Pixels | ViewMode::PatternPreview) {
        return None;
    }
    let mut all = vec![];
    for (i, view) in pages_shown(doc, p) {
        all.extend(parts::undivided(doc, i, view, &p.opts)?);
    }
    Some(all)
}

/// The part of the picture of `doc` to draw again when the window has the one from before an edit that
/// made these `changes` (see `SharedDoc::changes`). `None` when it is better drawn as a whole.
pub fn changed_part(changes: &[&Object], doc: &Document, p: &Params) -> Option<[u32; 4]> {
    let shown = pages_shown(doc, p);
    let [(_, view)] = shown[..] else { return None };
    let boxes = changes.iter().map(|o| parts::ink(doc, o, view, &p.opts)).collect::<Option<Vec<_>>>()?;
    let part = parts::to_draw(&boxes, &undivided(doc, p)?, p.size);
    let area = |s: (u32, u32)| s.0 as u64 * s.1 as u64;
    (area((part[2], part[3])) * 4 <= area(p.size) * 3).then_some(part)
}

/// Draws the part `part` (left, top, width and height) of the picture of `doc`, in one piece or in
/// bands, by up to `threads` threads. The bands are the same for any number of threads: where they
/// meet, a pixel at the edge of a shape can be a shade different, and a picture that comes later
/// must be the one drawn at once.
pub fn image(renderer: &Renderer, doc: &Document, p: &Params, part: [u32; 4], threads: Option<usize>) -> Option<egui::ColorImage> {
    let [x, y, w, h] = part;
    let size = [w as usize, h as usize];
    // each band of the part is drawn like a window of its size
    let band = |renderer: &mut Renderer, p: &Params, from: u32, to: u32, out: &mut [Color32]| {
        let mut q = Params { size: (w, to - from), ..p.clone() };
        if (x, y + from) != (0, 0) {
            q.view = Affine::translate((-(x as f64), -((y + from) as f64))) * p.view;
        }
        let Some(pm) = draw(renderer, doc, &q) else { return false };
        for (to, px) in out.iter_mut().zip(pm.data().chunks_exact(4)) {
            *to = Color32::from_rgba_premultiplied(px[0], px[1], px[2], px[3]);
        }
        true
    };
    let mut pixels = vec![Color32::TRANSPARENT; size[0] * size[1]];
    let mut cuts = vec![0, h];
    if threads.is_some() && w > 0 {
        if let Some(und) = undivided(doc, p) {
            let und: Vec<_> = und.iter().map(|r| *r - kurbo::Vec2::new(x as f64, y as f64)).collect();
            // more bands than threads: some of them have more to draw than others
            cuts = parts::bands(h, cores() as u32 * 2, 48, &und);
        }
    }
    let ok = if cuts.len() <= 2 {
        band(&mut renderer.clone(), p, 0, h, &mut pixels)
    } else {
        let mut p = p.clone();
        p.opts.known.get_or_insert_with(|| known(doc, p.page));
        let mut bands = vec![];
        let mut rest = &mut pixels[..];
        for c in cuts.windows(2) {
            let (a, b) = rest.split_at_mut((c[1] - c[0]) as usize * size[0]);
            bands.push((c[0], c[1], a));
            rest = b;
        }
        let threads = threads.unwrap_or(1).min(bands.len());
        let (bands, failed, engine) = (Mutex::new(bands), AtomicBool::new(false), cms::own());
        let work = || {
            let mut renderer = renderer.clone();
            loop {
                let next = bands.lock().unwrap_or_else(|e| e.into_inner()).pop();
                let Some((from, to, out)) = next else { return };
                if !band(&mut renderer, &p, from, to, out) {
                    failed.store(true, Ordering::Relaxed);
                }
            }
        };
        std::thread::scope(|s| {
            for _ in 1..threads {
                let engine = engine.clone();
                let work = &work;
                // (when a thread can't be started, the others draw its bands)
                let _ = std::thread::Builder::new().name("picture".into()).stack_size(8 << 20).spawn_scoped(s, move || match engine {
                    Some(e) => cms::with_engine(e, work),
                    None => work(),
                });
            }
            work();
        });
        !failed.into_inner()
    };
    ok.then(|| egui::ColorImage::new(size, pixels))
}

/// To draw page `page` of `doc` again and again while nothing in it changes.
pub fn known(doc: &Document, page: usize) -> Arc<Known> {
    // Multipage view shows the other pages too
    let pages = if doc.settings.multipage_view { 0..doc.pages.len() } else { page..page + 1 };
    Arc::new(Known::new(doc, pages))
}

/// The same after an edit that made these `changes`, from what was `known` before it.
pub fn still_known(known: &Known, doc: &Document, page: usize, changes: &[&Object]) -> Arc<Known> {
    let pages = if doc.settings.multipage_view { 0..doc.pages.len() } else { page..page + 1 };
    Arc::new(known.after(doc, pages, &changes.iter().map(|o| o.id).collect()))
}

/// Where the picture made for the view `from` belongs in `canvas` when the view is `to`.
fn place(canvas: Rect, from: View, to: View) -> Rect {
    if from == to {
        return canvas;
    }
    let k = (to.0 / from.0) as f32;
    Rect::from_min_size(canvas.min + to.1 - from.1 * k, canvas.size() * k)
}

/// Paints the picture of `d` in its window.
pub fn paint(painter: &Painter, d: &DocView, s: &Settings, canvas: Rect) {
    let Some(tex) = &d.cache.tex else {
        backdrop(painter, d, s, canvas);
        return;
    };
    let r = d.cache.made.map_or(canvas, |m| place(canvas, m.view, (d.zoom, d.origin)));
    if r != canvas {
        backdrop(painter, d, s, canvas);
    }
    painter.image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
}

/// The desktop and the empty pages, for the parts of the window a moved picture leaves free.
fn backdrop(painter: &Painter, d: &DocView, s: &Settings, canvas: Rect) {
    // in the colors of the picture (see `draw`)
    let _screen = (!s.proof_colors).then(cms::on_screen);
    let rgb = |c: Color| {
        let c = cms::display(c);
        Color32::from_rgb(c.r, c.g, c.b)
    };
    let desktop = Color::rgb(s.desktop_color[0], s.desktop_color[1], s.desktop_color[2]);
    painter.rect_filled(canvas, 0.0, rgb(desktop));
    let px = 1.0 / painter.pixels_per_point();
    let mut pages = vec![(d.page, kurbo::Vec2::ZERO)];
    if d.doc.settings.multipage_view && d.view_mode != ViewMode::Pixels {
        pages = crate::canvas::page_offsets(&d.doc, d.page);
    }
    for (i, dv) in pages {
        let pg = &d.doc.pages[i];
        let r = d.to_screen_rect(pg.rect() + dv);
        let bg = pg.background.unwrap_or(Color::WHITE);
        if d.doc.settings.show_page_border {
            painter.rect_filled(r.translate(vec2(3.0, 3.0) * px), 0.0, Color32::from_black_alpha(110));
        }
        painter.rect_filled(r, 0.0, rgb(bg));
        if d.doc.settings.show_page_border {
            let c = vector_render::page_border_color(bg, desktop);
            painter.rect_stroke(r, 0.0, Stroke::new(px, Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)), egui::StrokeKind::Outside);
        }
    }
}

/// Draws the picture of the document `doc`.
pub fn draw(renderer: &mut Renderer, doc: &Document, p: &Params) -> Option<tiny_skia::Pixmap> {
    let on_screen = |r: &mut Renderer| {
        let _screen = cms::on_screen();
        window_pixmap(r, doc, p)
    };
    let Some(pr) = &p.proof else { return on_screen(renderer) };
    // proofing starts from the colors as they are printed, not as the monitor shows them
    let mut printed = window_pixmap(renderer, doc, p)?;
    let desktop = [p.opts.desktop.r, p.opts.desktop.g, p.opts.desktop.b, 255];
    if pr.colors {
        crate::canvas::proof_pixmap(&mut printed, None, pr.lut.as_deref(), true, pr.gamut, desktop);
        return Some(printed);
    }
    // without Proof colors the view keeps its colors and shows the gamut warning only
    let mut pm = on_screen(renderer)?;
    crate::canvas::proof_pixmap(&mut pm, Some(&printed), pr.lut.as_deref(), false, pr.gamut, desktop);
    Some(pm)
}

/// The drawing window: the page as the view mode shows it, and the others beside it.
fn window_pixmap(renderer: &mut Renderer, doc: &Document, p: &Params) -> Option<tiny_skia::Pixmap> {
    let (pw, ph) = p.size;
    let mut pm = tiny_skia::Pixmap::new(pw, ph)?;
    let (view, opts) = (p.view, &p.opts);
    if p.mode == ViewMode::Pixels {
        // render at the document resolution, then show the pixels enlarged
        let dpi = doc.settings.dpi.max(1.0);
        let k = p.scale / (dpi / 72.0);
        if k > 1.0 {
            let sw = ((pw as f64) / k).ceil().max(1.0) as u32;
            let sh = ((ph as f64) / k).ceil().max(1.0) as u32;
            if let Some(mut small) = tiny_skia::Pixmap::new(sw, sh) {
                let sv = Affine::scale(1.0 / k) * view;
                renderer.render_page(doc, p.page, sv, &mut small, opts);
                let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Nearest, ..Default::default() };
                pm.draw_pixmap(0, 0, small.as_ref(), &paint, tiny_skia::Transform::from_scale(k as f32, k as f32), None);
            }
        } else {
            renderer.render_page(doc, p.page, view, &mut pm, opts);
        }
    } else {
        renderer.render_page(doc, p.page, view, &mut pm, opts);
    }
    if p.mode == ViewMode::PatternPreview {
        // View ▸ Pattern Preview: the page is one tile, repeated over the whole window
        let pr = view.transform_rect_bbox(doc.pages[p.page].rect());
        let (tw, th) = (pr.width().ceil() as u32, pr.height().ceil() as u32);
        if (2..8192).contains(&tw) && (2..8192).contains(&th) {
            if let Some(mut tile) = tiny_skia::Pixmap::new(tw, th) {
                tile.fill(tiny_skia::Color::WHITE);
                let tv = Affine::translate((-pr.x0, -pr.y0)) * view;
                let inner = RenderOptions { draw_page: false, ..opts.clone() };
                renderer.render_page(doc, p.page, tv, &mut tile, &inner);
                let (w, h) = (pr.width(), pr.height());
                let kx0 = (-pr.x0 / w).floor() as i64 - 1;
                let kx1 = ((pw as f64 - pr.x0) / w).ceil() as i64;
                let ky0 = (-pr.y0 / h).floor() as i64 - 1;
                let ky1 = ((ph as f64 - pr.y0) / h).ceil() as i64;
                for ky in ky0.max(-60)..=ky1.min(60) {
                    for kx in kx0.max(-60)..=kx1.min(60) {
                        let (x, y) = (pr.x0 + kx as f64 * w, pr.y0 + ky as f64 * h);
                        pm.draw_pixmap(0, 0, tile.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::from_translate(x as f32, y as f32), None);
                    }
                }
                // the tile being edited keeps its border
                if let Some(r) = tiny_skia::Rect::from_ltrb(pr.x0 as f32, pr.y0 as f32, pr.x1 as f32, pr.y1 as f32) {
                    let mut paint = tiny_skia::Paint::default();
                    paint.set_color(tiny_skia::Color::from_rgba8(0x40, 0x40, 0x40, 255));
                    let stroke = tiny_skia::Stroke { width: 1.0, ..Default::default() };
                    pm.stroke_path(&tiny_skia::PathBuilder::from_rect(r), &paint, &stroke, tiny_skia::Transform::identity(), None);
                }
            }
        }
    }
    if doc.settings.multipage_view && doc.pages.len() > 1 && p.mode != ViewMode::Pixels {
        // the other pages, side by side with the current one
        let others = RenderOptions { draw_page: false, dim_others: None, ..opts.clone() };
        for (i, dv) in crate::canvas::page_offsets(doc, p.page) {
            if i == p.page {
                continue;
            }
            let v = view * Affine::translate(dv);
            let pr = v.transform_rect_bbox(doc.pages[i].rect());
            if pr.x1 < 0.0 || pr.x0 > pw as f64 || pr.y1 < 0.0 || pr.y0 > ph as f64 {
                continue;
            }
            vector_render::page_backdrop(&doc.pages[i], v, &mut pm, opts);
            renderer.render_page(doc, i, v, &mut pm, &others);
        }
    }
    Some(pm)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CANVAS: Rect = Rect { min: pos2(30.0, 50.0), max: pos2(430.0, 350.0) };

    fn view() -> DocView {
        let mut d = DocView::new(Document::new(200.0, 100.0), "Test".into(), 10);
        d.set_canvas(CANVAS, 0.0);
        d
    }

    /// The picture of a drawing window, drawn in `cost`.
    fn made(d: &DocView, cost: Duration) -> Made {
        Made { scene: 1, content: 2, look: 3, view: (d.zoom, d.origin), cost }
    }

    fn blank() -> egui::ColorImage {
        egui::ColorImage::filled([2, 2], Color32::RED)
    }

    /// Only a picture that takes long to draw, of the same drawing, waits, and only when a gesture
    /// moved the view: a zoom command draws the exact one at once.
    #[test]
    fn only_a_gesture_waits_for_its_picture() {
        let ctx = egui::Context::default();
        let mut d = view();
        assert!(!may_wait(&d, 2), "there is no picture yet");
        let m = made(&d, Duration::from_secs(1));
        show(&ctx, &mut d, blank(), 7, m);
        d.origin += vec2(5.0, 0.0);
        assert!(!may_wait(&d, 2), "a command moved the view");
        moved(&mut d);
        assert!(may_wait(&d, 2));
        assert!(!may_wait(&d, 3), "the drawing changed too");
        d.zoom_at(pos2(10.0, 10.0), 2.0);
        assert!(!may_wait(&d, 2), "a zoom command after the gesture");
        moved(&mut d);
        d.cache.made = Some(made(&d, Duration::from_millis(1)));
        assert!(!may_wait(&d, 2), "it is quick to draw");
        d.cache.made = Some(m);
        d.cache.key = 0;
        assert!(!may_wait(&d, 2), "a new picture was asked for");
    }

    /// A picture that is quick to draw waits too on a computer that needs long for the rest of the
    /// frame, and goes on doing so while its frames don't get quicker (#200).
    #[test]
    fn a_slow_computer_waits_for_quick_pictures_too() {
        let ctx = egui::Context::default();
        let ms = Duration::from_millis;
        let mut d = view();
        let m = made(&d, ms(4));
        show(&ctx, &mut d, blank(), 7, m);
        moved(&mut d);
        d.cache.shown = Some((5, ms(4)));
        frame_took(&mut d, 5, Some(0.5));
        assert!(d.cache.rest.is_none() && !may_wait(&d, 2), "the time of an earlier frame");
        frame_took(&mut d, 6, Some(0.010));
        assert!(!may_wait(&d, 2), "the frame was quick enough");
        for nr in 7..20 {
            d.cache.shown = Some((nr, ms(4)));
            frame_took(&mut d, nr + 1, Some(0.024));
        }
        assert!(may_wait(&d, 2), "20 ms besides drawing");
        // the pictures drawn by the threads: the frame didn't wait for them
        d.cache.shown = Some((20, ms(0)));
        frame_took(&mut d, 21, Some(0.020));
        assert!(may_wait(&d, 2));
        // a frame without a new picture tells nothing, nor does one that wasn't timed
        frame_took(&mut d, 22, Some(0.001));
        d.cache.shown = Some((22, ms(0)));
        frame_took(&mut d, 23, None);
        assert!(may_wait(&d, 2));
    }

    /// A thread that ends without a picture doesn't leave the window waiting for it.
    #[test]
    fn a_failed_thread_is_not_waited_for() {
        let ctx = egui::Context::default();
        let mut d = view();
        let m = made(&d, Duration::from_secs(1));
        show(&ctx, &mut d, blank(), 7, m);
        let job = |rx| Some(Job { key: 9, made: m, stop: Default::default(), rx });
        let (tx, rx) = channel();
        d.cache.job = job(rx);
        take_finished(&ctx, &mut d, 2);
        assert!(d.cache.job.is_some() && d.cache.key == 7, "it is still at work");
        drop(tx);
        take_finished(&ctx, &mut d, 2);
        assert!(d.cache.job.is_none() && d.cache.key == 0, "the next picture is drawn at once");
        // nor the first picture of a file that was opened
        (d.cache.opened, d.cache.key) = (true, 1);
        assert!(may_wait(&d, 5));
        d.cache.job = job(channel().1);
        take_finished(&ctx, &mut d, 2);
        assert!(d.cache.job.is_none() && !may_wait(&d, 2));
        // a finished one is shown, unless the drawing changed meanwhile
        for (content, key) in [(2, 9), (3, 7)] {
            show(&ctx, &mut d, blank(), 7, m);
            let (tx, rx) = channel();
            tx.send((blank(), Duration::from_millis(40))).unwrap();
            d.cache.job = job(rx);
            take_finished(&ctx, &mut d, content);
            assert!(d.cache.job.is_none() && d.cache.key == key, "content {content}");
        }
        d.cache.opened = true;
        show(&ctx, &mut d, blank(), 7, m);
        assert!(!may_wait(&d, 2), "the file has its first picture");
    }

    /// The gamut warning alone covers what can't be printed and leaves the other colors as the
    /// screen shows them, black ink black (#181); so does the page around a moved picture.
    #[test]
    fn black_ink_stays_black_under_the_gamut_warning_and_beside_the_picture() {
        use vector_core::{Fill, ObjKind, Outline, Style};
        let k100 = Color::from_cmyk(0.0, 0.0, 0.0, 100.0);
        let mut doc = Document::new(200.0, 100.0);
        for (x, c) in [(0.0, k100), (100.0, Color::rgb(0, 255, 0))] {
            let shape = vector_core::object::RectShape { w: 100.0, h: 100.0, radii: [0.0; 4], corner: Default::default() };
            let style = Style { fill: Fill::Solid(c), outline: Outline::none(), ..Default::default() };
            let id = doc.new_id();
            doc.pages[0].layers[0].objects.push(Object::new(id, ObjKind::Rect(shape), Affine::translate((x, 0.0)), style));
        }
        let s = Settings::default();
        let lut = crate::dockers::proof_lut(&s, &doc.settings.color);
        assert!(lut.is_some());
        let look = |doc: &Document, proof: Option<(bool, Option<[u8; 4]>)>| {
            let proof = proof.map(|(colors, gamut)| Proof { lut: lut.clone(), colors, gamut });
            let p = Params { page: 0, mode: ViewMode::Enhanced, size: (200, 100), view: Affine::IDENTITY, scale: 1.0, opts: RenderOptions::default(), proof };
            // (as with the document in the window, whatever other tests have open)
            let pm = cms::with_settings(&doc.settings.color, || draw(&mut Renderer::new(), doc, &p)).unwrap();
            [50, 150].map(|x| pm.pixel(x, 50).map(|c| Color32::from_rgb(c.red(), c.green(), c.blue())).unwrap())
        };
        let warning = Some([128, 128, 128, 255]);
        let [black, green] = look(&doc, None);
        assert!(black.r() < 45, "{black:?}");
        assert_eq!(look(&doc, Some((false, warning))), [black, Color32::from_rgb(128, 128, 128)], "the green can't be printed");
        assert_eq!(look(&doc, Some((false, None))), [black, green]);
        // proof colors show the black of the print
        assert!(look(&doc, Some((true, None)))[0].r() > black.r() + 10);
        let mut d = DocView::new(doc, "Test".into(), 10);
        d.doc.pages[0].background = Some(k100);
        d.set_canvas(CANVAS, 0.0);
        let page = |s: &Settings| {
            let ctx = egui::Context::default();
            let mut out = cms::with_settings(&d.doc.settings.color, || ctx.run_ui(Default::default(), |ui| backdrop(ui.painter(), &d, s, CANVAS)));
            out.textures_delta.clear();
            out.shapes.iter().filter_map(|c| if let egui::Shape::Rect(r) = &c.shape { Some(r.fill) } else { None }).collect::<Vec<_>>()
        };
        assert!(page(&s).contains(&black) && !page(&Settings { proof_colors: true, ..s.clone() }).contains(&black));
    }

    /// The last picture goes where the page has gone: its points are where the window has them now.
    #[test]
    fn a_moved_picture_lies_over_its_page() {
        let mut d = view();
        let from = (d.zoom, d.origin);
        let points = [kurbo::Point::new(0.0, 0.0), kurbo::Point::new(200.0, 100.0), kurbo::Point::new(33.0, 71.0)];
        let before = points.map(|p| d.to_screen(p));
        d.zoom_at(pos2(120.0, 90.0), 1.7);
        d.origin += vec2(-12.5, 40.0);
        let r = place(CANVAS, from, (d.zoom, d.origin));
        for (p, was) in points.iter().zip(before) {
            let at = r.min + (was - CANVAS.min) / CANVAS.size() * r.size();
            assert!((at - d.to_screen(*p)).length() < 0.01, "{p:?}: {at:?}, not {:?}", d.to_screen(*p));
        }
        assert_eq!(place(CANVAS, from, from), CANVAS);
    }
}
