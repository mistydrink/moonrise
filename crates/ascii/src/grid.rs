pub const MAX_DPR: f32 = 1.5;
pub const MIN_COLS: u32 = 60;
pub const MAX_COLS: u32 = 240;
const CELL_CSS_W: f32 = 8.0;
const CELL_RATIO: f32 = 1.75;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridSpec {
    pub cols: u32,
    pub rows: u32,
    pub cell_w: u32,
    pub cell_h: u32,
    pub dpr: f32,
}

impl GridSpec {
    pub fn canvas_w(&self) -> u32 {
        self.cols * self.cell_w
    }

    pub fn canvas_h(&self) -> u32 {
        self.rows * self.cell_h
    }

    pub fn cells(&self) -> usize {
        self.cols as usize * self.rows as usize
    }

    pub fn cell_aspect(&self) -> f32 {
        self.cell_w as f32 / self.cell_h as f32
    }
}

pub fn fit_grid(css_w: f32, css_h: f32, dpr: f32) -> GridSpec {
    let dpr = if dpr.is_finite() && dpr > 0.0 {
        dpr.clamp(1.0, MAX_DPR)
    } else {
        1.0
    };
    let w = if css_w.is_finite() {
        css_w.max(1.0)
    } else {
        1.0
    };
    let h = if css_h.is_finite() {
        css_h.max(1.0)
    } else {
        1.0
    };
    let mut cw = (w / MIN_COLS as f32).clamp(4.0, CELL_CSS_W);
    if w / cw > MAX_COLS as f32 {
        cw = w / MAX_COLS as f32;
    }
    let cell_w = (cw * dpr).floor().max(1.0) as u32;
    let cell_h = (cell_w as f32 * CELL_RATIO).round().max(2.0) as u32;
    let px_w = (w * dpr).ceil() as u32;
    let px_h = (h * dpr).ceil() as u32;
    GridSpec {
        cols: px_w.div_ceil(cell_w).max(1),
        rows: px_h.div_ceil(cell_h).max(1),
        cell_w,
        cell_h,
        dpr,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_portrait_keeps_min_cols() {
        let g = fit_grid(375.0, 812.0, 3.0);
        assert_eq!(g.dpr, MAX_DPR);
        assert!(g.cols >= MIN_COLS, "{g:?}");
        assert!(g.rows > g.cols);
        assert!(g.canvas_w() as f32 >= 375.0 * MAX_DPR);
        assert!(g.canvas_h() as f32 >= 812.0 * MAX_DPR);
    }

    #[test]
    fn desktop_uses_eight_px_cells() {
        let g = fit_grid(1440.0, 900.0, 1.0);
        assert_eq!(g.cell_w, 8);
        assert_eq!(g.cell_h, 14);
        assert_eq!(g.cols, 180);
    }

    #[test]
    fn ultra_wide_is_capped() {
        let g = fit_grid(5120.0, 1440.0, 2.0);
        assert!(g.cols <= MAX_COLS * 21 / 20, "{g:?}");
        assert!(g.canvas_w() as f32 >= 5120.0 * MAX_DPR);
    }

    #[test]
    fn short_landscape_has_rows() {
        let g = fit_grid(812.0, 375.0, 2.0);
        assert!(g.rows >= 20, "{g:?}");
    }

    #[test]
    fn garbage_input_is_safe() {
        for (w, h, d) in [
            (0.0, 0.0, 0.0),
            (f32::NAN, 10.0, f32::INFINITY),
            (-5.0, -5.0, -1.0),
            (1.0, 1.0, 1.0),
        ] {
            let g = fit_grid(w, h, d);
            assert!(g.cols >= 1 && g.rows >= 1 && g.cell_w >= 1 && g.cell_h >= 2);
        }
    }
}
