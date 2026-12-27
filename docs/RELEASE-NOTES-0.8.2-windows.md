# AnyVector 0.8.2 for Windows

AnyVector is faster on computers whose graphics card it can't use (#200).

## Faster

- **Without a usable graphics card**, when the processor draws the window, AnyVector draws it about 3 times as fast as
  before. You have this case if Options ▸ Global ▸ General shows "Microsoft Basic Render Driver". We measured it with four
  processor cores, but could not try it on a computer with such a card.

## New

- **Options ▸ Global ▸ General ▸ Drawing method** chooses between Automatic and OpenGL. Older graphics cards, without
  DirectX 12 or Vulkan, may work with OpenGL: if AnyVector is slow, turn on "Use hardware acceleration", choose OpenGL and
  restart AnyVector.
- **Options tells you when the graphics card could not be used.** Help ▸ System Info ▸ Display says why, and lists the
  graphics drivers of the computer. Please add that page to a report about speed.

## Good to know

- "Graphics card" stays disabled when AnyVector finds fewer than two cards with DirectX 12 or Vulkan; it now says so when
  you point at it.
- While the processor draws the window, AnyVector is faster than before, but not as smooth as with a graphics card.
