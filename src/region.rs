use crate::model::{Content, Effect, EffectKind, Hybrid, Node, Point, Stroke};
use crate::raster::{Image, PixelRect};

fn crop_strokes(strokes: &[Stroke], rect: PixelRect) -> Vec<Stroke> {
    let shift = |p: &Point| Point {
        position: [p.position[0] - rect.x as f32, p.position[1] - rect.y as f32],
        width: p.width,
    };
    let mut result = Vec::new();
    for stroke in strokes {
        if stroke.points.len() == 1 {
            let p = &stroke.points[0];
            if rect.intersects_segment(p.position, p.position, p.width * 0.5 + 2.0) {
                result.push(Stroke {
                    color: stroke.color,
                    points: vec![shift(p)],
                });
            }
            continue;
        }
        let mut run: Vec<Point> = Vec::new();
        for pair in stroke.points.windows(2) {
            let radius = pair[0].width.max(pair[1].width) * 0.5 + 2.0;
            if rect.intersects_segment(pair[0].position, pair[1].position, radius) {
                if run.is_empty() {
                    run.push(shift(&pair[0]));
                }
                run.push(shift(&pair[1]));
            } else if !run.is_empty() {
                result.push(Stroke {
                    color: stroke.color,
                    points: std::mem::take(&mut run),
                });
            }
        }
        if !run.is_empty() {
            result.push(Stroke {
                color: stroke.color,
                points: run,
            });
        }
    }
    result
}

fn crop_nodes(nodes: &[Node], rect: PixelRect) -> Option<Vec<Node>> {
    nodes
        .iter()
        .map(|node| {
            if node.blend_mode == crate::blend::BlendMode::Dissolve {
                return None;
            }
            // Neighborhood filters and document-coordinate patterns need the full renderer.
            if node.effects.iter().any(|e| {
                e.enabled
                    && !matches!(
                        e.kind,
                        EffectKind::Invert
                            | EffectKind::Desaturate
                            | EffectKind::BrightnessContrast
                    )
            }) {
                return None;
            }
            let content = match &node.content {
                Content::Raster(image) => Content::Raster(image.crop(rect)),
                Content::Group(children) => Content::Group(crop_nodes(children, rect)?),
                Content::Hybrid(h) => Content::Hybrid(Hybrid {
                    strokes: crop_strokes(&h.strokes, rect),
                    base: h.base.crop(rect),
                    paint: h.paint.crop(rect),
                    base_color: h.base_color,
                    automatic: false,
                    gap: h.gap,
                    clip_mode: h.clip_mode,
                }),
            };
            Some(Node {
                id: node.id,
                name: node.name.clone(),
                visible: node.visible,
                opacity: node.opacity,
                clipped: node.clipped,
                mask: node.mask.as_ref().map(|m| m.crop(rect)),
                effects: node
                    .effects
                    .iter()
                    .filter(|e| e.enabled)
                    .map(|e| Effect {
                        kind: e.kind,
                        enabled: e.enabled,
                        live: e.live,
                        opacity: e.opacity,
                        size: e.size,
                        angle: e.angle,
                        spacing: e.spacing,
                        channels: e.channels,
                        channel_angles: e.channel_angles,
                        mask: e.mask.as_ref().map(|m| m.crop(rect)),
                        rendered: e.rendered.as_ref().map(|m| m.crop(rect)),
                    })
                    .collect(),
                content,
                blend_mode: node.blend_mode,
            })
        })
        .collect()
}

pub fn composite_region(nodes: &[Node], rect: PixelRect) -> Option<Image> {
    let cropped = crop_nodes(nodes, rect)?;
    Some(crate::render::composite(&cropped, rect.width, rect.height))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hybrid_region_and_local_effect_match_full() {
        let h = Hybrid {
            strokes: vec![Stroke {
                color: [20, 40, 60, 255],
                points: vec![
                    Point {
                        position: [2.0, 3.0],
                        width: 3.0,
                    },
                    Point {
                        position: [25.0, 16.0],
                        width: 5.0,
                    },
                ],
            }],
            base: Image::new(30, 20, [0; 4]),
            paint: Image::new(30, 20, [0; 4]),
            base_color: [255; 4],
            automatic: false,
            gap: 0.0,
            clip_mode: crate::model::ClipMode::Both,
        };
        let mut node = Node::new(1, "Hybrid".into(), Content::Hybrid(h));
        node.effects.push(Effect::new(EffectKind::Invert));
        let nodes = [node];
        let rect = PixelRect {
            x: 5,
            y: 4,
            width: 12,
            height: 9,
        };
        let full = crate::render::composite(&nodes, 30, 20).crop(rect);
        let partial = composite_region(&nodes, rect).unwrap();
        for (a, b) in full.pixels.iter().zip(partial.pixels) {
            assert!(a.abs_diff(b) <= 1, "{a} != {b}");
        }
    }

    #[test]
    #[ignore = "Manual CPU benchmark"]
    fn benchmark_small_update() {
        let nodes: Vec<_> = (0..3)
            .map(|id| {
                Node::new(
                    id,
                    format!("Layer {id}"),
                    Content::Raster(Image::new(1024, 768, [80, 100, 120, 128])),
                )
            })
            .collect();
        let rect = PixelRect {
            x: 400,
            y: 300,
            width: 48,
            height: 48,
        };
        let start = std::time::Instant::now();
        for _ in 0..10 {
            std::hint::black_box(crate::render::composite(&nodes, 1024, 768));
        }
        let full = start.elapsed();
        let start = std::time::Instant::now();
        for _ in 0..10 {
            std::hint::black_box(composite_region(&nodes, rect).unwrap());
        }
        let partial = start.elapsed();
        println!("10 full composites: {full:?}; 10 region composites: {partial:?}");
    }

    #[test]
    fn region_matches_full_composite() {
        let mut image = Image::new(30, 20, [0; 4]);
        image.segment([2.0, 3.0], [26.0, 15.0], 4.0, 4.0, [255, 0, 0, 255]);
        let nodes = vec![Node::new(1, "Paint".into(), Content::Raster(image))];
        let rect = PixelRect {
            x: 5,
            y: 4,
            width: 12,
            height: 9,
        };
        let full = crate::render::composite(&nodes, 30, 20).crop(rect);
        assert!(composite_region(&nodes, rect).unwrap() == full);
    }
}
