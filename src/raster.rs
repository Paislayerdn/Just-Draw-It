use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub type Color = [u8; 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl PixelRect {
    pub fn around(a: [f32; 2], b: [f32; 2], radius: f32, width: u32, height: u32) -> Option<Self> {
        let x0 = (a[0].min(b[0]) - radius - 2.0)
            .floor()
            .clamp(0.0, width as f32) as u32;
        let y0 = (a[1].min(b[1]) - radius - 2.0)
            .floor()
            .clamp(0.0, height as f32) as u32;
        let x1 = (a[0].max(b[0]) + radius + 2.0)
            .ceil()
            .clamp(0.0, width as f32) as u32;
        let y1 = (a[1].max(b[1]) + radius + 2.0)
            .ceil()
            .clamp(0.0, height as f32) as u32;
        (x1 > x0 && y1 > y0).then_some(Self {
            x: x0,
            y: y0,
            width: x1 - x0,
            height: y1 - y0,
        })
    }

    pub fn union(self, other: Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Self {
            x,
            y,
            width: (self.x + self.width).max(other.x + other.width) - x,
            height: (self.y + self.height).max(other.y + other.height) - y,
        }
    }

    pub fn intersects_segment(self, a: [f32; 2], b: [f32; 2], radius: f32) -> bool {
        a[0].min(b[0]) - radius < (self.x + self.width) as f32
            && a[0].max(b[0]) + radius >= self.x as f32
            && a[1].min(b[1]) - radius < (self.y + self.height) as f32
            && a[1].max(b[1]) + radius >= self.y as f32
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Image {
    pub fn new(width: u32, height: u32, color: Color) -> Self {
        let mut pixels = vec![0; width as usize * height as usize * 4];
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.copy_from_slice(&color);
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    pub fn crop(&self, rect: PixelRect) -> Self {
        let mut result = Self::new(rect.width, rect.height, [0; 4]);
        let bytes = rect.width as usize * 4;
        for row in 0..rect.height as usize {
            let src = ((rect.y as usize + row) * self.width as usize + rect.x as usize) * 4;
            let dst = row * bytes;
            result.pixels[dst..dst + bytes].copy_from_slice(&self.pixels[src..src + bytes]);
        }
        result
    }

    pub fn paste(&mut self, rect: PixelRect, image: &Self) {
        let bytes = rect.width as usize * 4;
        for row in 0..rect.height as usize {
            let dst = ((rect.y as usize + row) * self.width as usize + rect.x as usize) * 4;
            let src = row * bytes;
            self.pixels[dst..dst + bytes].copy_from_slice(&image.pixels[src..src + bytes]);
        }
    }

    pub fn valid(&self, width: u32, height: u32) -> bool {
        self.width == width
            && self.height == height
            && self.pixels.len() == width as usize * height as usize * 4
    }

    pub fn blend_pixel(&mut self, x: i32, y: i32, color: Color, coverage: f32) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        let dst = &mut self.pixels[i..i + 4];
        let sa = color[3] as f32 / 255.0 * coverage.clamp(0.0, 1.0);
        let da = dst[3] as f32 / 255.0;
        let alpha = sa + da * (1.0 - sa);
        if alpha <= 0.0 {
            return;
        }
        for c in 0..3 {
            dst[c] = ((color[c] as f32 * sa + dst[c] as f32 * da * (1.0 - sa)) / alpha)
                .round()
                .clamp(0.0, 255.0) as u8;
        }
        dst[3] = (alpha * 255.0).round() as u8;
    }

    pub fn dab(&mut self, x: f32, y: f32, diameter: f32, color: Color) {
        self.segment([x, y], [x, y], diameter, diameter, color);
    }

    pub fn segment(&mut self, a: [f32; 2], b: [f32; 2], da: f32, db: f32, color: Color) {
        visit_capsule(a, b, da, db, self.width, self.height, |x, y, coverage| {
            self.blend_pixel(x as i32, y as i32, color, coverage);
        });
    }

    pub fn composite(&mut self, source: &Self, mask: Option<&[u8]>, opacity: f32) {
        if !source.valid(self.width, self.height) {
            return;
        }
        for (index, pixel) in source.pixels.as_chunks::<4>().0.iter().enumerate() {
            let amount = opacity * mask.map_or(1.0, |m| m[index] as f32 / 255.0);
            if pixel[3] != 0 && amount > 0.0 {
                self.blend_pixel(
                    (index % self.width as usize) as i32,
                    (index / self.width as usize) as i32,
                    [pixel[0], pixel[1], pixel[2], pixel[3]],
                    amount,
                );
            }
        }
    }

    pub fn alpha(&self) -> Vec<u8> {
        self.pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[3])
            .collect()
    }
}

pub fn visit_capsule(
    a: [f32; 2],
    b: [f32; 2],
    da: f32,
    db: f32,
    width: u32,
    height: u32,
    mut visit: impl FnMut(u32, u32, f32),
) {
    let radius = da.max(db).max(0.5) * 0.5;
    let Some(rect) = PixelRect::around(a, b, radius, width, height) else {
        return;
    };
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let length_sq = dx * dx + dy * dy;
    for y in rect.y..rect.y + rect.height {
        for x in rect.x..rect.x + rect.width {
            let px = x as f32 + 0.5 - a[0];
            let py = y as f32 + 0.5 - a[1];
            let t = if length_sq > 0.00001 {
                ((px * dx + py * dy) / length_sq).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let distance = ((px - dx * t).powi(2) + (py - dy * t).powi(2)).sqrt();
            let coverage = ((da + (db - da) * t).max(0.5) * 0.5 + 0.5 - distance).clamp(0.0, 1.0);
            if coverage > 0.0 {
                visit(x, y, coverage);
            }
        }
    }
}

pub fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

pub fn enclosed_regions(
    width: u32,
    height: u32,
    strokes: &[crate::model::Stroke],
    gap: f32,
) -> Vec<u8> {
    let mut boundary = Image::new(width, height, [0; 4]);
    for stroke in strokes {
        for pair in stroke.points.windows(2) {
            boundary.segment(
                pair[0].position,
                pair[1].position,
                pair[0].width.max(2.0),
                pair[1].width.max(2.0),
                [255; 4],
            );
        }
        if stroke.points.len() == 1 {
            let p = &stroke.points[0];
            boundary.dab(p.position[0], p.position[1], p.width.max(2.0), [255; 4]);
        }
    }
    if gap > 0.0 {
        let ends: Vec<_> = strokes
            .iter()
            .filter(|s| s.points.len() > 1)
            .flat_map(|s| {
                [
                    s.points.first().unwrap().position,
                    s.points.last().unwrap().position,
                ]
            })
            .collect();
        let mut used = vec![false; ends.len()];
        for i in 0..ends.len() {
            if used[i] {
                continue;
            }
            let nearest = (i + 1..ends.len())
                .filter(|&j| !used[j])
                .map(|j| (j, distance(ends[i], ends[j])))
                .filter(|(_, d)| *d <= gap)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((j, _)) = nearest {
                boundary.segment(ends[i], ends[j], 2.0, 2.0, [255; 4]);
                used[i] = true;
                used[j] = true;
            }
        }
    }
    let w = width as usize;
    let h = height as usize;
    let blocked = boundary.alpha();
    let mut outside = vec![false; w * h];
    let mut queue = VecDeque::new();
    let visit = |i: usize, outside: &mut Vec<bool>, queue: &mut VecDeque<usize>| {
        if blocked[i] < 100 && !outside[i] {
            outside[i] = true;
            queue.push_back(i);
        }
    };
    for x in 0..w {
        visit(x, &mut outside, &mut queue);
        visit((h - 1) * w + x, &mut outside, &mut queue);
    }
    for y in 0..h {
        visit(y * w, &mut outside, &mut queue);
        visit(y * w + w - 1, &mut outside, &mut queue);
    }
    while let Some(i) = queue.pop_front() {
        let x = i % w;
        let y = i / w;
        if x > 0 {
            visit(i - 1, &mut outside, &mut queue);
        }
        if x + 1 < w {
            visit(i + 1, &mut outside, &mut queue);
        }
        if y > 0 {
            visit(i - w, &mut outside, &mut queue);
        }
        if y + 1 < h {
            visit(i + w, &mut outside, &mut queue);
        }
    }
    let mut result = vec![0; w * h];
    for i in 0..w * h {
        if blocked[i] < 100 && !outside[i] {
            result[i] = 255;
        }
    }
    // Extend the interior under the line edge to avoid a transparent seam.
    let interior = result.clone();
    for i in 0..w * h {
        if blocked[i] >= 100 {
            let x = i % w;
            let y = i / w;
            if (x > 0 && interior[i - 1] != 0)
                || (x + 1 < w && interior[i + 1] != 0)
                || (y > 0 && interior[i - w] != 0)
                || (y + 1 < h && interior[i + w] != 0)
            {
                result[i] = 255;
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Point, Stroke};

    #[test]
    fn virtual_gap_closing_keeps_strokes_unchanged() {
        let point = |x, y| Point {
            position: [x, y],
            width: 2.0,
        };
        let strokes = vec![Stroke {
            color: [0, 0, 0, 255],
            points: vec![
                point(5.0, 5.0),
                point(18.0, 5.0),
                point(18.0, 18.0),
                point(5.0, 18.0),
                point(5.0, 9.0),
            ],
        }];
        let original_count = strokes[0].points.len();
        assert_eq!(enclosed_regions(24, 24, &strokes, 0.0)[12 * 24 + 12], 0);
        assert_eq!(enclosed_regions(24, 24, &strokes, 5.0)[12 * 24 + 12], 255);
        assert_eq!(strokes[0].points.len(), original_count);
    }

    #[test]
    fn closed_outline_fills_and_open_outline_does_not() {
        let point = |x, y| Point {
            position: [x, y],
            width: 2.0,
        };
        let mut stroke = Stroke {
            color: [0, 0, 0, 255],
            points: vec![
                point(4.0, 4.0),
                point(15.0, 4.0),
                point(15.0, 15.0),
                point(4.0, 15.0),
                point(4.0, 4.0),
            ],
        };
        let mask = enclosed_regions(20, 20, &[stroke.clone()], 0.0);
        assert_eq!(mask[10 * 20 + 10], 255);
        assert_eq!(mask[0], 0);
        stroke.points.pop();
        let mask = enclosed_regions(20, 20, &[stroke], 0.0);
        assert_eq!(mask[10 * 20 + 10], 0);
    }
}
