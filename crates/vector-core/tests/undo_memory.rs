//! What the undo steps of a large drawing take: counts the memory asked for.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use vector_core::history::History;
use vector_core::object::{ObjKind, Object, RectShape};
use vector_core::kurbo::Affine;
use vector_core::Document;

struct Counting;
static HELD: AtomicIsize = AtomicIsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        HELD.fetch_add(l.size() as isize, Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        HELD.fetch_sub(l.size() as isize, Relaxed);
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// 150 edits of one object each in a drawing of 3000 take less than two copies of the drawing; they
/// used to take 150 (#168, #200).
#[test]
fn undo_steps_take_what_they_changed() {
    let mut doc = Document::new(600.0, 400.0);
    for i in 0..3000 {
        let shape = RectShape { w: 8.0, h: 8.0, radii: [0.0; 4], corner: Default::default() };
        let id = doc.new_id();
        doc.pages[0].layers[0].objects.push(Object::new(id, ObjKind::Rect(shape), Affine::translate(((i % 60) as f64 * 10.0, (i / 60) as f64 * 8.0)), Default::default()));
    }
    let start = HELD.load(Relaxed);
    let copy = doc.clone();
    let one = HELD.load(Relaxed) - start;
    drop(copy);
    let mut h = History::new(150);
    let started = std::time::Instant::now();
    for k in 0..150 {
        h.push("Move", &doc, &[], 0, &Default::default());
        doc.pages[0].layers[0].objects[k * 13].apply_transform(Affine::translate((1.0, 2.0)));
    }
    let steps = HELD.load(Relaxed) - start;
    eprintln!("the drawing: {:.1} MB, 150 steps: {:.1} MB, {:.2} ms a step", one as f64 / 1e6, steps as f64 / 1e6, started.elapsed().as_secs_f64() * 1000.0 / 150.0);
    assert_eq!(h.undo.len(), 150);
    assert!(steps < one * 2, "{steps} for a drawing of {one}");
}
