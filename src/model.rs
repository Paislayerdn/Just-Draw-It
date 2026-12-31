use crate::blend::BlendMode;
use crate::raster::{Color, Image, enclosed_regions};
use bincode::Options;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

const MAGIC: &[u8; 8] = b"JDI\0\0\0\0\x02";
const LEGACY_MAGIC: &[u8; 8] = b"JDI\0\0\0\0\x01";
pub const MAX_SIDE: u32 = 4096;

#[derive(Clone, Serialize, Deserialize)]
pub struct Point {
    pub position: [f32; 2],
    pub width: f32,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Stroke {
    pub color: Color,
    pub points: Vec<Point>,
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
pub enum ClipMode {
    Base,
    Outline,
    Both,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Hybrid {
    pub strokes: Vec<Stroke>,
    pub base: Image,
    pub paint: Image,
    pub base_color: Color,
    pub automatic: bool,
    pub gap: f32,
    pub clip_mode: ClipMode,
}

impl Hybrid {
    pub fn regenerate(&mut self) {
        if !self.automatic {
            return;
        }
        let mask = enclosed_regions(self.base.width, self.base.height, &self.strokes, self.gap);
        for (pixel, coverage) in self.base.pixels.as_chunks_mut::<4>().0.iter_mut().zip(mask) {
            pixel.copy_from_slice(&[
                self.base_color[0],
                self.base_color[1],
                self.base_color[2],
                ((self.base_color[3] as u16 * coverage as u16) / 255) as u8,
            ]);
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
pub enum EffectKind {
    ColorHalftone,
    Screentone,
    Blur,
    Pixelate,
    Noise,
    BrightnessContrast,
    Invert,
    Desaturate,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Effect {
    pub kind: EffectKind,
    pub enabled: bool,
    pub live: bool,
    pub opacity: f32,
    pub size: f32,
    pub angle: f32,
    pub spacing: f32,
    pub channels: [bool; 4],
    pub channel_angles: [f32; 4],
    pub mask: Option<Image>,
    pub rendered: Option<Image>,
}

impl Effect {
    pub fn new(kind: EffectKind) -> Self {
        Self {
            kind,
            enabled: true,
            live: true,
            opacity: 1.0,
            size: 5.0,
            angle: 45.0,
            spacing: 8.0,
            channels: [true; 4],
            channel_angles: [15.0, 75.0, 0.0, 45.0],
            mask: None,
            rendered: None,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub enum Content {
    Raster(Image),
    Hybrid(Hybrid),
    Group(Vec<Node>),
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Node {
    pub id: u64,
    pub name: String,
    pub visible: bool,
    pub opacity: f32,
    pub clipped: bool,
    pub mask: Option<Image>,
    pub effects: Vec<Effect>,
    pub content: Content,
    pub blend_mode: BlendMode,
}

impl Node {
    pub fn new(id: u64, name: String, content: Content) -> Self {
        Self {
            id,
            name,
            visible: true,
            opacity: 1.0,
            clipped: false,
            mask: None,
            effects: Vec::new(),
            content,
            blend_mode: BlendMode::Normal,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Document {
    pub width: u32,
    pub height: u32,
    pub nodes: Vec<Node>,
    pub next_id: u64,
}

// The original file format predates per-layer blending.
#[derive(Serialize, Deserialize)]
struct LegacyDocument {
    width: u32,
    height: u32,
    nodes: Vec<LegacyNode>,
    next_id: u64,
}
#[derive(Serialize, Deserialize)]
struct LegacyNode {
    id: u64,
    name: String,
    visible: bool,
    opacity: f32,
    clipped: bool,
    mask: Option<Image>,
    effects: Vec<Effect>,
    content: LegacyContent,
}
#[derive(Serialize, Deserialize)]
enum LegacyContent {
    Raster(Image),
    Hybrid(Hybrid),
    Group(Vec<LegacyNode>),
}
impl From<LegacyNode> for Node {
    fn from(n: LegacyNode) -> Self {
        let content = match n.content {
            LegacyContent::Raster(i) => Content::Raster(i),
            LegacyContent::Hybrid(h) => Content::Hybrid(h),
            LegacyContent::Group(g) => Content::Group(g.into_iter().map(Into::into).collect()),
        };
        Self {
            id: n.id,
            name: n.name,
            visible: n.visible,
            opacity: n.opacity,
            clipped: n.clipped,
            mask: n.mask,
            effects: n.effects,
            content,
            blend_mode: BlendMode::Normal,
        }
    }
}

impl Document {
    pub fn new(width: u32, height: u32) -> Self {
        assert!(width > 0 && height > 0 && width <= MAX_SIDE && height <= MAX_SIDE);
        let layer = Node::new(
            1,
            "Layer 1".into(),
            Content::Raster(Image::new(width, height, [0; 4])),
        );
        Self {
            width,
            height,
            nodes: vec![layer],
            next_id: 2,
        }
    }

    pub fn allocate_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn find(&self, id: u64) -> Option<&Node> {
        fn search(nodes: &[Node], id: u64) -> Option<&Node> {
            for node in nodes {
                if node.id == id {
                    return Some(node);
                }
                if let Content::Group(children) = &node.content
                    && let Some(found) = search(children, id)
                {
                    return Some(found);
                }
            }
            None
        }
        search(&self.nodes, id)
    }

    pub fn find_mut(&mut self, id: u64) -> Option<&mut Node> {
        fn search(nodes: &mut [Node], id: u64) -> Option<&mut Node> {
            for node in nodes {
                if node.id == id {
                    return Some(node);
                }
                if let Content::Group(children) = &mut node.content
                    && let Some(found) = search(children, id)
                {
                    return Some(found);
                }
            }
            None
        }
        search(&mut self.nodes, id)
    }

    pub fn siblings_mut(&mut self, id: u64) -> Option<&mut Vec<Node>> {
        fn search(nodes: &mut Vec<Node>, id: u64) -> Option<&mut Vec<Node>> {
            if nodes.iter().any(|n| n.id == id) {
                return Some(nodes);
            }
            for node in nodes {
                if let Content::Group(children) = &mut node.content
                    && let Some(found) = search(children, id)
                {
                    return Some(found);
                }
            }
            None
        }
        search(&mut self.nodes, id)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let bytes = bincode::serialize(self).map_err(|e| e.to_string())?;
        let mut file = Vec::with_capacity(MAGIC.len() + bytes.len());
        file.extend_from_slice(MAGIC);
        file.extend_from_slice(&bytes);
        let temp = path.with_extension("jdi.tmp");
        fs::write(&temp, file).map_err(|e| e.to_string())?;
        fs::rename(&temp, path).map_err(|e| format!("Could not replace file: {e}"))
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let metadata = fs::metadata(path).map_err(|e| e.to_string())?;
        if metadata.len() > 1_073_741_824 {
            return Err("Document exceeds the 1 GiB limit".into());
        }
        let bytes = fs::read(path).map_err(|e| e.to_string())?;
        let options = bincode::DefaultOptions::new()
            .with_fixint_encoding()
            .with_limit(1_073_741_824)
            .reject_trailing_bytes();
        let doc: Self = if bytes.starts_with(MAGIC) {
            options
                .deserialize(&bytes[MAGIC.len()..])
                .map_err(|e| e.to_string())?
        } else if bytes.starts_with(LEGACY_MAGIC) {
            let old: LegacyDocument = options
                .deserialize(&bytes[LEGACY_MAGIC.len()..])
                .map_err(|e| e.to_string())?;
            Self {
                width: old.width,
                height: old.height,
                next_id: old.next_id,
                nodes: old.nodes.into_iter().map(Into::into).collect(),
            }
        } else {
            return Err("Unsupported JDI file version".into());
        };
        doc.validate()?;
        Ok(doc)
    }

    fn validate(&self) -> Result<(), String> {
        if self.width == 0 || self.height == 0 || self.width > MAX_SIDE || self.height > MAX_SIDE {
            return Err("Invalid document dimensions".into());
        }
        fn check(
            nodes: &[Node],
            w: u32,
            h: u32,
            depth: usize,
            ids: &mut std::collections::HashSet<u64>,
        ) -> bool {
            if depth > 64 {
                return false;
            }
            nodes.iter().all(|n| {
                if !ids.insert(n.id) || n.mask.as_ref().is_some_and(|m| !m.valid(w, h)) {
                    return false;
                }
                if n.effects.iter().any(|e| {
                    e.mask.as_ref().is_some_and(|m| !m.valid(w, h))
                        || e.rendered.as_ref().is_some_and(|m| !m.valid(w, h))
                }) {
                    return false;
                }
                match &n.content {
                    Content::Raster(i) => i.valid(w, h),
                    Content::Hybrid(hybrid) => {
                        hybrid.base.valid(w, h)
                            && hybrid.paint.valid(w, h)
                            && hybrid.strokes.iter().all(|s| {
                                s.points.iter().all(|p| {
                                    p.position.iter().all(|v| v.is_finite())
                                        && p.width.is_finite()
                                        && p.width > 0.0
                                        && p.width <= 512.0
                                })
                            })
                    }
                    Content::Group(children) => check(children, w, h, depth + 1, ids),
                }
            })
        }
        let mut ids = std::collections::HashSet::new();
        if !check(&self.nodes, self.width, self.height, 0, &mut ids)
            || ids.iter().any(|id| *id >= self.next_id)
        {
            return Err("Invalid document structure".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_base_survives_regeneration() {
        let mut h = Hybrid {
            strokes: vec![],
            base: Image::new(8, 8, [1, 2, 3, 255]),
            paint: Image::new(8, 8, [0; 4]),
            base_color: [255; 4],
            automatic: false,
            gap: 4.0,
            clip_mode: ClipMode::Both,
        };
        let before = h.base.clone();
        h.regenerate();
        assert!(h.base == before);
    }

    #[test]
    fn file_round_trip_preserves_nested_names_and_masks() {
        let mut doc = Document::new(12, 10);
        let mut group = Node::new(2, "Hair".into(), Content::Group(vec![doc.nodes.remove(0)]));
        group.mask = Some(Image::new(12, 10, [128, 128, 128, 255]));
        doc.nodes.push(group);
        doc.next_id = 3;
        let path = std::env::temp_dir().join(format!("jdi-test-{}.jdi", std::process::id()));
        doc.save(&path).unwrap();
        let loaded = Document::load(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(loaded.nodes[0].name, "Hair");
        assert_eq!(loaded.find(1).unwrap().name, "Layer 1");
        assert_eq!(loaded.nodes[0].mask.as_ref().unwrap().pixels[0], 128);
    }

    #[test]
    fn binary_round_trip() {
        let doc = Document::new(8, 8);
        let bytes = bincode::serialize(&doc).unwrap();
        let decoded: Document = bincode::deserialize(&bytes).unwrap();
        assert!(decoded.validate().is_ok());
        assert_eq!(decoded.nodes[0].name, "Layer 1");
    }
}

#[cfg(test)]
mod migration_tests {
    use super::*;
    #[test]
    fn original_file_loads_with_normal_blending() {
        let old = LegacyDocument {
            width: 2,
            height: 2,
            next_id: 3,
            nodes: vec![LegacyNode {
                id: 2,
                name: "Group".into(),
                visible: true,
                opacity: 1.0,
                clipped: false,
                mask: None,
                effects: vec![],
                content: LegacyContent::Group(vec![LegacyNode {
                    id: 1,
                    name: "Paint".into(),
                    visible: true,
                    opacity: 1.0,
                    clipped: false,
                    mask: None,
                    effects: vec![],
                    content: LegacyContent::Raster(Image::new(2, 2, [1, 2, 3, 255])),
                }]),
            }],
        };
        let mut bytes = LEGACY_MAGIC.to_vec();
        bytes.extend(bincode::serialize(&old).unwrap());
        let path = std::env::temp_dir().join(format!("jdi-legacy-test-{}.jdi", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        let doc = Document::load(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(doc.find(1).unwrap().blend_mode, BlendMode::Normal);
        assert_eq!(doc.find(2).unwrap().name, "Group");
    }
}
