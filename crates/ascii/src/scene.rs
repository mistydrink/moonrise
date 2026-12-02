use crate::font;
use crate::noise::{hash2, hash3, noise1, noise2, smoothstep};
use crate::{GLYPH_WAVE, NOISE_LEN, NOISE_START, RAMP_LEN};

pub const CELL_BYTES: usize = 4;
pub const FLAG_MOON: u8 = 1;
pub const FLAG_TITLE: u8 = 2;

const HILL_H: f32 = 0.045;
const STAR_P: f32 = 0.014;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub time: f32,
    pub rise: f32,
    pub title: f32,
    pub stars: f32,
    pub dissolve: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Layout {
    w: f32,
    horizon: f32,
    moon_r: f32,
    moon_x: f32,
    moon_y0: f32,
    moon_y1: f32,
    title_col: i32,
    title_row: i32,
    title_sx: i32,
    title_sy: i32,
    title_w: i32,
}

#[derive(Clone, Copy)]
struct Px {
    lum: f32,
    hue: f32,
    flags: u8,
    glyph: Option<u8>,
}

pub struct Scene {
    cols: u32,
    rows: u32,
    layout: Layout,
}

impl Scene {
    pub fn new(cols: u32, rows: u32, cell_aspect: f32) -> Self {
        let mut s = Scene {
            cols: 1,
            rows: 1,
            layout: Layout::default(),
        };
        s.resize(cols, rows, cell_aspect);
        s
    }

    pub fn cols(&self) -> u32 {
        self.cols
    }

    pub fn rows(&self) -> u32 {
        self.rows
    }

    pub fn buffer_len(&self) -> usize {
        self.cols as usize * self.rows as usize * CELL_BYTES
    }

    pub fn resize(&mut self, cols: u32, rows: u32, cell_aspect: f32) {
        self.cols = cols.max(1);
        self.rows = rows.max(1);
        let aspect = if cell_aspect.is_finite() && cell_aspect > 0.0 {
            cell_aspect
        } else {
            0.57
        };
        let (cols, rows) = (self.cols as f32, self.rows as f32);
        let w = cols * aspect / rows;
        let horizon = 0.62;

        let word = font::word_width() as f32;
        let by_h = rows * 0.15 / (font::H as f32 * aspect);
        let sx = ((cols * 0.62 / word).min(by_h).floor() as i32).max(1);
        let sy = ((sx as f32 * aspect).round() as i32).max(1);
        let title_w = font::word_width() as i32 * sx;
        let title_h = font::H as i32 * sy;
        let title_h_n = title_h as f32 / rows;

        let land = horizon - HILL_H - 0.03;
        let top_above = 0.1;
        let room_above = land - (top_above + title_h_n + 0.06);
        let max_r_w = 0.17 * w;
        let (title_row, sky_top) = if room_above / 2.0 >= 0.1 || room_above >= max_r_w * 2.0 {
            (
                (top_above * rows).round() as i32,
                top_above + title_h_n + 0.06,
            )
        } else {
            let water_mid = (horizon + 1.0) * 0.5 + 0.04;
            (((water_mid * rows) as i32 - title_h / 2).max(0), 0.06)
        };
        let moon_r = ((land - sky_top) / 2.0).min(max_r_w).clamp(0.02, 0.15);
        let moon_y1 = ((sky_top + land) * 0.5).min(land - moon_r);

        self.layout = Layout {
            w,
            horizon,
            moon_r,
            moon_x: w * 0.5,
            moon_y0: horizon + moon_r * 1.15,
            moon_y1,
            title_col: ((self.cols as i32 - title_w) / 2).max(0),
            title_row,
            title_sx: sx,
            title_sy: sy,
            title_w,
        };
    }

    pub fn clear_rise(&self) -> f32 {
        let l = &self.layout;
        let need = (l.moon_y0 - (l.horizon - HILL_H - l.moon_r)) / (l.moon_y0 - l.moon_y1);
        let e = need.clamp(0.0, 1.0);
        1.0 - (1.0 - e).cbrt()
    }

    pub fn moon_cell(&self, f: &Frame) -> (f32, f32) {
        let l = &self.layout;
        let my = Self::moon_y(l, f.rise);
        (l.moon_x / l.w * self.cols as f32, my * self.rows as f32)
    }

    fn moon_y(l: &Layout, rise: f32) -> f32 {
        let r = rise.clamp(0.0, 1.0);
        let e = 1.0 - (1.0 - r).powi(3);
        l.moon_y0 + (l.moon_y1 - l.moon_y0) * e
    }

    fn hill(l: &Layout, x: f32) -> f32 {
        let n = noise1(x * 2.3 + 7.0) * 0.65 + noise1(x * 7.1 + 3.0) * 0.35;
        let dip = 1.0 - 0.75 * (-((x - l.moon_x) / (l.moon_r * 3.0)).powi(2)).exp();
        HILL_H * (0.35 + 0.65 * n) * dip
    }

    fn sky(l: &Layout, x: f32, y: f32, f: &Frame, my: f32, star: Option<(u32, u32)>) -> Px {
        let up = smoothstep(l.horizon + l.moon_r, l.horizon - l.moon_r, my);
        let hill_top = l.horizon - Self::hill(l, x);
        if y >= hill_top {
            let rim = (1.0 - (y - hill_top) / 0.012).max(0.0) * up;
            return Px {
                lum: 0.03 + rim * 0.22,
                hue: 0.18,
                flags: 0,
                glyph: None,
            };
        }
        let v = (y / l.horizon).clamp(0.0, 1.0);
        let dxm = x - l.moon_x;
        let glow_band = (-(dxm / 0.45).powi(2)).exp() * v.powi(5) * (0.25 + 0.75 * up);
        let mut lum = 0.012 + 0.05 * v * v + 0.12 * glow_band;
        let mut hue = 0.05 + 0.35 * v * v + 0.15 * glow_band;
        let mut flags = 0;
        let band = Self::galaxy(l, x, y);
        lum += band * 0.2 * f.stars;
        hue += (0.55 - hue) * band;

        let dy = y - my;
        let d = (dxm * dxm + dy * dy).sqrt() / l.moon_r;
        if d < 1.0 {
            let u = dxm / l.moon_r;
            let w = dy / l.moon_r;
            let craters =
                noise2(u * 2.6 + 4.0, w * 2.6 + 1.0) * 0.6 + noise2(u * 6.0, w * 6.0) * 0.4;
            let limb = (1.0 - d * d).sqrt();
            lum = 0.62 + 0.3 * limb - 0.32 * smoothstep(0.45, 0.8, craters);
            hue = 0.97 - 0.42 * d.powi(6);
            flags = FLAG_MOON;
        } else {
            let halo = 0.42 * (-(d - 1.0) * 4.0).exp() + 0.07 * (-(d - 1.0) * 0.9).exp();
            let k = halo * (0.35 + 0.65 * up);
            lum += k;
            hue += (0.62 - hue) * (k * 1.6).min(1.0);
            if let Some((c, r)) = star {
                let m = Self::meteor(l, x, y, f.time);
                if m > 0.05 {
                    return Px {
                        lum: 0.35 + 0.65 * m,
                        hue: 1.0,
                        flags: 0,
                        glyph: Some(13),
                    };
                }
                let h = hash2(c, r);
                if h < STAR_P * (1.0 + 5.0 * band) && d > 1.8 && v < 0.92 {
                    let ph = hash2(r, c) * std::f32::consts::TAU;
                    let sp = 1.2 + 3.0 * hash2(c ^ 0x55, r);
                    let tw = 0.5 + 0.5 * (f.time * sp + ph).sin();
                    let s = f.stars * (0.3 + 0.55 * tw) * (1.0 - hash2(c ^ 0x33, r) * 0.4);
                    if s > lum {
                        let g = if s > 0.7 {
                            6
                        } else if s > 0.45 {
                            5
                        } else {
                            1
                        };
                        return Px {
                            lum: s,
                            hue: 0.93,
                            flags: 0,
                            glyph: Some(g),
                        };
                    }
                }
            }
        }
        Px {
            lum,
            hue,
            flags,
            glyph: None,
        }
    }

    fn galaxy(l: &Layout, x: f32, y: f32) -> f32 {
        let (ay, dx, dy) = (l.horizon * 0.02, l.w, l.horizon * 0.9);
        let len = (dx * dx + dy * dy).sqrt();
        let (nx, ny) = (dx / len, dy / len);
        let (px, py) = (x, y - ay);
        let along = px * nx + py * ny;
        let perp = -px * ny + py * nx;
        let width = 0.06 + 0.035 * noise1(along * 3.0 + 1.0);
        let core = (-(perp / width).powi(2)).exp();
        let dust = smoothstep(0.4, 0.75, noise2(along * 7.0, perp * 22.0));
        let clump = 0.5 + 0.5 * noise2(along * 14.0 + 3.0, perp * 30.0);
        core * clump * (1.0 - 0.75 * dust * core)
    }

    fn meteor(l: &Layout, x: f32, y: f32, t: f32) -> f32 {
        let k = (t - 2.2) / 0.75;
        if !(0.0..=1.0).contains(&k) {
            return 0.0;
        }
        let (sx, sy) = (l.w * 0.62, l.horizon * 0.28);
        let (ex, ey) = (l.w * 0.94, l.horizon * 0.62);
        let (dx, dy) = (ex - sx, ey - sy);
        let len = (dx * dx + dy * dy).sqrt();
        let (nx, ny) = (dx / len, dy / len);
        let (px, py) = (x - (sx + dx * k), y - (sy + dy * k));
        let along = px * nx + py * ny;
        let perp = (-px * ny + py * nx).abs();
        let tail = 0.05 + 0.12 * k.min(0.5);
        if along > 0.004 || along < -tail || perp > 0.007 {
            return 0.0;
        }
        let fade = (1.0 - k).min(k * 5.0).min(1.0);
        (1.0 + along / tail) * (1.0 - perp / 0.007) * fade
    }

    #[allow(clippy::too_many_arguments)]
    fn water(&self, l: &Layout, c: u32, r: u32, x: f32, y: f32, f: &Frame, my: f32) -> Px {
        let t = f.time;
        let depth = ((y - l.horizon) / (1.0 - l.horizon)).clamp(0.0, 1.0);
        let persp = 0.2 + depth;
        let rf = r as f32 / self.rows as f32 * 90.0;
        let wob = noise1(x * 3.0 + t * 0.35) * 2.0;
        let phase = rf * (0.75 - 0.35 * depth) - t * 2.1 + wob;
        let dx = phase.sin() * 0.03 * persp + (x * 9.0 + t * 1.3).sin() * 0.008 * persp;
        let yr = (2.0 * l.horizon - y + (phase * 0.7 + x * 5.0).sin() * 0.006 * persp).max(0.0);
        let s = Self::sky(l, x + dx, yr, f, my, None);
        let crest = 0.5 + 0.5 * (phase + x * 2.0).sin();
        let mut lum = s.lum * (0.15 + 0.75 * crest * crest) * (1.0 - 0.45 * depth);

        let up = smoothstep(l.horizon + l.moon_r, l.horizon - l.moon_r * 0.5, my);
        let sx = (x + dx * 0.5 - l.moon_x) / (l.moon_r * (0.6 + 2.4 * depth));
        let glitter = smoothstep(0.5, 0.95, crest) * (0.55 + 0.45 * noise1(x * 40.0 + t * 3.0));
        let streak = (-sx * sx).exp() * up * glitter * (0.95 - 0.35 * depth);
        let mut flags = 0;
        let mut hue = s.hue + (0.6 - s.hue) * 0.5;
        if streak > lum {
            lum = streak;
            hue = 0.93;
            if streak > 0.78 {
                flags = FLAG_MOON;
            }
        }
        let line = smoothstep(
            0.86,
            1.0,
            0.5 + 0.5 * (rf * 1.3 - t * 1.1 + x * 6.0 + wob * 1.5).sin(),
        ) * 0.09
            * (1.0 - 0.5 * depth);
        lum += line;
        let glyph = if lum < 0.17 && crest > 0.72 && hash2(c, r) > 0.45 {
            Some(GLYPH_WAVE)
        } else {
            None
        };
        Px {
            lum,
            hue,
            flags,
            glyph,
        }
    }

    fn title(&self, l: &Layout, c: u32, r: u32, f: &Frame) -> Option<Px> {
        if f.title <= 0.0 {
            return None;
        }
        let lc = c as i32 - l.title_col;
        let lr = r as i32 - l.title_row;
        if lc < 0 || lr < 0 || lc >= l.title_w || lr >= font::H as i32 * l.title_sy {
            return None;
        }
        if !font::word_pixel((lc / l.title_sx) as usize, (lr / l.title_sy) as usize) {
            return None;
        }
        let across = lc as f32 / l.title_w.max(1) as f32;
        let th = 0.55 * hash2(c ^ 0xa5a5, r) + 0.45 * across;
        let t = f.title * 1.35;
        if t >= th + 0.35 {
            let sheen = (0.5 + 0.5 * (across * 9.0 - f.time * 1.6).sin()) * 0.12;
            let g = if hash2(c, r ^ 0x77) < 0.5 { 8 } else { 9 };
            Some(Px {
                lum: 0.88 + sheen,
                hue: 0.8 + 0.2 * across,
                flags: FLAG_TITLE,
                glyph: Some(g),
            })
        } else if t >= th {
            let tick = (f.time * 22.0) as u32;
            let n = hash3(c, r, tick) % NOISE_LEN as u32;
            Some(Px {
                lum: 0.55,
                hue: 0.7,
                flags: FLAG_TITLE,
                glyph: Some(NOISE_START + n as u8),
            })
        } else {
            None
        }
    }

    pub fn render(&self, f: &Frame, out: &mut [u8]) {
        let l = &self.layout;
        let my = Self::moon_y(l, f.rise);
        let inv_c = l.w / self.cols as f32;
        let inv_r = 1.0 / self.rows as f32;
        let mut i = 0;
        for r in 0..self.rows {
            let y = (r as f32 + 0.5) * inv_r;
            for c in 0..self.cols {
                if i + CELL_BYTES > out.len() {
                    return;
                }
                let x = (c as f32 + 0.5) * inv_c;
                let px = match self.title(l, c, r, f) {
                    Some(p) => p,
                    None if y < l.horizon => Self::sky(l, x, y, f, my, Some((c, r))),
                    None => self.water(l, c, r, x, y, f, my),
                };
                let lum = px.lum.clamp(0.0, 1.0);
                let glyph = px.glyph.unwrap_or_else(|| {
                    if lum < 0.06 {
                        0
                    } else {
                        ((lum * RAMP_LEN as f32) as u8).clamp(1, RAMP_LEN - 1)
                    }
                });
                out[i] = glyph;
                out[i + 1] = (lum * 255.0) as u8;
                out[i + 2] = (px.hue.clamp(0.0, 1.0) * 255.0) as u8;
                out[i + 3] = px.flags;
                i += CELL_BYTES;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fit_grid;

    fn scene(w: f32, h: f32) -> (Scene, Vec<u8>) {
        let g = fit_grid(w, h, 1.0);
        let s = Scene::new(g.cols, g.rows, g.cell_aspect());
        let buf = vec![0; s.buffer_len()];
        (s, buf)
    }

    fn count(buf: &[u8], flag: u8) -> usize {
        buf.chunks(CELL_BYTES).filter(|c| c[3] & flag != 0).count()
    }

    fn sky_moon(s: &Scene, buf: &[u8]) -> usize {
        let horizon_row = (s.layout.horizon * s.rows as f32) as usize;
        buf.chunks(CELL_BYTES)
            .take(horizon_row * s.cols as usize)
            .filter(|c| c[3] & FLAG_MOON != 0)
            .count()
    }

    #[test]
    fn moon_hidden_at_start_and_up_at_end() {
        for (w, h) in [
            (1440.0, 900.0),
            (375.0, 812.0),
            (812.0, 375.0),
            (3440.0, 1440.0),
        ] {
            let (s, mut buf) = scene(w, h);
            s.render(&Frame::default(), &mut buf);
            assert_eq!(sky_moon(&s, &buf), 0, "{w}x{h}");
            let end = Frame {
                rise: 1.0,
                title: 1.0,
                stars: 1.0,
                time: 3.0,
                dissolve: 0.0,
            };
            s.render(&end, &mut buf);
            assert!(sky_moon(&s, &buf) > 6, "{w}x{h}");
            assert!(count(&buf, FLAG_TITLE) > 100, "{w}x{h}");
        }
    }

    #[test]
    fn moon_is_clear_of_horizon_at_clear_rise() {
        let (s, _) = scene(1440.0, 900.0);
        let cr = s.clear_rise();
        assert!(cr > 0.05 && cr < 0.95, "{cr}");
        let l = &s.layout;
        let my = Scene::moon_y(l, cr + 0.001);
        assert!(my + l.moon_r <= l.horizon - HILL_H + 1e-3);
    }

    #[test]
    fn title_spells_word_and_stays_out_of_moon() {
        for (w, h) in [(1440.0, 900.0), (375.0, 812.0), (812.0, 375.0)] {
            let (s, mut buf) = scene(w, h);
            let f = Frame {
                rise: 1.0,
                title: 1.0,
                stars: 0.0,
                time: 1.0,
                dissolve: 0.0,
            };
            s.render(&f, &mut buf);
            let lit = count(&buf, FLAG_TITLE);
            let l = &s.layout;
            let expect: usize = (0..font::word_width())
                .flat_map(|x| (0..font::H).map(move |y| (x, y)))
                .filter(|&(x, y)| font::word_pixel(x, y))
                .count()
                * (l.title_sx * l.title_sy) as usize;
            assert_eq!(lit, expect, "{w}x{h}");
            assert!(sky_moon(&s, &buf) > 0);
        }
    }

    #[test]
    fn title_noise_before_resolve() {
        let (s, mut buf) = scene(1440.0, 900.0);
        let f = Frame {
            rise: 1.0,
            title: 0.3,
            time: 1.0,
            ..Frame::default()
        };
        s.render(&f, &mut buf);
        let noisy = buf
            .chunks(CELL_BYTES)
            .filter(|c| c[3] & FLAG_TITLE != 0 && c[0] >= NOISE_START)
            .count();
        assert!(noisy > 0);
    }

    #[test]
    fn reflection_mirrors_moon() {
        let (s, mut buf) = scene(1440.0, 900.0);
        let f = Frame {
            rise: 1.0,
            time: 2.0,
            ..Frame::default()
        };
        s.render(&f, &mut buf);
        let cols = s.cols as usize;
        let h = (s.layout.horizon * s.rows as f32) as usize + 1;
        let mid = cols / 2;
        let water_mid: u32 = (h..s.rows as usize)
            .map(|r| buf[(r * cols + mid) * CELL_BYTES + 1] as u32)
            .sum();
        let water_edge: u32 = (h..s.rows as usize)
            .map(|r| buf[(r * cols + 2) * CELL_BYTES + 1] as u32)
            .sum();
        assert!(water_mid > water_edge * 2, "{water_mid} {water_edge}");
    }

    #[test]
    fn values_are_valid_on_tiny_and_odd_grids() {
        for (c, r) in [(1, 1), (2, 400), (400, 2), (60, 7)] {
            let s = Scene::new(c, r, 0.57);
            let mut buf = vec![0; s.buffer_len()];
            for k in 0..5 {
                let f = Frame {
                    time: k as f32,
                    rise: k as f32 / 4.0,
                    title: k as f32 / 4.0,
                    stars: 1.0,
                    dissolve: 0.0,
                };
                s.render(&f, &mut buf);
                assert!(buf
                    .chunks(CELL_BYTES)
                    .all(|c| (c[0] as usize) < crate::glyph_count()));
            }
        }
        let s = Scene::new(10, 10, 0.57);
        s.render(&Frame::default(), &mut [0u8; 7]);
    }
}
