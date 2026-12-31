# Architecture

## Direction

JDI is a Windows desktop application. Rust owns the document model, drawing, compositing and persistence. The UI uses eframe and egui with the native Glow backend. The interface runs in a native window without a browser runtime.

The UI investigation considered egui, Slint and direct Windows UI bindings. egui was chosen for a small initial integration and immediate-mode controls. Slint offers a declarative UI and multiple renderers, but introduces a separate UI language and licensing considerations. Direct Windows bindings offer deeper platform integration at the cost of more application code.

References

- [eframe](https://docs.rs/eframe/latest/eframe/)
- [Slint renderers](https://docs.slint.dev/latest/docs/slint/guide/backends-and-renderers/backends_and_renderers/)
- [Windows Rust bindings](https://github.com/microsoft/windows-rs)
- [tiny-skia](https://docs.rs/tiny-skia/latest/tiny_skia/)
- [lyon](https://docs.rs/lyon/latest/lyon/)

## Modules

- `model` owns the document tree, hybrid components, masks, effects and native serialization.
- `raster` owns pixel blending, brush stamps and enclosed-region detection.
- `render` composites the tree and applies effects.
- `blend` implements per-layer blend modes.
- `layer_ui` caches cropped layer thumbnails and draws layer rows.
- `color_ui` implements HSV controls and persistent named swatches.
- `app` manages commands, history, tool state and the texture cache.
- `gradient` samples and applies linear and radial gradients.
- `canvas` maps pointer input through the view transform and handles drawing.
- `panels` provides the compact layer, tool and settings interface.

Layer order is bottom to top in storage. Groups contain their own ordered children. Layer names remain unchanged by rendering or future export. A clipped layer inherits the nearest underlying hybrid's clipping mode within its group. Base, Outline and Both use the corresponding alpha shapes.

## Hybrid geometry

The first implementation stores editable sampled vector strokes with a width at every point. It renders variable-width strokes using interpolated circular stamps. This supports moving existing points and changing their weights. Curve fitting and efficient path tessellation remain future work.

Automatic base generation rasterizes a temporary boundary, connects nearby endpoints virtually within the configured distance and flood-fills the exterior. All remaining enclosed regions receive one base colour. The virtual connections do not alter the stored vector strokes. The base is regenerated after a linework edit finishes. Manual base editing requires confirmation and disables automatic generation.

This approach is resolution-dependent and can misclassify narrow gaps or boundaries touching the canvas edge. A geometric region solver or a higher-resolution boundary pass should be evaluated with real drawings.

## Rendering and effects

The Gradient tool paints linear or radial gradients with editable colour stops into the selected bitmap component. The result is rasterized when applied.

The first renderer uses CPU pixel buffers and straight-alpha compositing. egui uploads the resulting image to a native graphics texture. This keeps behavior inspectable while the document model settles. The renderer updates a dirty rectangle and uploads only that texture region during brush and linework drawing. Effects that need neighboring pixels or document coordinates currently fall back to a full composite. Local adjustments can use the partial path. Tile storage and GPU compositing remain future work.

Effects are stored in order on each node. Live effects are computed when the image changes. Manual effects retain their last rendered output until explicitly rendered. Effects can have editable masks and opacity. Halftone and screentone patterns use document coordinates so they follow canvas transforms.

## Persistence

The experimental JDI file begins with a versioned signature followed by a bincode payload. It preserves the document tree, names, strokes, base and paint pixels, masks and effect settings. Loading validates dimensions and component sizes. Saving writes a temporary file before replacing the destination. Future versions need migrations and a chunked format for large documents.

## Export

PSD interoperability and Lua are deferred. Future export transformations may split a hybrid named Ahoge into AhogeOutline and AhogeBase and prefix groups with G_. Export must leave the native document unchanged.

## Input and display

The interface uses square widget corners and rectangular slider handles. The navigator fits the document into its available area without changing its aspect ratio.

Mouse movement events are processed in order. Distance and elapsed time control when a new sample is accepted, and stabilization is optional. The interval is limited by the input events and frame timing provided by egui. Instant zoom is the default. Optional interpolation eases toward the zoom target.

F11 uses the native borderless fullscreen transition while keeping JDI's menu and controls visible. Zoom anchors to the pointer, including during interpolation. Optional scrollbars appear when the rotated canvas bounds exceed the viewport.

The version 2 document format stores blend modes. Version 1 files load with Normal blending. Pass Through groups share their backdrop with children when the group has no effects or clipping. Groups with effects or clipping currently use isolated compositing.
