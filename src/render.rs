use crate::model::{ClipMode, Content, Effect, EffectKind, Node};
use crate::raster::Image;

pub fn outlines(strokes: &[crate::model::Stroke], width: u32, height: u32) -> Image {
    let mut image = Image::new(width, height, [0; 4]);
    for stroke in strokes {
        if let Some(first) = stroke.points.first() {
            image.dab(
                first.position[0],
                first.position[1],
                first.width,
                stroke.color,
            );
        }
        for pair in stroke.points.windows(2) {
            image.segment(
                pair[0].position,
                pair[1].position,
                pair[0].width,
                pair[1].width,
                stroke.color,
            );
        }
    }
    image
}

pub(crate) fn content_image(node: &Node, width: u32, height: u32) -> Image {
    match &node.content {
        Content::Raster(image) => image.clone(),
        Content::Hybrid(h) => {
            let mut image = h.base.clone();
            image.composite(&h.paint, None, 1.0);
            image.composite(&outlines(&h.strokes, width, height), None, 1.0);
            image
        }
        Content::Group(children) => composite(children, width, height),
    }
}

fn clip_shape(node: &Node, width: u32, height: u32) -> Option<Vec<u8>> {
    let mut alpha = if let Content::Hybrid(h) = &node.content {
        let base = h.base.alpha();
        if h.clip_mode == ClipMode::Base {
            base
        } else {
            let outline = outlines(&h.strokes, width, height).alpha();
            if h.clip_mode == ClipMode::Outline {
                outline
            } else {
                base.iter()
                    .zip(outline)
                    .map(|(&a, b)| (a as u16 + b as u16 - a as u16 * b as u16 / 255).min(255) as u8)
                    .collect()
            }
        }
    } else {
        finish_image(content_image(node, width, height), node, None, false).alpha()
    };
    if matches!(node.content, Content::Hybrid(_)) {
        for (i, a) in alpha.iter_mut().enumerate() {
            let mask = node
                .mask
                .as_ref()
                .map_or(1.0, |m| m.pixels[i * 4] as f32 / 255.0);
            *a = (*a as f32 * node.opacity.clamp(0.0, 1.0) * mask).round() as u8;
        }
    }
    Some(alpha)
}

fn finish_image(mut image: Image, node: &Node, clip: Option<&[u8]>, force: bool) -> Image {
    for effect in &node.effects {
        if !effect.enabled {
            continue;
        }
        let processed = if effect.live || force {
            apply_effect(&image, effect)
        } else if let Some(cached) = &effect.rendered {
            cached.clone()
        } else {
            continue;
        };
        image = mix_images(&image, &processed, effect.opacity, effect.mask.as_ref());
    }
    for (i, p) in image.pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let mask = node
            .mask
            .as_ref()
            .map_or(1.0, |m| m.pixels[i * 4] as f32 / 255.0);
        let clipping = clip.map_or(1.0, |c| c[i] as f32 / 255.0);
        p[3] = (p[3] as f32 * mask * clipping * node.opacity.clamp(0.0, 1.0)).round() as u8;
    }
    image
}

pub fn composite(nodes: &[Node], width: u32, height: u32) -> Image {
    let mut result = Image::new(width, height, [0; 4]);
    composite_over(nodes, &mut result, width, height);
    result
}

fn composite_over(nodes: &[Node], result: &mut Image, width: u32, height: u32) {
    use crate::blend::BlendMode;
    let mut clip = if nodes.first().is_some_and(|n| n.clipped) {
        Some(vec![0; width as usize * height as usize])
    } else {
        None
    };
    for (index, node) in nodes.iter().enumerate() {
        if !node.clipped {
            clip = if nodes.get(index + 1).is_some_and(|n| n.clipped) {
                if node.visible {
                    clip_shape(node, width, height)
                } else {
                    Some(vec![0; width as usize * height as usize])
                }
            } else {
                None
            };
        }
        if !node.visible {
            continue;
        }
        // Pass-through groups share their backdrop with their children.
        if node.blend_mode == BlendMode::PassThrough
            && !node.clipped
            && node.effects.is_empty()
            && let Content::Group(children) = &node.content
        {
            let before = result.clone();
            composite_over(children, result, width, height);
            for (i, (dst, old)) in result
                .pixels
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(before.pixels.as_chunks::<4>().0.iter())
                .enumerate()
            {
                let t = node.opacity.clamp(0.0, 1.0)
                    * node
                        .mask
                        .as_ref()
                        .map_or(1.0, |m| m.pixels[i * 4] as f32 / 255.0);
                let a = old[3] as f32 / 255.0;
                let b = dst[3] as f32 / 255.0;
                let alpha = a * (1.0 - t) + b * t;
                for c in 0..3 {
                    dst[c] = if alpha > 0.0 {
                        ((old[c] as f32 * a * (1.0 - t) + dst[c] as f32 * b * t) / alpha).round()
                            as u8
                    } else {
                        0
                    };
                }
                dst[3] = (alpha * 255.0).round() as u8;
            }
            continue;
        }
        let image = finish_image(
            content_image(node, width, height),
            node,
            if node.clipped { clip.as_deref() } else { None },
            false,
        );
        if node.blend_mode == BlendMode::Normal || node.blend_mode == BlendMode::PassThrough {
            result.composite(&image, None, 1.0);
        } else {
            for (i, (dst, src)) in result
                .pixels
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(image.pixels.as_chunks::<4>().0.iter())
                .enumerate()
            {
                crate::blend::over(
                    dst,
                    *src,
                    node.blend_mode,
                    1.0,
                    i as u32 % width,
                    i as u32 / width,
                );
            }
        }
    }
}

pub fn render_effects(node: &mut Node, width: u32, height: u32) {
    let mut image = content_image(node, width, height);
    for effect in &mut node.effects {
        if !effect.enabled {
            continue;
        }
        let processed = apply_effect(&image, effect);
        effect.rendered = Some(processed.clone());
        image = mix_images(&image, &processed, effect.opacity, effect.mask.as_ref());
    }
}

fn mix_images(original: &Image, processed: &Image, opacity: f32, mask: Option<&Image>) -> Image {
    let mut result = original.clone();
    for (i, (dst, src)) in result
        .pixels
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(processed.pixels.as_chunks::<4>().0.iter())
        .enumerate()
    {
        let t = opacity.clamp(0.0, 1.0) * mask.map_or(1.0, |m| m.pixels[i * 4] as f32 / 255.0);
        for c in 0..4 {
            dst[c] = (dst[c] as f32 * (1.0 - t) + src[c] as f32 * t).round() as u8;
        }
    }
    result
}

fn apply_effect(image: &Image, effect: &Effect) -> Image {
    let mut out = image.clone();
    let w = image.width as usize;
    let h = image.height as usize;
    match effect.kind {
        EffectKind::Invert | EffectKind::Desaturate | EffectKind::Noise => {
            for (i, p) in out.pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                match effect.kind {
                    EffectKind::Invert => {
                        for c in &mut p[..3] {
                            *c = 255 - *c;
                        }
                    }
                    EffectKind::Desaturate => {
                        let v = (p[0] as f32 * 0.2126 + p[1] as f32 * 0.7152 + p[2] as f32 * 0.0722)
                            as u8;
                        p[..3].fill(v);
                    }
                    _ => {
                        let hash = (i as u32).wrapping_mul(747796405).wrapping_add(2891336453);
                        let noise = ((hash ^ (hash >> 16)) & 255) as f32 / 127.5 - 1.0;
                        for c in &mut p[..3] {
                            *c = (*c as f32 + noise * effect.size.clamp(0.0, 100.0) * 2.55)
                                .round()
                                .clamp(0.0, 255.0) as u8;
                        }
                    }
                }
            }
        }
        EffectKind::Pixelate => {
            let size = effect.size.round().clamp(1.0, 128.0) as usize;
            for y in (0..h).step_by(size) {
                for x in (0..w).step_by(size) {
                    let mut sum = [0u64; 4];
                    let mut count = 0;
                    for yy in y..(y + size).min(h) {
                        for xx in x..(x + size).min(w) {
                            let p = &image.pixels[(yy * w + xx) * 4..][..4];
                            for c in 0..4 {
                                sum[c] += p[c] as u64;
                            }
                            count += 1;
                        }
                    }
                    for yy in y..(y + size).min(h) {
                        for xx in x..(x + size).min(w) {
                            let p = &mut out.pixels[(yy * w + xx) * 4..][..4];
                            for c in 0..4 {
                                p[c] = (sum[c] / count) as u8;
                            }
                        }
                    }
                }
            }
        }
        EffectKind::Blur => {
            let r = effect.size.round().clamp(1.0, 24.0) as usize;
            // Integral sums keep the cost independent of the radius.
            let stride = w + 1;
            let mut sums = vec![[0u64; 4]; stride * (h + 1)];
            for y in 0..h {
                let mut row = [0u64; 4];
                for x in 0..w {
                    for c in 0..4 {
                        row[c] += image.pixels[(y * w + x) * 4 + c] as u64;
                        sums[(y + 1) * stride + x + 1][c] = sums[y * stride + x + 1][c] + row[c];
                    }
                }
            }
            for y in 0..h {
                for x in 0..w {
                    let (x0, y0, x1, y1) = (
                        x.saturating_sub(r),
                        y.saturating_sub(r),
                        (x + r + 1).min(w),
                        (y + r + 1).min(h),
                    );
                    let count = ((x1 - x0) * (y1 - y0)) as u64;
                    for c in 0..4 {
                        let sum = sums[y1 * stride + x1][c] + sums[y0 * stride + x0][c]
                            - sums[y0 * stride + x1][c]
                            - sums[y1 * stride + x0][c];
                        out.pixels[(y * w + x) * 4 + c] = (sum / count) as u8;
                    }
                }
            }
        }
        EffectKind::ColorHalftone => {
            let spacing = effect.spacing.max(2.0);
            let angles = effect.channel_angles.map(|a| a.to_radians().sin_cos());
            let scale = (effect.size / 5.0).clamp(0.1, 2.0);
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) * 4;
                    let rgb = [
                        image.pixels[i] as f32 / 255.0,
                        image.pixels[i + 1] as f32 / 255.0,
                        image.pixels[i + 2] as f32 / 255.0,
                    ];
                    let k = 1.0 - rgb[0].max(rgb[1]).max(rgb[2]);
                    let ink = if k >= 0.999 {
                        [0.0, 0.0, 0.0, 1.0]
                    } else {
                        [
                            (1.0 - rgb[0] - k) / (1.0 - k),
                            (1.0 - rgb[1] - k) / (1.0 - k),
                            (1.0 - rgb[2] - k) / (1.0 - k),
                            k,
                        ]
                    };
                    let mut screened = ink;
                    for c in 0..4 {
                        if !effect.channels[c] {
                            screened[c] = 0.0;
                            continue;
                        }
                        let (sin, cos) = angles[c];
                        let u =
                            (x as f32 * cos + y as f32 * sin).rem_euclid(spacing) / spacing - 0.5;
                        let v = (-(x as f32) * sin + y as f32 * cos).rem_euclid(spacing) / spacing
                            - 0.5;
                        screened[c] = if (u * u + v * v).sqrt()
                            < (ink[c] / std::f32::consts::PI).sqrt() * scale
                        {
                            1.0
                        } else {
                            0.0
                        };
                    }
                    for c in 0..3 {
                        out.pixels[i + c] =
                            ((1.0 - screened[c]) * (1.0 - screened[3]) * 255.0).round() as u8;
                    }
                }
            }
        }
        EffectKind::Screentone => {
            let spacing = effect.spacing.max(2.0);
            let angle = effect.angle.to_radians();
            let (sin, cos) = angle.sin_cos();
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) * 4;
                    let u = (x as f32 * cos + y as f32 * sin).rem_euclid(spacing) / spacing - 0.5;
                    let v =
                        (-(x as f32) * sin + y as f32 * cos).rem_euclid(spacing) / spacing - 0.5;
                    let d = (u * u + v * v).sqrt();
                    let radius_scale = (effect.size / 5.0).clamp(0.1, 2.0);
                    let dot = |ink: f32| {
                        if d < (ink / std::f32::consts::PI).sqrt() * radius_scale {
                            0
                        } else {
                            255
                        }
                    };
                    if effect.kind == EffectKind::Screentone {
                        let lum = (image.pixels[i] as f32 * 0.2126
                            + image.pixels[i + 1] as f32 * 0.7152
                            + image.pixels[i + 2] as f32 * 0.0722)
                            / 255.0;
                        let value = dot(1.0 - lum);
                        out.pixels[i..i + 3].fill(value);
                    } else {
                        for c in 0..3 {
                            out.pixels[i + c] = dot(1.0 - image.pixels[i + c] as f32 / 255.0);
                        }
                    }
                }
            }
        }
        EffectKind::BrightnessContrast => {
            let brightness = effect.size - 5.0;
            let contrast = (effect.spacing / 8.0).clamp(0.1, 4.0);
            for p in out.pixels.as_chunks_mut::<4>().0 {
                for c in &mut p[..3] {
                    *c = ((*c as f32 - 128.0) * contrast + 128.0 + brightness * 8.0)
                        .clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Content, Hybrid, Node};
    #[test]
    fn hybrid_clip_modes_use_their_own_components() {
        let h = Hybrid {
            strokes: vec![crate::model::Stroke {
                color: [0, 0, 0, 255],
                points: vec![crate::model::Point {
                    position: [3.5, 3.5],
                    width: 3.0,
                }],
            }],
            base: Image::new(8, 8, [0; 4]),
            paint: Image::new(8, 8, [0; 4]),
            base_color: [255; 4],
            automatic: false,
            gap: 0.0,
            clip_mode: ClipMode::Base,
        };
        let mut node = Node::new(1, "Hybrid".into(), Content::Hybrid(h));
        if let Content::Hybrid(h) = &mut node.content {
            h.base.blend_pixel(0, 0, [255; 4], 1.0);
        }
        let base = clip_shape(&node, 8, 8).unwrap();
        if let Content::Hybrid(h) = &mut node.content {
            h.clip_mode = ClipMode::Outline;
        }
        let outline = clip_shape(&node, 8, 8).unwrap();
        if let Content::Hybrid(h) = &mut node.content {
            h.clip_mode = ClipMode::Both;
        }
        let both = clip_shape(&node, 8, 8).unwrap();
        assert_eq!(base[0], 255);
        assert_eq!(outline[0], 0);
        assert!(outline[3 * 8 + 3] > 0);
        assert_eq!(both[0], 255);
        assert!(both[3 * 8 + 3] > 0);
    }

    #[test]
    fn clipping_uses_hybrid_mode() {
        let h = Hybrid {
            strokes: vec![],
            base: Image::new(4, 4, [0, 0, 0, 255]),
            paint: Image::new(4, 4, [0; 4]),
            base_color: [255; 4],
            automatic: false,
            gap: 0.0,
            clip_mode: ClipMode::Outline,
        };
        let hybrid = Node::new(1, "H".into(), Content::Hybrid(h));
        let mut paint = Node::new(
            2,
            "P".into(),
            Content::Raster(Image::new(4, 4, [255, 0, 0, 255])),
        );
        paint.clipped = true;
        let result = composite(&[hybrid, paint], 4, 4);
        assert_eq!(&result.pixels[..4], &[0, 0, 0, 255]);
    }
}

pub fn render_all_effects(nodes: &mut [Node], width: u32, height: u32) {
    for node in nodes {
        if let Content::Group(children) = &mut node.content {
            render_all_effects(children, width, height);
        }
        render_effects(node, width, height);
    }
}

#[cfg(test)]
mod blend_render_tests {
    use super::*;
    use crate::blend::BlendMode;
    fn raster(id: u64, color: [u8; 4], mode: BlendMode) -> Node {
        let mut n = Node::new(
            id,
            format!("{id}"),
            Content::Raster(Image::new(1, 1, color)),
        );
        n.blend_mode = mode;
        n
    }
    #[test]
    fn pass_through_children_blend_with_backdrop() {
        let bottom = raster(1, [100, 150, 200, 255], BlendMode::Normal);
        let child = raster(2, [128, 128, 128, 255], BlendMode::Multiply);
        let mut group = Node::new(3, "Group".into(), Content::Group(vec![child]));
        group.blend_mode = BlendMode::PassThrough;
        let image = composite(&[bottom, group], 1, 1);
        assert_eq!(image.pixels, [50, 75, 100, 255]);
    }
}

#[cfg(test)]
mod clipping_stack_tests {
    use super::*;
    use crate::model::Node;
    fn layer(id: u64, pixels: Vec<u8>, clipped: bool) -> Node {
        let mut image = Image::new(2, 1, [0; 4]);
        image.pixels = pixels;
        let mut n = Node::new(id, format!("{id}"), Content::Raster(image));
        n.clipped = clipped;
        n
    }
    #[test]
    fn clipped_stack_uses_first_unclipped_layer() {
        let base = layer(1, vec![255, 0, 0, 255, 0, 0, 0, 0], false);
        let mut middle = layer(2, vec![0, 0, 0, 0, 0, 255, 0, 255], true);
        let top = layer(3, vec![0, 0, 255, 255, 0, 0, 255, 255], true);
        assert_eq!(
            composite(&[base.clone(), middle.clone(), top.clone()], 2, 1).pixels,
            [0, 0, 255, 255, 0, 0, 0, 0]
        );
        middle.clipped = false;
        assert_eq!(
            composite(&[base, middle, top], 2, 1).pixels,
            [255, 0, 0, 255, 0, 0, 255, 255]
        );
    }
    #[test]
    fn group_can_be_clipping_base() {
        let base = layer(1, vec![255, 0, 0, 255, 0, 0, 0, 0], false);
        let group = Node::new(2, "Group".into(), Content::Group(vec![base]));
        let top = layer(3, vec![0, 0, 255, 255, 0, 0, 255, 255], true);
        assert_eq!(
            composite(&[group, top], 2, 1).pixels,
            [0, 0, 255, 255, 0, 0, 0, 0]
        );
    }
}
