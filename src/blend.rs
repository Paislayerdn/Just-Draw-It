use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlendMode {
    #[default]
    Normal,
    Dissolve,
    Darken,
    Multiply,
    ColorBurn,
    LinearBurn,
    DarkerColor,
    Lighten,
    Screen,
    ColorDodge,
    LinearDodge,
    LighterColor,
    Overlay,
    SoftLight,
    HardLight,
    VividLight,
    LinearLight,
    PinLight,
    HardMix,
    Difference,
    Exclusion,
    Subtract,
    Divide,
    Hue,
    Saturation,
    Color,
    Luminosity,
    PassThrough,
}

impl BlendMode {
    pub const ALL: [Self; 28] = [
        Self::Normal,
        Self::Dissolve,
        Self::Darken,
        Self::Multiply,
        Self::ColorBurn,
        Self::LinearBurn,
        Self::DarkerColor,
        Self::Lighten,
        Self::Screen,
        Self::ColorDodge,
        Self::LinearDodge,
        Self::LighterColor,
        Self::Overlay,
        Self::SoftLight,
        Self::HardLight,
        Self::VividLight,
        Self::LinearLight,
        Self::PinLight,
        Self::HardMix,
        Self::Difference,
        Self::Exclusion,
        Self::Subtract,
        Self::Divide,
        Self::Hue,
        Self::Saturation,
        Self::Color,
        Self::Luminosity,
        Self::PassThrough,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Dissolve => "Dissolve",
            Self::Darken => "Darken",
            Self::Multiply => "Multiply",
            Self::ColorBurn => "Color Burn",
            Self::LinearBurn => "Linear Burn",
            Self::DarkerColor => "Darker Color",
            Self::Lighten => "Lighten",
            Self::Screen => "Screen",
            Self::ColorDodge => "Color Dodge",
            Self::LinearDodge => "Linear Dodge",
            Self::LighterColor => "Lighter Color",
            Self::Overlay => "Overlay",
            Self::SoftLight => "Soft Light",
            Self::HardLight => "Hard Light",
            Self::VividLight => "Vivid Light",
            Self::LinearLight => "Linear Light",
            Self::PinLight => "Pin Light",
            Self::HardMix => "Hard Mix",
            Self::Difference => "Difference",
            Self::Exclusion => "Exclusion",
            Self::Subtract => "Subtract",
            Self::Divide => "Divide",
            Self::Hue => "Hue",
            Self::Saturation => "Saturation",
            Self::Color => "Color",
            Self::Luminosity => "Luminosity",
            Self::PassThrough => "Pass Through",
        }
    }
}

fn lum(c: [f32; 3]) -> f32 {
    c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11
}
fn sat(c: [f32; 3]) -> f32 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}
fn set_lum(mut c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - lum(c);
    for v in &mut c {
        *v += d;
    }
    let l = lum(c);
    let n = c[0].min(c[1]).min(c[2]);
    let x = c[0].max(c[1]).max(c[2]);
    if n < 0.0 {
        for v in &mut c {
            *v = l + (*v - l) * l / (l - n).max(0.00001);
        }
    }
    if x > 1.0 {
        for v in &mut c {
            *v = l + (*v - l) * (1.0 - l) / (x - l).max(0.00001);
        }
    }
    c.map(|v| v.clamp(0.0, 1.0))
}
fn set_sat(mut c: [f32; 3], s: f32) -> [f32; 3] {
    let min = c[0].min(c[1]).min(c[2]);
    let max = c[0].max(c[1]).max(c[2]);
    if max > min {
        for v in &mut c {
            *v = (*v - min) * s / (max - min);
        }
    } else {
        c.fill(0.0);
    }
    c
}

fn burn(b: f32, s: f32) -> f32 {
    if s <= 0.0 {
        0.0
    } else {
        1.0 - ((1.0 - b) / s).min(1.0)
    }
}
fn dodge(b: f32, s: f32) -> f32 {
    if s >= 1.0 {
        1.0
    } else {
        (b / (1.0 - s)).min(1.0)
    }
}
fn vivid(b: f32, s: f32) -> f32 {
    if s <= 0.5 {
        burn(b, 2.0 * s)
    } else {
        dodge(b, 2.0 * s - 1.0)
    }
}
fn hard(b: f32, s: f32) -> f32 {
    if s <= 0.5 {
        2.0 * b * s
    } else {
        1.0 - 2.0 * (1.0 - b) * (1.0 - s)
    }
}

pub fn blend_rgb(mode: BlendMode, b: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    use BlendMode::*;
    match mode {
        Hue => set_lum(set_sat(s, sat(b)), lum(b)),
        Saturation => set_lum(set_sat(b, sat(s)), lum(b)),
        Color => set_lum(s, lum(b)),
        Luminosity => set_lum(b, lum(s)),
        DarkerColor => {
            if lum(b) < lum(s) {
                b
            } else {
                s
            }
        }
        LighterColor => {
            if lum(b) > lum(s) {
                b
            } else {
                s
            }
        }
        _ => std::array::from_fn(|i| {
            let (b, s) = (b[i], s[i]);
            match mode {
                Normal | Dissolve | PassThrough => s,
                Darken => b.min(s),
                Multiply => b * s,
                ColorBurn => burn(b, s),
                LinearBurn => (b + s - 1.0).max(0.0),
                Lighten => b.max(s),
                Screen => 1.0 - (1.0 - b) * (1.0 - s),
                ColorDodge => dodge(b, s),
                LinearDodge => (b + s).min(1.0),
                Overlay => hard(s, b),
                SoftLight => {
                    if s <= 0.5 {
                        b - (1.0 - 2.0 * s) * b * (1.0 - b)
                    } else {
                        let d = if b <= 0.25 {
                            ((16.0 * b - 12.0) * b + 4.0) * b
                        } else {
                            b.sqrt()
                        };
                        b + (2.0 * s - 1.0) * (d - b)
                    }
                }
                HardLight => hard(b, s),
                VividLight => vivid(b, s),
                LinearLight => (b + 2.0 * s - 1.0).clamp(0.0, 1.0),
                PinLight => {
                    if s <= 0.5 {
                        b.min(2.0 * s)
                    } else {
                        b.max(2.0 * s - 1.0)
                    }
                }
                HardMix => {
                    if vivid(b, s) < 0.5 {
                        0.0
                    } else {
                        1.0
                    }
                }
                Difference => (b - s).abs(),
                Exclusion => b + s - 2.0 * b * s,
                Subtract => (b - s).max(0.0),
                Divide => {
                    if s <= 0.0 {
                        1.0
                    } else {
                        (b / s).min(1.0)
                    }
                }
                _ => unreachable!(),
            }
        }),
    }
}

pub fn over(dst: &mut [u8; 4], src: [u8; 4], mode: BlendMode, opacity: f32, x: u32, y: u32) {
    let mut sa = src[3] as f32 / 255.0 * opacity.clamp(0.0, 1.0);
    if mode == BlendMode::Dissolve {
        let mut h = x
            .wrapping_mul(374761393)
            .wrapping_add(y.wrapping_mul(668265263));
        h = (h ^ (h >> 13)).wrapping_mul(1274126177);
        sa = if (h ^ (h >> 16)) as f32 / (u32::MAX as f32) < sa {
            1.0
        } else {
            0.0
        };
    }
    let ba = dst[3] as f32 / 255.0;
    let alpha = sa + ba * (1.0 - sa);
    if alpha <= 0.0 {
        return;
    }
    let b = [
        dst[0] as f32 / 255.0,
        dst[1] as f32 / 255.0,
        dst[2] as f32 / 255.0,
    ];
    let s = [
        src[0] as f32 / 255.0,
        src[1] as f32 / 255.0,
        src[2] as f32 / 255.0,
    ];
    let mixed = blend_rgb(mode, b, s);
    for i in 0..3 {
        let v = sa * (1.0 - ba) * s[i] + sa * ba * mixed[i] + (1.0 - sa) * ba * b[i];
        dst[i] = (v / alpha * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    dst[3] = (alpha * 255.0).round() as u8;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modes_respect_transparency_and_multiply() {
        let mut dst = [100, 150, 200, 255];
        over(
            &mut dst,
            [128, 128, 128, 255],
            BlendMode::Multiply,
            1.0,
            0,
            0,
        );
        assert_eq!(dst, [50, 75, 100, 255]);
        for mode in BlendMode::ALL {
            let mut transparent = [0; 4];
            over(&mut transparent, [60, 120, 200, 128], mode, 0.0, 0, 0);
            assert_eq!(transparent, [0; 4]);
        }
    }
}
