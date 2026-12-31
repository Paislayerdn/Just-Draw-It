# Roadmap

## Foundation

- Native Windows window and compact canvas layout.
- Raster layers, groups, masks and hybrid layers.
- Mouse drawing, stabilization, point editing and pressure editing.
- Automatic enclosed-region fill with virtual gap closing.
- Hybrid-owned clipping modes and manual base protection.
- Versioned save/load and basic undo/redo.

## Next validation

- Test region generation against complex linework, intersections and narrow gaps.
- Improve stroke fitting, erasing and point insertion or deletion.
- Improve layer tree navigation and drag-and-drop reparenting.
- Measure latency and memory use with large canvases and many layers.
- Add dirty-region rendering and tile-based storage as measurements justify them.
- Improve undo storage and recovery from interrupted saves.

## Selection and effects

- Magic Wand, Select Pen, Select Eraser and Color Range.
- Blur, Pixelate, Noise, Color Halftone and dot screentone.
- Live or manual effect rendering, effect masks, opacity and ordering.
- Expand the Photoshop-inspired adjustments to Levels, Curves, Exposure, Vibrance, Hue/Saturation, Color Balance, Black & White, Photo Filter, Channel Mixer, Color Lookup, Match Color, Replace Color and Equalize.
- Decide whether adjustments should become standalone layers. This remains open.

## Workspace and input

- Improve docking and panel resizing while keeping Lock panels available.
- Refine navigation gestures and shortcut conflict handling.
- Consider saved workspace presets later. This remains optional.

## Export

- Design non-mutating export transformations.
- Evaluate Lua scripting for configurable naming and export rules.
- Full PSD interoperability is outside the current prototype.
