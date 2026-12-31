use crate::{
    model::*,
    raster::{Color, Image},
    render,
};
use eframe::egui::{self, TextureHandle};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Tool {
    Brush,
    Eraser,
    Linework,
    Point,
    Pressure,
    Wand,
    SelectPen,
    SelectEraser,
    ColorRange,
    Gradient,
}

impl Tool {
    pub const ALL: [Self; 10] = [
        Self::Brush,
        Self::Eraser,
        Self::Linework,
        Self::Point,
        Self::Pressure,
        Self::Wand,
        Self::SelectPen,
        Self::SelectEraser,
        Self::ColorRange,
        Self::Gradient,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Brush => "Brush",
            Self::Eraser => "Eraser",
            Self::Linework => "Linework",
            Self::Point => "Edit points",
            Self::Pressure => "Pressure",
            Self::Wand => "Magic wand",
            Self::SelectPen => "Select pen",
            Self::SelectEraser => "Select eraser",
            Self::ColorRange => "Color range",
            Self::Gradient => "Gradient",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Target {
    Content,
    Base,
    Paint,
    Mask,
    EffectMask(usize),
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Action {
    Brush,
    Eraser,
    Linework,
    Point,
    Pressure,
    Wand,
    SelectPen,
    SelectEraser,
    ColorRange,
    Undo,
    Redo,
    Save,
    Mirror,
    ClearSelection,
    Pan,
    Rotate,
    Gradient,
    Zoom,
}

impl Action {
    pub const ALL: [Self; 18] = [
        Self::Brush,
        Self::Eraser,
        Self::Linework,
        Self::Point,
        Self::Pressure,
        Self::Wand,
        Self::SelectPen,
        Self::SelectEraser,
        Self::ColorRange,
        Self::Undo,
        Self::Redo,
        Self::Save,
        Self::Mirror,
        Self::ClearSelection,
        Self::Pan,
        Self::Rotate,
        Self::Gradient,
        Self::Zoom,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Brush => "Brush",
            Self::Eraser => "Eraser",
            Self::Linework => "Linework",
            Self::Point => "Edit points",
            Self::Pressure => "Pressure",
            Self::Wand => "Magic wand",
            Self::SelectPen => "Select pen",
            Self::SelectEraser => "Select eraser",
            Self::ColorRange => "Color range",
            Self::Undo => "Undo",
            Self::Redo => "Redo",
            Self::Save => "Save",
            Self::Mirror => "Mirror",
            Self::ClearSelection => "Clear selection",
            Self::Pan => "Pan canvas",
            Self::Rotate => "Rotate canvas",
            Self::Gradient => "Gradient",
            Self::Zoom => "Zoom canvas",
        }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Binding {
    pub action: Action,
    pub key: String,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum MouseTrigger {
    WheelUp,
    WheelDown,
    Middle,
    Secondary,
}

impl MouseTrigger {
    pub const ALL: [Self; 4] = [
        Self::WheelUp,
        Self::WheelDown,
        Self::Middle,
        Self::Secondary,
    ];
}

#[derive(Clone, Serialize, Deserialize)]
pub struct MouseBinding {
    pub action: Action,
    pub trigger: MouseTrigger,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

fn load_mouse_bindings() -> Vec<MouseBinding> {
    std::fs::read("jdi-mousebindings.bin")
        .ok()
        .and_then(|v| bincode::deserialize(&v).ok())
        .unwrap_or_else(|| {
            [MouseTrigger::WheelUp, MouseTrigger::WheelDown]
                .into_iter()
                .map(|trigger| MouseBinding {
                    action: Action::Zoom,
                    trigger,
                    ctrl: false,
                    shift: false,
                    alt: false,
                })
                .collect()
        })
}

fn defaults() -> Vec<Binding> {
    use Action::*;
    let mut bindings: Vec<Binding> = [
        (Gradient, "G", false, false),
        (Brush, "B", false, false),
        (Eraser, "E", false, false),
        (Linework, "L", false, false),
        (Point, "V", false, false),
        (Pressure, "P", false, false),
        (Wand, "W", false, false),
        (SelectPen, "S", false, false),
        (SelectEraser, "S", false, true),
        (ColorRange, "C", false, false),
        (Undo, "Z", true, false),
        (Redo, "Z", true, true),
        (Save, "S", true, false),
        (Mirror, "H", false, false),
        (ClearSelection, "D", true, false),
    ]
    .into_iter()
    .map(|(action, key, ctrl, shift)| Binding {
        action,
        key: key.into(),
        ctrl,
        shift,
        alt: false,
    })
    .collect();
    bindings.push(Binding {
        action: Pan,
        key: "Space".into(),
        ctrl: false,
        shift: false,
        alt: false,
    });
    bindings.push(Binding {
        action: Rotate,
        key: "Space".into(),
        ctrl: false,
        shift: false,
        alt: true,
    });
    bindings
}

#[derive(Serialize, Deserialize)]
struct InputPreferences {
    stabilization: f32,
    sample_distance: f32,
    sample_interval_ms: f32,
    smooth_zoom: bool,
}

impl Default for InputPreferences {
    fn default() -> Self {
        Self {
            stabilization: 0.0,
            sample_distance: 2.0,
            sample_interval_ms: 8.0,
            smooth_zoom: false,
        }
    }
}

fn load_input_preferences() -> InputPreferences {
    std::fs::read("jdi-input.bin")
        .ok()
        .and_then(|v| bincode::deserialize(&v).ok())
        .unwrap_or_default()
}

#[derive(Serialize, Deserialize)]
struct ViewPreferences {
    show_scrollbars: bool,
    locked: bool,
    layers_left: bool,
    navigator_controls: bool,
}
#[derive(Serialize, Deserialize)]
struct OldViewPreferences {
    show_scrollbars: bool,
    locked: bool,
    layers_left: bool,
}
impl Default for ViewPreferences {
    fn default() -> Self {
        Self {
            show_scrollbars: true,
            locked: false,
            layers_left: true,
            navigator_controls: true,
        }
    }
}
fn load_view_preferences() -> ViewPreferences {
    let Ok(bytes) = std::fs::read("jdi-view.bin") else {
        return ViewPreferences::default();
    };
    bincode::deserialize(&bytes).unwrap_or_else(|_| {
        bincode::deserialize::<OldViewPreferences>(&bytes)
            .map(|p| ViewPreferences {
                show_scrollbars: p.show_scrollbars,
                locked: p.locked,
                layers_left: p.layers_left,
                navigator_controls: true,
            })
            .unwrap_or_default()
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropPosition {
    Above,
    Below,
    Inside,
}

pub enum PendingDocument {
    New,
    Open(PathBuf),
    Close,
}

pub struct HistoryEntry {
    doc: Document,
    preview: Option<Image>,
    thumbnails: HashMap<u64, (TextureHandle, f32)>,
}

pub struct Jdi {
    pub doc: Document,
    pub selected: u64,
    pub selected_layers: HashSet<u64>,
    pub layer_anchor: Option<u64>,
    pub layer_range_base: HashSet<u64>,
    pub thumbnails: HashMap<u64, (TextureHandle, f32)>,
    pub zoom_anchor: Option<(egui::Pos2, [f32; 2])>,
    pub show_scrollbars: bool,
    pub navigator_controls: bool,
    pub layer_drag: Option<u64>,
    pub layer_drop: Option<(u64, DropPosition)>,
    pub rename_ids: Vec<u64>,
    pub rename_text: String,
    pub rename_start: u32,
    pub rename_focus: bool,
    pub color_hsv: [f32; 3],
    pub color_ui_last: Color,
    pub swatches: Vec<crate::color_ui::Swatch>,
    pub swatch_edit: Option<usize>,
    pub swatch_name: String,
    pub swatch_hold: Option<(usize, f64)>,
    pub swatch_drag: Option<usize>,
    pub settings_open: bool,
    pub message_since: Option<(String, f64)>,
    pub cached_preview_ready: bool,
    pub target: Target,
    pub tool: Tool,
    pub color: Color,
    pub size: f32,
    pub gradient_radial: bool,
    pub gradient_stops: Vec<crate::gradient::Stop>,
    pub gradient_start: Option<[f32; 2]>,
    pub stabilization: f32,
    pub sample_distance: f32,
    pub sample_interval_ms: f32,
    pub sample_raw: Option<[f32; 2]>,
    pub sample_time: f64,
    pub smooth_zoom: bool,
    pub zoom_target: f32,
    pub fullscreen: bool,
    pub canvas_rect: Option<egui::Rect>,
    pub tolerance: u8,
    pub sample_merged: bool,
    pub selection: Option<Vec<u8>>,
    pub texture: Option<TextureHandle>,
    pub preview: Option<Image>,
    pub dirty: bool,
    pub dirty_region: Option<crate::raster::PixelRect>,
    pub path: Option<PathBuf>,
    pub undo: Vec<HistoryEntry>,
    pub redo: Vec<HistoryEntry>,
    pub history_limit: usize,
    pub zoom: f32,
    pub rotation: f32,
    pub pan: egui::Vec2,
    pub mirrored: bool,
    pub locked: bool,
    pub layers_left: bool,
    pub effects_open: bool,
    pub shortcuts_open: bool,
    pub new_open: bool,
    pub new_width: u32,
    pub new_height: u32,
    pub pending_base: Option<u64>,
    pub pending_auto: Option<u64>,
    pub modified: bool,
    pub pending_document: Option<PendingDocument>,
    pub allow_close: bool,
    pub message: Option<String>,
    pub bindings: Vec<Binding>,
    pub mouse_bindings: Vec<MouseBinding>,
    pub mouse_draft_action: Action,
    pub mouse_draft_trigger: MouseTrigger,
    pub capture: Option<usize>,
    pub stroke_active: bool,
    pub last: Option<[f32; 2]>,
    pub point_drag: Option<(usize, usize)>,
    pub pressure_start: Option<(f32, f32)>,
    pub nav_last: Option<egui::Pos2>,
    pub dock_drag: Option<bool>,
}

impl Default for Jdi {
    fn default() -> Self {
        let preferences = load_input_preferences();
        let view = load_view_preferences();
        Self {
            doc: Document::new(1024, 768),
            selected: 1,
            selected_layers: HashSet::from([1]),
            layer_anchor: Some(1),
            layer_range_base: HashSet::from([1]),
            thumbnails: HashMap::new(),
            zoom_anchor: None,
            show_scrollbars: view.show_scrollbars,
            navigator_controls: view.navigator_controls,
            layer_drag: None,
            layer_drop: None,
            rename_ids: vec![],
            rename_text: String::new(),
            rename_start: 1,
            rename_focus: false,
            color_hsv: [0.0, 0.0, 0.0],
            color_ui_last: [0; 4],
            swatches: crate::color_ui::load_swatches(),
            swatch_edit: None,
            swatch_name: String::new(),
            swatch_hold: None,
            swatch_drag: None,
            settings_open: false,
            message_since: None,
            cached_preview_ready: false,
            target: Target::Content,
            tool: Tool::Brush,
            color: [35, 35, 40, 255],
            size: 8.0,
            gradient_radial: false,
            gradient_stops: vec![
                crate::gradient::Stop {
                    offset: 0.0,
                    color: [35, 35, 40, 255],
                },
                crate::gradient::Stop {
                    offset: 1.0,
                    color: [35, 35, 40, 0],
                },
            ],
            gradient_start: None,
            stabilization: preferences.stabilization.clamp(0.0, 0.9),
            sample_distance: preferences.sample_distance.clamp(0.5, 20.0),
            sample_interval_ms: preferences.sample_interval_ms.clamp(1.0, 50.0),
            sample_raw: None,
            sample_time: 0.0,
            smooth_zoom: preferences.smooth_zoom,
            zoom_target: 1.0,
            fullscreen: false,
            canvas_rect: None,
            tolerance: 24,
            sample_merged: true,
            selection: None,
            texture: None,
            preview: None,
            dirty: true,
            dirty_region: None,
            path: None,
            undo: Vec::new(),
            redo: Vec::new(),
            history_limit: std::fs::read("jdi-settings.bin")
                .ok()
                .and_then(|b| bincode::deserialize::<usize>(&b).ok())
                .unwrap_or(8)
                .min(32),
            zoom: 1.0,
            rotation: 0.0,
            pan: egui::Vec2::ZERO,
            mirrored: false,
            locked: view.locked,
            layers_left: view.layers_left,
            effects_open: false,
            shortcuts_open: false,
            new_open: false,
            new_width: 1024,
            new_height: 768,
            pending_base: None,
            pending_auto: None,
            modified: false,
            pending_document: None,
            allow_close: false,
            message: None,
            bindings: load_bindings(),
            mouse_bindings: load_mouse_bindings(),
            mouse_draft_action: Action::Pan,
            mouse_draft_trigger: MouseTrigger::Middle,
            capture: None,
            stroke_active: false,
            last: None,
            point_drag: None,
            pressure_start: None,
            nav_last: None,
            dock_drag: None,
        }
    }
}

fn settings_path() -> PathBuf {
    PathBuf::from("jdi-keybindings.bin")
}
fn load_bindings() -> Vec<Binding> {
    std::fs::read(settings_path())
        .ok()
        .and_then(|v| bincode::deserialize(&v).ok())
        .unwrap_or_else(defaults)
}

impl Jdi {
    fn history_entry(&self) -> HistoryEntry {
        HistoryEntry {
            doc: self.doc.clone(),
            thumbnails: self.thumbnails.clone(),
            preview: if !self.dirty && self.selection.is_none() {
                self.preview.clone()
            } else {
                None
            },
        }
    }

    pub fn snapshot(&mut self) {
        self.modified = true;
        self.undo.push(self.history_entry());
        self.redo.clear();
        self.trim_history();
    }

    pub fn trim_history(&mut self) {
        let excess = self.undo.len().saturating_sub(self.history_limit);
        self.undo.drain(..excess);
        let excess = self.redo.len().saturating_sub(self.history_limit);
        self.redo.drain(..excess);
    }

    fn swap_history(&mut self, entry: HistoryEntry) -> HistoryEntry {
        let doc = std::mem::replace(&mut self.doc, entry.doc);
        let preview = if !self.dirty && self.selection.is_none() {
            self.preview.take()
        } else {
            self.preview = None;
            None
        };
        let thumbnails = std::mem::take(&mut self.thumbnails);
        self.repair_selection();
        self.thumbnails = entry.thumbnails;
        if let Some(preview) = entry.preview {
            self.preview = Some(preview);
            self.cached_preview_ready = true;
        }
        HistoryEntry {
            doc,
            preview,
            thumbnails,
        }
    }

    pub fn undo(&mut self) {
        if let Some(previous) = self.undo.pop() {
            self.modified = true;
            let current = self.swap_history(previous);
            self.redo.push(current);
        }
    }
    pub fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.modified = true;
            let current = self.swap_history(next);
            self.undo.push(current);
        }
    }

    pub fn save_app_settings(&mut self) {
        self.trim_history();
        if let Ok(bytes) = bincode::serialize(&self.history_limit)
            && let Err(e) = std::fs::write("jdi-settings.bin", bytes)
        {
            self.message = Some(e.to_string());
        }
    }

    fn repair_selection(&mut self) {
        if self.doc.find(self.selected).is_none() {
            self.selected = self.doc.nodes.last().map_or(0, |n| n.id);
        }
        self.select_only(self.selected);
        self.thumbnails.clear();
        self.target = Target::Content;
        self.selection = None;
        self.invalidate_all();
    }

    pub fn add(&mut self, kind: &str) {
        self.snapshot();
        let id = self.doc.allocate_id();
        let (w, h) = (self.doc.width, self.doc.height);
        let (name, content) = match kind {
            "Hybrid" => (
                "Hybrid",
                Content::Hybrid(Hybrid {
                    strokes: vec![],
                    base: Image::new(w, h, [0; 4]),
                    paint: Image::new(w, h, [0; 4]),
                    base_color: [255, 255, 255, 255],
                    automatic: true,
                    gap: 5.0,
                    clip_mode: ClipMode::Both,
                }),
            ),
            "Group" => ("Group", Content::Group(vec![])),
            _ => ("Layer", Content::Raster(Image::new(w, h, [0; 4]))),
        };
        let node = Node::new(id, format!("{name} {id}"), content);
        if let Some(Node {
            content: Content::Group(children),
            ..
        }) = self.doc.find_mut(self.selected)
        {
            children.push(node);
        } else if let Some(siblings) = self.doc.siblings_mut(self.selected) {
            let index = siblings
                .iter()
                .position(|n| n.id == self.selected)
                .unwrap_or(siblings.len());
            siblings.insert((index + 1).min(siblings.len()), node);
        } else {
            self.doc.nodes.push(node);
        }
        self.select_only(id);
        self.target = Target::Content;
        if kind == "Hybrid" {
            self.tool = Tool::Linework;
        }
        self.invalidate_all();
    }

    pub fn delete(&mut self) {
        if self.doc.find(self.selected).is_none() {
            return;
        }
        self.snapshot();
        fn remove(nodes: &mut Vec<Node>, ids: &HashSet<u64>) {
            nodes.retain(|n| !ids.contains(&n.id));
            for n in nodes {
                if let Content::Group(children) = &mut n.content {
                    remove(children, ids);
                }
            }
        }
        remove(&mut self.doc.nodes, &self.selected_layers);
        self.select_only(self.doc.nodes.last().map_or(0, |n| n.id));
        self.target = Target::Content;
        self.invalidate_all();
    }

    pub fn move_layer(&mut self, up: bool) {
        fn reorder(nodes: &mut [Node], ids: &HashSet<u64>, up: bool) {
            if up {
                for i in (1..nodes.len()).rev() {
                    if ids.contains(&nodes[i - 1].id) && !ids.contains(&nodes[i].id) {
                        nodes.swap(i - 1, i);
                    }
                }
            } else {
                for i in 1..nodes.len() {
                    if ids.contains(&nodes[i].id) && !ids.contains(&nodes[i - 1].id) {
                        nodes.swap(i - 1, i);
                    }
                }
            }
            for n in nodes {
                if let Content::Group(children) = &mut n.content {
                    reorder(children, ids, up);
                }
            }
        }
        self.snapshot();
        reorder(&mut self.doc.nodes, &self.selected_layers, up);
        self.invalidate_all();
    }

    pub fn select_only(&mut self, id: u64) {
        self.selected = id;
        self.selected_layers.clear();
        if id != 0 {
            self.selected_layers.insert(id);
        }
        self.layer_anchor = (id != 0).then_some(id);
        self.layer_range_base = self.selected_layers.clone();
    }

    pub fn select_layer(&mut self, id: u64, ctrl: bool, shift: bool) {
        fn flatten(nodes: &[Node], out: &mut Vec<(u64, bool)>) {
            for n in nodes.iter().rev() {
                out.push((n.id, matches!(n.content, Content::Group(_))));
                if let Content::Group(children) = &n.content {
                    flatten(children, out);
                }
            }
        }
        if shift {
            let mut rows = vec![];
            flatten(&self.doc.nodes, &mut rows);
            if let (Some(a), Some(b)) = (
                rows.iter().position(|r| Some(r.0) == self.layer_anchor),
                rows.iter().position(|r| r.0 == id),
            ) {
                let group = rows[a].1;
                self.selected_layers = if ctrl {
                    self.selected_layers.clone()
                } else {
                    self.layer_range_base.clone()
                };
                for &(row, is_group) in &rows[a.min(b)..=a.max(b)] {
                    if is_group == group {
                        self.selected_layers.insert(row);
                    }
                }
                self.selected = if rows[b].1 == group { id } else { rows[a].0 };
            }
        } else if ctrl {
            let is_group = |n: &Node| matches!(n.content, Content::Group(_));
            if let (Some(a), Some(b)) = (self.doc.find(self.selected), self.doc.find(id))
                && is_group(a) != is_group(b)
            {
                self.select_only(id);
                self.target = Target::Content;
                return;
            }
            if !self.selected_layers.remove(&id) {
                self.selected_layers.insert(id);
            }
            if self.selected_layers.is_empty() {
                self.selected_layers.insert(id);
            }
            self.selected = if self.selected_layers.contains(&id) {
                id
            } else {
                *self.selected_layers.iter().min().unwrap()
            };
            self.layer_anchor = Some(id);
            self.layer_range_base = self.selected_layers.clone();
        } else {
            self.select_only(id);
        }
        self.target = Target::Content;
    }

    pub fn begin_rename(&mut self) {
        fn ordered(nodes: &[Node], ids: &HashSet<u64>, out: &mut Vec<u64>) {
            for n in nodes.iter().rev() {
                if ids.contains(&n.id) {
                    out.push(n.id);
                }
                if let Content::Group(children) = &n.content {
                    ordered(children, ids, out);
                }
            }
        }
        let mut ids = vec![];
        ordered(&self.doc.nodes, &self.selected_layers, &mut ids);
        if ids.is_empty() {
            return;
        }
        let name = self.doc.find(ids[0]).map_or("Layer", |n| n.name.as_str());
        self.rename_text = if ids.len() > 1 {
            let prefix =
                name.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ' || c == '_');
            if prefix.is_empty() {
                "Layer".into()
            } else {
                prefix.into()
            }
        } else {
            name.into()
        };
        self.rename_ids = ids;
        self.rename_start = 1;
        self.rename_focus = true;
    }

    pub fn apply_rename(&mut self) {
        if self.rename_text.trim().is_empty() || self.rename_ids.is_empty() {
            return;
        }
        self.snapshot();
        let multiple = self.rename_ids.len() > 1;
        for (i, id) in self.rename_ids.clone().into_iter().enumerate() {
            if let Some(n) = self.doc.find_mut(id) {
                n.name = if multiple {
                    format!(
                        "{} {}",
                        self.rename_text.trim(),
                        self.rename_start as usize + i
                    )
                } else {
                    self.rename_text.trim().into()
                };
            }
        }
        self.rename_ids.clear();
    }

    pub fn drop_layers(&mut self, target: u64, position: DropPosition) {
        fn contains(n: &Node, id: u64) -> bool {
            n.id == id
                || match &n.content {
                    Content::Group(c) => c.iter().any(|v| contains(v, id)),
                    _ => false,
                }
        }
        if self
            .selected_layers
            .iter()
            .filter_map(|id| self.doc.find(*id))
            .any(|n| contains(n, target))
        {
            return;
        }
        if self.doc.find(target).is_none()
            || (position == DropPosition::Inside
                && !matches!(
                    self.doc.find(target).map(|n| &n.content),
                    Some(Content::Group(_))
                ))
        {
            return;
        }
        fn extract(nodes: &mut Vec<Node>, ids: &HashSet<u64>, out: &mut Vec<Node>) {
            let mut i = 0;
            while i < nodes.len() {
                if ids.contains(&nodes[i].id) {
                    out.push(nodes.remove(i));
                } else {
                    if let Content::Group(c) = &mut nodes[i].content {
                        extract(c, ids, out);
                    }
                    i += 1;
                }
            }
        }
        self.snapshot();
        let mut moved = vec![];
        extract(&mut self.doc.nodes, &self.selected_layers, &mut moved);
        if position == DropPosition::Inside {
            if let Some(Node {
                content: Content::Group(c),
                ..
            }) = self.doc.find_mut(target)
            {
                c.extend(moved);
            }
        } else if let Some(nodes) = self.doc.siblings_mut(target) {
            let i = nodes.iter().position(|n| n.id == target).unwrap();
            let at = if position == DropPosition::Above {
                i + 1
            } else {
                i
            };
            nodes.splice(at..at, moved);
        }
        self.invalidate_all();
    }

    pub fn move_into(&mut self, group: u64) {
        fn contains(node: &Node, id: u64) -> bool {
            node.id == id
                || match &node.content {
                    Content::Group(children) => children.iter().any(|child| contains(child, id)),
                    _ => false,
                }
        }
        if !matches!(
            self.doc.find(group).map(|n| &n.content),
            Some(Content::Group(_))
        ) {
            return;
        }
        if self
            .selected_layers
            .iter()
            .filter_map(|id| self.doc.find(*id))
            .any(|n| contains(n, group))
        {
            return;
        }
        fn extract(nodes: &mut Vec<Node>, selected: &HashSet<u64>, out: &mut Vec<Node>) {
            let mut i = 0;
            while i < nodes.len() {
                if selected.contains(&nodes[i].id) {
                    out.push(nodes.remove(i));
                } else {
                    if let Content::Group(children) = &mut nodes[i].content {
                        extract(children, selected, out);
                    }
                    i += 1;
                }
            }
        }
        self.snapshot();
        let mut moved = vec![];
        extract(&mut self.doc.nodes, &self.selected_layers, &mut moved);
        if let Some(Node {
            content: Content::Group(children),
            ..
        }) = self.doc.find_mut(group)
        {
            children.extend(moved);
        }
        self.invalidate_all();
    }

    pub fn move_out(&mut self) {
        fn lift(nodes: &mut Vec<Node>, selected: &HashSet<u64>) -> bool {
            let mut changed = false;
            let mut i = 0;
            while i < nodes.len() {
                if selected.contains(&nodes[i].id) {
                    i += 1;
                    continue;
                }
                let mut moved = vec![];
                if let Content::Group(children) = &mut nodes[i].content {
                    changed |= lift(children, selected);
                    let mut j = 0;
                    while j < children.len() {
                        if selected.contains(&children[j].id) {
                            moved.push(children.remove(j));
                        } else {
                            j += 1;
                        }
                    }
                }
                let count = moved.len();
                if count > 0 {
                    nodes.splice(i + 1..i + 1, moved);
                    changed = true;
                }
                i += count + 1;
            }
            changed
        }
        self.snapshot();
        if lift(&mut self.doc.nodes, &self.selected_layers) {
            self.invalidate_all();
        } else {
            self.undo.pop();
        }
    }

    pub fn save(&mut self, choose: bool) {
        let path = if choose || self.path.is_none() {
            rfd::FileDialog::new()
                .add_filter("JDI document", &["jdi"])
                .set_file_name("Untitled.jdi")
                .save_file()
        } else {
            self.path.clone()
        };
        if let Some(path) = path {
            match self.doc.save(&path) {
                Ok(()) => {
                    self.path = Some(path);
                    self.modified = false;
                }
                Err(e) => self.message = Some(e),
            }
        }
    }

    pub fn open(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("JDI document", &["jdi"])
            .pick_file()
        {
            if self.modified {
                self.pending_document = Some(PendingDocument::Open(path));
            } else {
                self.load_path(path);
            }
        }
    }

    pub fn load_path(&mut self, path: PathBuf) {
        match Document::load(&path) {
            Ok(doc) => {
                self.doc = doc;
                self.path = Some(path);
                self.undo.clear();
                self.redo.clear();
                self.modified = false;
                self.repair_selection();
                self.reset_view();
            }
            Err(e) => self.message = Some(e),
        }
    }

    pub fn create_document(&mut self) {
        self.doc = Document::new(self.new_width, self.new_height);
        self.select_only(1);
        self.thumbnails.clear();
        self.path = None;
        self.undo.clear();
        self.redo.clear();
        self.selection = None;
        self.target = Target::Content;
        self.invalidate_all();
        self.modified = false;
        self.reset_view();
    }

    pub fn finish_pending(&mut self, ctx: &egui::Context) {
        match self.pending_document.take() {
            Some(PendingDocument::New) => self.create_document(),
            Some(PendingDocument::Open(path)) => self.load_path(path),
            Some(PendingDocument::Close) => {
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            None => {}
        }
    }

    pub fn reset_view(&mut self) {
        self.zoom = 1.0;
        self.zoom_target = 1.0;
        self.zoom_anchor = None;
        self.rotation = 0.0;
        self.pan = egui::Vec2::ZERO;
        self.mirrored = false;
    }

    pub fn save_view_preferences(&mut self) {
        let p = ViewPreferences {
            show_scrollbars: self.show_scrollbars,
            locked: self.locked,
            layers_left: self.layers_left,
            navigator_controls: self.navigator_controls,
        };
        if let Ok(bytes) = bincode::serialize(&p)
            && let Err(error) = std::fs::write("jdi-view.bin", bytes)
        {
            self.message = Some(error.to_string());
        }
    }

    pub fn save_input_preferences(&mut self) {
        let preferences = InputPreferences {
            stabilization: self.stabilization,
            sample_distance: self.sample_distance,
            sample_interval_ms: self.sample_interval_ms,
            smooth_zoom: self.smooth_zoom,
        };
        if let Ok(bytes) = bincode::serialize(&preferences)
            && let Err(error) = std::fs::write("jdi-input.bin", bytes)
        {
            self.message = Some(error.to_string());
        }
    }

    pub fn invalidate_all(&mut self) {
        self.cached_preview_ready = false;
        if !self.stroke_active {
            self.thumbnails.clear();
        }
        self.dirty = true;
        self.dirty_region = None;
    }

    pub fn invalidate_stroke(&mut self, a: [f32; 2], b: [f32; 2], radius: f32) {
        self.cached_preview_ready = false;
        let Some(rect) =
            crate::raster::PixelRect::around(a, b, radius, self.doc.width, self.doc.height)
        else {
            return;
        };
        if !self.dirty {
            self.dirty_region = Some(rect);
        } else if let Some(previous) = self.dirty_region {
            self.dirty_region = Some(previous.union(rect));
        }
        self.dirty = true;
    }

    pub fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        self.fullscreen = !self.fullscreen;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
    }

    pub fn update_zoom(&mut self, ctx: &egui::Context) {
        if !self.smooth_zoom || (self.zoom - self.zoom_target).abs() < 0.0005 {
            self.zoom = self.zoom_target;
        } else {
            let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.05);
            self.zoom += (self.zoom_target - self.zoom) * (1.0 - (-36.0 * dt).exp());
            ctx.request_repaint();
        }
        self.keep_zoom_anchor();
        if self.zoom == self.zoom_target {
            self.zoom_anchor = None;
        }
    }

    pub fn keep_zoom_anchor(&mut self) {
        if let (Some((screen, doc)), Some(rect)) = (self.zoom_anchor, self.canvas_rect) {
            let fit = (rect.width() / self.doc.width as f32)
                .min(rect.height() / self.doc.height as f32)
                .max(0.01)
                * 0.94;
            let scale = fit * self.zoom;
            let x = (doc[0] - self.doc.width as f32 * 0.5)
                * scale
                * if self.mirrored { -1.0 } else { 1.0 };
            let y = (doc[1] - self.doc.height as f32 * 0.5) * scale;
            let (sin, cos) = self.rotation.sin_cos();
            self.pan = screen - rect.center() - egui::vec2(x * cos - y * sin, x * sin + y * cos);
        }
    }

    pub fn rebuild(&mut self, ctx: &egui::Context) {
        if !self.dirty {
            return;
        }
        if self.cached_preview_ready {
            self.cached_preview_ready = false;
            if let Some(image) = &self.preview {
                let color = egui::ColorImage::from_rgba_unmultiplied(
                    [image.width as usize, image.height as usize],
                    &image.pixels,
                );
                if let Some(texture) = &mut self.texture {
                    texture.set(color, egui::TextureOptions::LINEAR);
                } else {
                    self.texture =
                        Some(ctx.load_texture("document", color, egui::TextureOptions::LINEAR));
                }
                self.dirty = false;
                self.dirty_region = None;
                return;
            }
        }
        let region = self.dirty_region.take().and_then(|rect| {
            if self
                .preview
                .as_ref()
                .is_some_and(|p| p.width == self.doc.width && p.height == self.doc.height)
                && self.texture.is_some()
            {
                crate::region::composite_region(&self.doc.nodes, rect).map(|image| (rect, image))
            } else {
                None
            }
        });
        let tint = |image: &mut crate::raster::Image,
                    selection: Option<&[u8]>,
                    x: u32,
                    y: u32,
                    stride: u32| {
            if let Some(selection) = selection {
                for (i, p) in image.pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    let index = (y as usize + i / image.width as usize) * stride as usize
                        + x as usize
                        + i % image.width as usize;
                    let a = selection[index] as f32 / 255.0 * 0.2;
                    if a > 0.0 {
                        p[0] = (p[0] as f32 * (1.0 - a) + 70.0 * a) as u8;
                        p[1] = (p[1] as f32 * (1.0 - a) + 130.0 * a) as u8;
                        p[2] = (p[2] as f32 * (1.0 - a) + 255.0 * a) as u8;
                    }
                }
            }
        };
        if let Some((rect, mut image)) = region {
            tint(
                &mut image,
                self.selection.as_deref(),
                rect.x,
                rect.y,
                self.doc.width,
            );
            let color = egui::ColorImage::from_rgba_unmultiplied(
                [image.width as usize, image.height as usize],
                &image.pixels,
            );
            if let Some(texture) = &mut self.texture {
                texture.set_partial(
                    [rect.x as usize, rect.y as usize],
                    color,
                    egui::TextureOptions::LINEAR,
                );
            }
            if let Some(preview) = &mut self.preview {
                preview.paste(rect, &image);
            }
        } else {
            let mut image = render::composite(&self.doc.nodes, self.doc.width, self.doc.height);
            tint(&mut image, self.selection.as_deref(), 0, 0, self.doc.width);
            let color = egui::ColorImage::from_rgba_unmultiplied(
                [image.width as usize, image.height as usize],
                &image.pixels,
            );
            if let Some(texture) = &mut self.texture {
                texture.set(color, egui::TextureOptions::LINEAR);
            } else {
                self.texture =
                    Some(ctx.load_texture("document", color, egui::TextureOptions::LINEAR));
            }
            self.preview = Some(image);
        }
        self.dirty = false;
    }

    pub fn run_action(&mut self, action: Action) {
        match action {
            Action::Pan | Action::Rotate | Action::Zoom => {}
            Action::Undo => self.undo(),
            Action::Redo => self.redo(),
            Action::Save => self.save(false),
            Action::Mirror => self.mirrored = !self.mirrored,
            Action::ClearSelection => {
                self.selection = None;
                self.invalidate_all();
            }
            _ => {
                self.tool = match action {
                    Action::Brush => Tool::Brush,
                    Action::Eraser => Tool::Eraser,
                    Action::Linework => Tool::Linework,
                    Action::Point => Tool::Point,
                    Action::Pressure => Tool::Pressure,
                    Action::Wand => Tool::Wand,
                    Action::SelectPen => Tool::SelectPen,
                    Action::SelectEraser => Tool::SelectEraser,
                    Action::ColorRange => Tool::ColorRange,
                    Action::Gradient => Tool::Gradient,
                    _ => unreachable!(),
                }
            }
        }
    }

    pub fn navigation_held(&self, ctx: &egui::Context, action: Action) -> bool {
        ctx.input(|i| {
            self.bindings
                .iter()
                .filter(|b| b.action == action)
                .any(|b| {
                    egui::Key::from_name(&b.key).is_some_and(|key| i.key_down(key))
                        && i.modifiers.ctrl == b.ctrl
                        && i.modifiers.shift == b.shift
                        && i.modifiers.alt == b.alt
                })
        })
    }

    pub fn mouse_action(&self, ctx: &egui::Context, trigger: MouseTrigger) -> Option<Action> {
        ctx.input(|i| {
            self.mouse_bindings
                .iter()
                .find(|b| {
                    b.trigger == trigger
                        && b.ctrl == i.modifiers.ctrl
                        && b.shift == i.modifiers.shift
                        && b.alt == i.modifiers.alt
                })
                .map(|b| b.action)
        })
    }

    pub fn mouse_navigation_held(&self, ctx: &egui::Context, action: Action) -> bool {
        [
            (MouseTrigger::Middle, egui::PointerButton::Middle),
            (MouseTrigger::Secondary, egui::PointerButton::Secondary),
        ]
        .into_iter()
        .any(|(trigger, button)| {
            self.mouse_action(ctx, trigger) == Some(action)
                && ctx.input(|i| i.pointer.button_down(button))
        })
    }

    pub fn save_mouse_bindings(&mut self) {
        if let Ok(bytes) = bincode::serialize(&self.mouse_bindings)
            && let Err(e) = std::fs::write("jdi-mousebindings.bin", bytes)
        {
            self.message = Some(e.to_string());
        }
    }

    pub fn save_bindings(&mut self) {
        if let Ok(bytes) = bincode::serialize(&self.bindings)
            && let Err(e) = std::fs::write(settings_path(), bytes)
        {
            self.message = Some(e.to_string());
        }
    }

    pub fn keyboard(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() && self.capture.is_none() {
            return;
        }
        let events = ctx.input(|i| i.events.clone());
        for event in events {
            if let egui::Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } = event
            {
                let key = format!("{key:?}");
                if key == "F2" && self.capture.is_none() && self.rename_ids.is_empty() {
                    self.begin_rename();
                    continue;
                }
                if let Some(index) = self.capture.take() {
                    if key != "Escape" {
                        if let Some(b) = self.bindings.get_mut(index) {
                            b.key = key;
                            b.ctrl = modifiers.ctrl;
                            b.shift = modifiers.shift;
                            b.alt = modifiers.alt;
                        }
                        if let Ok(bytes) = bincode::serialize(&self.bindings)
                            && let Err(e) = std::fs::write(settings_path(), bytes)
                        {
                            self.message = Some(e.to_string());
                        }
                    } else if self.bindings.get(index).is_some_and(|b| b.key == "Unbound") {
                        self.bindings.remove(index);
                    }
                    continue;
                }
                let action = self
                    .bindings
                    .iter()
                    .find(|b| {
                        b.key == key
                            && b.ctrl == modifiers.ctrl
                            && b.shift == modifiers.shift
                            && b.alt == modifiers.alt
                    })
                    .map(|b| b.action);
                if let Some(action) = action {
                    self.run_action(action);
                }
            }
        }
    }
}

#[cfg(test)]
mod layer_selection_tests {
    use super::*;

    #[test]
    fn shift_after_control_keeps_disjoint_ranges() {
        let mut app = Jdi {
            doc: Document::new(2, 2),
            ..Default::default()
        };
        for id in 2..=7 {
            app.doc.nodes.push(Node::new(
                id,
                format!("Layer {id}"),
                Content::Raster(Image::new(2, 2, [0; 4])),
            ));
        }
        app.doc.nodes.reverse();
        app.doc.next_id = 8;
        app.select_layer(1, false, false);
        app.select_layer(3, false, true);
        app.select_layer(5, true, false);
        app.select_layer(7, false, true);
        assert_eq!(app.selected_layers, HashSet::from([1, 2, 3, 5, 6, 7]));
    }

    #[test]
    fn group_ranges_exclude_layers() {
        let mut app = Jdi {
            doc: Document::new(2, 2),
            ..Default::default()
        };
        app.doc
            .nodes
            .push(Node::new(2, "Group A".into(), Content::Group(vec![])));
        app.doc.nodes.push(Node::new(
            3,
            "Layer".into(),
            Content::Raster(Image::new(2, 2, [0; 4])),
        ));
        app.doc
            .nodes
            .push(Node::new(4, "Group B".into(), Content::Group(vec![])));
        app.select_layer(4, false, false);
        app.select_layer(2, false, true);
        assert_eq!(app.selected_layers, HashSet::from([2, 4]));
    }

    #[test]
    fn cursor_anchor_survives_rotation_and_mirroring() {
        let mut app = Jdi {
            canvas_rect: Some(egui::Rect::from_min_size(
                egui::pos2(20.0, 30.0),
                egui::vec2(800.0, 600.0),
            )),
            rotation: 0.7,
            mirrored: true,
            zoom: 2.5,
            ..Default::default()
        };
        let screen = egui::pos2(410.0, 270.0);
        let doc = [200.0, 350.0];
        app.zoom_anchor = Some((screen, doc));
        app.keep_zoom_anchor();
        let rect = app.canvas_rect.unwrap();
        let fit =
            (rect.width() / app.doc.width as f32).min(rect.height() / app.doc.height as f32) * 0.94;
        let x = -(doc[0] - app.doc.width as f32 * 0.5) * fit * app.zoom;
        let y = (doc[1] - app.doc.height as f32 * 0.5) * fit * app.zoom;
        let (sin, cos) = app.rotation.sin_cos();
        let actual = rect.center() + app.pan + egui::vec2(x * cos - y * sin, x * sin + y * cos);
        assert!(actual.distance(screen) < 0.001);
    }
}

#[cfg(test)]
mod layer_edit_tests {
    use super::*;
    fn fixture() -> Jdi {
        let mut app = Jdi {
            doc: Document::new(2, 2),
            ..Default::default()
        };
        app.doc.nodes.push(Node::new(
            2,
            "Layer 2".into(),
            Content::Raster(Image::new(2, 2, [0; 4])),
        ));
        app.doc
            .nodes
            .push(Node::new(3, "Group".into(), Content::Group(vec![])));
        app.doc.next_id = 4;
        app
    }
    #[test]
    fn drag_into_group_and_back_out() {
        let mut app = fixture();
        app.select_only(2);
        app.drop_layers(3, DropPosition::Inside);
        assert_eq!(app.doc.nodes.len(), 2);
        assert!(matches!(&app.doc.find(3).unwrap().content,Content::Group(c) if c[0].id==2));
        app.drop_layers(1, DropPosition::Below);
        assert_eq!(app.doc.nodes[0].id, 2);
    }
    #[test]
    fn batch_rename_follows_panel_order() {
        let mut app = fixture();
        app.select_only(2);
        app.select_layer(1, false, true);
        app.begin_rename();
        app.rename_text = "Hair".into();
        app.rename_start = 4;
        app.apply_rename();
        assert_eq!(app.doc.find(2).unwrap().name, "Hair 4");
        assert_eq!(app.doc.find(1).unwrap().name, "Hair 5");
    }
    #[test]
    fn cannot_drop_group_into_itself() {
        let mut app = fixture();
        app.select_only(3);
        app.drop_layers(3, DropPosition::Inside);
        assert_eq!(app.doc.nodes.len(), 3);
    }
}

#[cfg(test)]
mod history_preview_tests {
    use super::*;
    #[test]
    fn undo_redo_reuse_cached_preview() {
        let mut app = Jdi {
            doc: Document::new(2, 2),
            ..Default::default()
        };
        let ctx = egui::Context::default();
        app.rebuild(&ctx);
        app.snapshot();
        if let Some(Node {
            content: Content::Raster(image),
            ..
        }) = app.doc.find_mut(1)
        {
            image.blend_pixel(0, 0, [255, 0, 0, 255], 1.0);
        }
        app.invalidate_all();
        app.rebuild(&ctx);
        app.undo();
        assert!(app.cached_preview_ready);
        app.rebuild(&ctx);
        assert_eq!(&app.preview.as_ref().unwrap().pixels[..4], &[0, 0, 0, 0]);
        app.redo();
        assert!(app.cached_preview_ready);
        app.rebuild(&ctx);
        assert_eq!(
            &app.preview.as_ref().unwrap().pixels[..4],
            &[255, 0, 0, 255]
        );
    }
}
