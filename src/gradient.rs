use crate::raster::{Color, Image};

#[derive(Clone)]
pub struct Stop {
    pub offset: f32,
    pub color: Color,
}

pub fn sample(stops: &[Stop], t: f32) -> Color {
    if stops.is_empty() {
        return [0; 4];
    }
    let mut ordered = stops.to_vec();
    ordered.sort_by(|a, b| a.offset.total_cmp(&b.offset));
    sample_sorted(&ordered, t)
}

fn sample_sorted(stops: &[Stop], t: f32) -> Color {
    let first = &stops[0];
    if t <= first.offset {
        return first.color;
    }
    for pair in stops.windows(2) {
        if t <= pair[1].offset {
            let f = ((t - pair[0].offset) / (pair[1].offset - pair[0].offset).max(0.00001))
                .clamp(0.0, 1.0);
            let a = pair[0].color[3] as f32 * (1.0 - f);
            let b = pair[1].color[3] as f32 * f;
            let alpha = a + b;
            let mut color = [0; 4];
            if alpha > 0.0 {
                for (c, v) in color.iter_mut().enumerate().take(3) {
                    *v = ((pair[0].color[c] as f32 * a + pair[1].color[c] as f32 * b) / alpha)
                        .round() as u8;
                }
            }
            color[3] = alpha.round() as u8;
            return color;
        }
    }
    stops.last().unwrap().color
}

pub fn apply(
    image: &mut Image,
    start: [f32; 2],
    end: [f32; 2],
    radial: bool,
    stops: &[Stop],
    selection: Option<&[u8]>,
    mask: bool,
) {
    if stops.is_empty() {
        return;
    }
    let mut stops = stops.to_vec();
    stops.sort_by(|a, b| a.offset.total_cmp(&b.offset));
    let dx = end[0] - start[0];
    let dy = end[1] - start[1];
    let length_sq = dx * dx + dy * dy;
    if length_sq < 0.01 {
        return;
    }
    for y in 0..image.height {
        for x in 0..image.width {
            let i = y as usize * image.width as usize + x as usize;
            let px = x as f32 + 0.5 - start[0];
            let py = y as f32 + 0.5 - start[1];
            let t = if radial {
                ((px * px + py * py) / length_sq).sqrt()
            } else {
                (px * dx + py * dy) / length_sq
            }
            .clamp(0.0, 1.0);
            let mut color = sample_sorted(&stops, t);
            if mask {
                let gray = (color[0] as f32 * 0.2126
                    + color[1] as f32 * 0.7152
                    + color[2] as f32 * 0.0722) as u8;
                color[..3].fill(gray);
            }
            image.blend_pixel(
                x as i32,
                y as i32,
                color,
                selection.map_or(1.0, |m| m[i] as f32 / 255.0),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn linear_and_radial_gradients_respect_selection() {
        let stops = vec![
            Stop {
                offset: 0.0,
                color: [255, 0, 0, 255],
            },
            Stop {
                offset: 1.0,
                color: [0, 0, 255, 255],
            },
        ];
        let mut image = Image::new(4, 4, [0; 4]);
        let mut selection = vec![255; 16];
        selection[0] = 0;
        apply(
            &mut image,
            [0.0, 0.0],
            [4.0, 0.0],
            false,
            &stops,
            Some(&selection),
            false,
        );
        assert_eq!(image.pixels[3], 0);
        assert!(image.pixels[4] > image.pixels[6]);
        let mut radial = Image::new(4, 4, [0; 4]);
        apply(
            &mut radial,
            [0.0, 0.0],
            [4.0, 0.0],
            true,
            &stops,
            None,
            false,
        );
        assert!(radial.pixels[(3 * 4 + 1) * 4 + 2] > radial.pixels[(4 + 1) * 4 + 2]);
    }
}
