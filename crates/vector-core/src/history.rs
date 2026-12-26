//! Undo/redo by document snapshots. Image pixel data and the objects that a step leaves as they are
//! are shared (see `shared`), so snapshots stay small.

use crate::document::Document;
use crate::object::ObjId;
use crate::shared::SharedDoc;

#[derive(Clone)]
pub struct Snapshot {
    pub label: String,
    pub doc: SharedDoc,
    pub selection: Vec<ObjId>,
    pub page: usize,
    /// A rotation center moved away from the middle of the selection: for these objects, here.
    /// Kept with the step so undo and redo bring it back with the objects.
    pub pivot: Pivot,
    /// What the program had open for editing on the page (a symbol, a symmetry ...): the document is taken apart
    /// for it, so undo and redo have to open and close it too. Only the program knows what it is.
    pub open: Open,
}

pub type Open = Option<std::sync::Arc<dyn std::any::Any + Send + Sync>>;

/// A moved rotation center: the objects it was moved for and where it is.
pub type Pivot = Option<(Vec<ObjId>, kurbo::Point)>;

#[derive(Clone, Default)]
pub struct History {
    pub undo: Vec<Snapshot>,
    pub redo: Vec<Snapshot>,
    pub limit: usize,
    /// Increments on every change; used for "modified" tracking and render invalidation.
    pub revision: u64,
    pub saved_revision: u64,
    /// The last state of the document that was looked at: the next one shares its objects.
    last: Option<SharedDoc>,
}

impl History {
    pub fn new(limit: usize) -> History {
        History { undo: vec![], redo: vec![], limit: limit.max(1), revision: 0, saved_revision: 0, last: None }
    }

    /// The state `doc` is in, sharing what it can with the last one.
    pub fn share(&mut self, doc: &Document) -> SharedDoc {
        let s = SharedDoc::new(doc, self.last.as_ref());
        self.last = Some(s.clone());
        s
    }

    /// Record the state *before* a change.
    pub fn push(&mut self, label: &str, doc: &Document, selection: &[ObjId], page: usize, pivot: &Pivot) {
        let doc = self.share(doc);
        self.undo.push(Snapshot { label: label.to_string(), doc, selection: selection.to_vec(), page, pivot: pivot.clone(), open: None });
        if self.undo.len() > self.limit {
            let excess = self.undo.len() - self.limit;
            self.undo.drain(0..excess);
        }
        self.redo.clear();
        self.revision += 1;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self, doc: &mut Document, selection: &mut Vec<ObjId>, page: &mut usize, pivot: &mut Pivot) -> Option<String> {
        let s = self.undo.pop()?;
        let now = self.share(doc);
        self.redo.push(Snapshot { label: s.label.clone(), doc: now, selection: selection.clone(), page: *page, pivot: pivot.take(), open: None });
        doc.go_back_to(s.doc.document());
        *selection = s.selection;
        *pivot = s.pivot;
        *page = s.page.min(doc.pages.len().saturating_sub(1));
        self.revision += 1;
        Some(s.label)
    }

    pub fn redo(&mut self, doc: &mut Document, selection: &mut Vec<ObjId>, page: &mut usize, pivot: &mut Pivot) -> Option<String> {
        let s = self.redo.pop()?;
        let now = self.share(doc);
        self.undo.push(Snapshot { label: s.label.clone(), doc: now, selection: selection.clone(), page: *page, pivot: pivot.take(), open: None });
        doc.go_back_to(s.doc.document());
        *selection = s.selection;
        *pivot = s.pivot;
        *page = s.page.min(doc.pages.len().saturating_sub(1));
        self.revision += 1;
        Some(s.label)
    }

    pub fn undo_labels(&self) -> Vec<String> {
        self.undo.iter().rev().map(|s| s.label.clone()).collect()
    }
    pub fn redo_labels(&self) -> Vec<String> {
        self.redo.iter().rev().map(|s| s.label.clone()).collect()
    }

    pub fn is_modified(&self) -> bool {
        self.revision != self.saved_revision
    }
    pub fn mark_saved(&mut self) {
        self.saved_revision = self.revision;
    }
    /// No file has the document any more, whatever Undo brings back.
    pub fn mark_unsaved(&mut self) {
        self.saved_revision = u64::MAX;
    }
    /// Bump the revision without recording an undo step (view-only changes that still need a redraw).
    pub fn touch(&mut self) {
        self.revision += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::Point;

    // issue 126: undo and redo bring back the rotation center the step had
    #[test]
    fn undo_and_redo_keep_the_pivot() {
        let mut h = History::new(10);
        let mut doc = Document::new(100.0, 100.0);
        let (mut sel, mut page) = (vec![], 0);
        let before: Pivot = Some((vec![1], Point::new(1.0, 2.0)));
        h.push("Move", &doc, &sel, page, &before);
        let mut pivot: Pivot = Some((vec![1], Point::new(11.0, 12.0)));
        h.undo(&mut doc, &mut sel, &mut page, &mut pivot);
        assert_eq!(pivot, before);
        h.redo(&mut doc, &mut sel, &mut page, &mut pivot);
        assert_eq!(pivot, Some((vec![1], Point::new(11.0, 12.0))));
    }

    // a file open in another program waits for its object: no other object gets its id
    #[test]
    fn an_id_taken_back_by_undo_is_not_given_again() {
        let mut h = History::new(10);
        let mut doc = Document::new(100.0, 100.0);
        let (mut sel, mut page, mut pivot) = (vec![], 0, None);
        h.push("Rectangle", &doc, &sel, page, &pivot);
        let first = doc.new_id();
        h.undo(&mut doc, &mut sel, &mut page, &mut pivot);
        let second = doc.new_id();
        assert!(second > first);
        h.push("Ellipse", &doc, &sel, page, &pivot);
        h.undo(&mut doc, &mut sel, &mut page, &mut pivot);
        let third = doc.new_id();
        h.redo(&mut doc, &mut sel, &mut page, &mut pivot);
        assert!(doc.new_id() > third);
    }
}
