# Just Draw It

JDI is a private Windows illustration application prototype built in Rust. Its central feature is a hybrid layer with editable linework, an automatically generated base colour and an additional paint component.

## Run

Install the stable Rust MSVC toolchain and the Visual Studio C++ desktop build tools with a Windows SDK. From the project folder run

    cargo run --release

For development, use `cargo run`. Run `cargo test` for automated tests and `cargo fmt --check` to check formatting.

## First drawing

1. Add a Hybrid layer in the Layers panel.
2. Select Outline and draw connected strokes. Enclosed regions receive the base colour when you finish a stroke.
3. Use Edit points or Pressure to adjust existing points. Drag vertically with Pressure to change the point width.
4. Add a raster layer immediately above the hybrid and enable Clip to hybrid below for shading.
5. Select Base to paint the generated base manually. JDI asks before disabling automatic generation.

Settings contains undo history length, keyboard and mouse shortcuts, and input sampling controls. Notifications appear in the centre of the application window.

The canvas supports Space and drag for pan, scroll to zoom around the cursor, and Alt + Space and drag for rotation. H mirrors the view. Keyboard and mouse shortcuts can be edited under Settings > Keyboard and mouse shortcuts. Multiple bindings can be assigned to an action. Use View > Lock panels to prevent moving the panels. Drag the Navigator or Colour heading to swap panel sides when unlocked.

## Drawing and view settings

- Settings > Input > Point distance controls the distance in document pixels between samples.
- Settings > Input > Max interval controls how long moving input may wait before sampling. A point is accepted when either threshold is reached. Sampling follows the input events delivered by the window system.
- The Stabilizer control smooths movement. It defaults to zero to minimize lag.
- View > Interpolated zoom enables animated zoom. Instant zoom is the default.
- F11 toggles native borderless fullscreen. JDI's menus and controls remain visible.
- View > Canvas scrollbars shows draggable horizontal and vertical controls when the enlarged canvas exceeds the viewport.
- The colour panel provides a hue wheel, saturation and value controls, and HSV sliders. The swatch grid starts with 3 rows of 12 slots. Click an empty slot or + to save the current colour. Left-click a colour to use it. Right-click for naming, replacement and removal. Hold a swatch and drag it to another slot to move it.
- View > Navigator controls shows zoom and rotation sliders and numeric inputs below the preview. Canvas scrollbars remain visible when enabled in View, including when the entire canvas fits. Click or drag to reposition the canvas and double-click to reset the view.

## Layers

Each layer has a blend mode and opacity. Pass Through is available for groups. Select layers with Ctrl-click or Shift-click. Ctrl-click followed by Shift-click adds a range to the existing selection. Groups and individual layers are selected separately. Move and delete commands act on the selection. Drag rows above or below another row to reorder them. Drop in the middle of a group to place the selection inside it. F2 opens renaming. For multiple layers, enter a prefix and starting number to name them in panel order.

Clipping is a layer property for raster layers, hybrids and groups. Consecutive clipped layers use the first unclipped layer below them as their base. Turning Clipping off on a middle layer makes it the base for clipped layers above it.

Layer thumbnails fit the nontransparent pixel bounds into a square preview while preserving the artwork's aspect ratio. The layer panel shows the selected layer's name and mode, followed by opacity and ordering controls.

## Gradients

Choose Gradient, select Linear or Radial, and edit the colour stops in the tools panel. Drag across the canvas to apply the gradient to the selected paint component. Put the gradient on a raster layer clipped to the hybrid for shading.

## Effects

Open Effects for the selected layer. Effects can be enabled, reordered, masked and blended with opacity. Live rendering updates the effect as content changes. For a manual effect, use Render all effects for the selected layer, or Render effects on all layers for the whole document.

## Project status

This is an early prototype. See [architecture](docs/architecture.md) and [roadmap](docs/roadmap.md) for implementation limits and planned work. Save files use the .jdi extension. The format is experimental and should not yet be treated as a permanent archive.

## Formatting

Rust uses rustfmt with four spaces. EditorConfig applies indentation across editors. The included VS Code workspace settings enable format on save with rust-analyzer for Rust. Run `cargo fmt` before committing.
