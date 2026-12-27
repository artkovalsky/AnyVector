# AnyVector 0.2.1 for Linux (beta)

AnyVector is faster with large drawings, and should need less from a weak computer (#200, #174, #168). Please tell us
in those reports how it does on yours: we measured with two processor cores, but could not try it on an old computer.

## Faster

- **Dragging many objects** is much smoother. While you drag thousands of objects, small ones are shown as frames, and
  the tiniest are left out until you drop them.
- **Large edits no longer freeze the window.** After you drop, recolor, duplicate, order, delete or undo many objects, you
  can go on at once and the drawing follows a moment later. The page looks a little paler if that takes longer.
- **Edits redraw only what changed**, also in drawings with many pages.
- **Undo takes much less memory** in large drawings.
- **The next page is prepared** while you look at the one before, so turning pages is quicker.

## New

- **Options ▸ Global ▸ General ▸ Graphics card** chooses between the integrated and the dedicated card on computers that
  have both. Automatic works as before. If AnyVector stutters, try the other card. It takes effect after a restart.

## Good to know

- On computers with few processor cores, the finished picture of a very large edit can come a little later than before;
  the window keeps working meanwhile.
- Dropping many objects right after zooming can still pause for a moment.
