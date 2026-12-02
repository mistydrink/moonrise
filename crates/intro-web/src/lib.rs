mod backdrop;
mod draw;
mod gl;

use moonrise_ascii::{fit_grid, Frame, GridSpec, Scene, Timeline};
use moonrise_data::{format_bp, format_cents, momentum, parse_price, validate_callout, Book, Side};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

#[wasm_bindgen]
pub struct Intro {
    gpu: Option<gl::Gpu>,
    canvas: HtmlCanvasElement,
    font: String,
    scene: Scene,
    grid: GridSpec,
    timeline: Timeline,
    buf: Vec<u8>,
    last_ms: Option<f64>,
    progress: f32,
    loaded: bool,
    frame: Frame,
}

#[wasm_bindgen]
impl Intro {
    #[wasm_bindgen(constructor)]
    pub fn new(
        canvas: HtmlCanvasElement,
        font: String,
        returning: bool,
        reduced: bool,
    ) -> Result<Intro, JsValue> {
        let gpu = gl::Gpu::new(&canvas)?;
        let grid = fit_grid(1.0, 1.0, 1.0);
        let scene = Scene::new(grid.cols, grid.rows, grid.cell_aspect());
        Ok(Intro {
            gpu: Some(gpu),
            canvas,
            font,
            buf: vec![0; scene.buffer_len()],
            scene,
            grid,
            timeline: Timeline::new(returning, reduced),
            last_ms: None,
            progress: 0.0,
            loaded: false,
            frame: Frame::default(),
        })
    }

    pub fn resize(&mut self, css_w: f32, css_h: f32, dpr: f32) -> Result<(), JsValue> {
        let g = fit_grid(css_w, css_h, dpr);
        if g == self.grid {
            return Ok(());
        }
        let cell_changed = g.cell_w != self.grid.cell_w || g.cell_h != self.grid.cell_h;
        self.grid = g;
        self.scene.resize(g.cols, g.rows, g.cell_aspect());
        self.buf.resize(self.scene.buffer_len(), 0);
        self.canvas.set_width(g.canvas_w());
        self.canvas.set_height(g.canvas_h());
        let style = self.canvas.style();
        style.set_property("width", &format!("{}px", g.canvas_w() as f32 / g.dpr))?;
        style.set_property("height", &format!("{}px", g.canvas_h() as f32 / g.dpr))?;
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.resize_cells(g.cols, g.rows)?;
            if cell_changed || !gpu.has_atlas() {
                gpu.build_atlas(g.cell_w, g.cell_h, &self.font)?;
            }
        }
        Ok(())
    }

    pub fn set_progress(&mut self, p: f32, loaded: bool) {
        self.progress = p;
        self.loaded = loaded;
    }

    pub fn frame(&mut self, now_ms: f64) -> u8 {
        let dt = match self.last_ms {
            Some(prev) => ((now_ms - prev) / 1000.0) as f32,
            None => 0.0,
        };
        self.last_ms = Some(now_ms);
        let clear = self.scene.clear_rise();
        self.frame = self.timeline.step(dt, self.progress, self.loaded, clear);
        self.scene.render(&self.frame, &mut self.buf);
        let (mx, my) = self.scene.moon_cell(&self.frame);
        if let Some(gpu) = self.gpu.as_ref() {
            gpu.draw(&self.grid, &self.buf, self.frame.dissolve, mx, my);
        }
        self.timeline.phase() as u8
    }

    pub fn begin_handoff(&mut self) {
        self.timeline.begin_dissolve();
    }

    pub fn phase(&self) -> u8 {
        self.timeline.phase() as u8
    }

    pub fn elapsed(&self) -> f32 {
        self.timeline.elapsed()
    }

    pub fn cells(&self) -> u32 {
        self.grid.cols * self.grid.rows
    }

    pub fn release(&mut self) {
        if let Some(gpu) = self.gpu.take() {
            gpu.release();
        }
        self.buf = Vec::new();
    }
}

#[wasm_bindgen]
pub struct Feed {
    book: Book,
}

#[wasm_bindgen]
impl Feed {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Feed {
        Feed { book: Book::new() }
    }

    pub fn apply(&mut self, text: &str) -> u32 {
        self.book.apply(text)
    }

    pub fn quote_count(&self) -> u32 {
        self.book.quotes().len() as u32
    }

    pub fn quote_sym(&self, i: u32) -> String {
        self.q(i).map(|q| q.sym.clone()).unwrap_or_default()
    }

    pub fn quote_price(&self, i: u32) -> String {
        self.q(i).map(|q| format_cents(q.price)).unwrap_or_default()
    }

    pub fn quote_change(&self, i: u32) -> String {
        self.q(i)
            .map(|q| format_bp(q.change_bp()))
            .unwrap_or_default()
    }

    pub fn quote_dir(&self, i: u32) -> i32 {
        self.q(i)
            .map(|q| q.change_bp().signum() as i32)
            .unwrap_or(0)
    }

    pub fn quote_version(&self, i: u32) -> u32 {
        self.q(i).map(|q| q.version).unwrap_or(0)
    }

    pub fn seed_history(&mut self, seed: f64) {
        self.book.seed_history(seed as u64);
    }

    pub fn quote_high(&self, i: u32) -> String {
        self.q(i)
            .map(|q| format_cents(q.high()))
            .unwrap_or_default()
    }

    pub fn quote_low(&self, i: u32) -> String {
        self.q(i).map(|q| format_cents(q.low())).unwrap_or_default()
    }

    pub fn quote_open(&self, i: u32) -> String {
        self.q(i).map(|q| format_cents(q.open)).unwrap_or_default()
    }

    pub fn signal_dir(&self, i: u32) -> i32 {
        self.q(i).map_or(0, |q| momentum(q.history()).0)
    }

    pub fn signal_conf(&self, i: u32) -> u32 {
        self.q(i).map_or(0, |q| momentum(q.history()).1)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_chart(
        &self,
        canvas: &HtmlCanvasElement,
        i: u32,
        w: f64,
        h: f64,
        dpr: f64,
        hover: f64,
        line: &str,
        area: &str,
        grid: &str,
        text: &str,
        font: &str,
    ) -> Result<String, JsValue> {
        let Some(q) = self.q(i) else {
            return Ok(String::new());
        };
        let p = draw::Palette {
            line: line.into(),
            area: area.into(),
            grid: grid.into(),
            text: text.into(),
            font: font.into(),
        };
        draw::chart(canvas, &draw::prices(q.history()), w, h, dpr, hover, &p)
    }

    pub fn draw_spark(
        &self,
        canvas: &HtmlCanvasElement,
        i: u32,
        w: f64,
        h: f64,
        dpr: f64,
        color: &str,
    ) -> Result<(), JsValue> {
        match self.q(i) {
            Some(q) => draw::sparkline(canvas, &draw::prices(q.history()), w, h, dpr, color),
            None => Ok(()),
        }
    }

    pub fn callout_count(&self) -> u32 {
        self.book.callouts().len() as u32
    }

    pub fn callout_id(&self, i: u32) -> f64 {
        self.c(i).map(|c| c.id as f64).unwrap_or(-1.0)
    }

    pub fn callout_ts(&self, i: u32) -> f64 {
        self.c(i).map(|c| c.ts as f64).unwrap_or(0.0)
    }

    pub fn callout_author(&self, i: u32) -> String {
        self.c(i).map(|c| c.author.clone()).unwrap_or_default()
    }

    pub fn callout_long(&self, i: u32) -> bool {
        self.c(i).is_some_and(|c| c.side == Side::Long)
    }

    pub fn callout_sym(&self, i: u32) -> String {
        self.c(i).map(|c| c.sym.clone()).unwrap_or_default()
    }

    pub fn callout_entry(&self, i: u32) -> String {
        self.c(i).map(|c| format_cents(c.entry)).unwrap_or_default()
    }

    pub fn callout_target(&self, i: u32) -> String {
        self.c(i)
            .map(|c| format_cents(c.target))
            .unwrap_or_default()
    }

    fn q(&self, i: u32) -> Option<&moonrise_data::Quote> {
        self.book.quotes().get(i as usize)
    }

    fn c(&self, i: u32) -> Option<&moonrise_data::Callout> {
        self.book.callouts().get(i as usize)
    }
}

#[wasm_bindgen]
pub fn make_callout(
    id: f64,
    ts: f64,
    author: &str,
    side: &str,
    sym: &str,
    entry: &str,
    target: &str,
) -> String {
    let sym = sym.trim();
    if validate_callout(sym, side, entry, target) != 0 {
        return String::new();
    }
    match (parse_price(entry), parse_price(target)) {
        (Some(e), Some(t)) => format!(
            "c {} {} {author} {side} {sym} {e} {t}",
            id as u64, ts as i64
        ),
        _ => String::new(),
    }
}

#[wasm_bindgen]
pub fn check_callout(sym: &str, side: &str, entry: &str, target: &str) -> u32 {
    validate_callout(sym, side, entry, target)
}

impl Default for Feed {
    fn default() -> Self {
        Self::new()
    }
}

fn palette(line: &str, area: &str, grid: &str, text: &str, font: &str) -> draw::Palette {
    draw::Palette {
        line: line.into(),
        area: area.into(),
        grid: grid.into(),
        text: text.into(),
        font: font.into(),
    }
}

#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn draw_series(
    canvas: &HtmlCanvasElement,
    values: Vec<f64>,
    w: f64,
    h: f64,
    dpr: f64,
    hover: f64,
    line: &str,
    area: &str,
    grid: &str,
    text: &str,
    font: &str,
) -> Result<String, JsValue> {
    draw::chart(
        canvas,
        &values,
        w,
        h,
        dpr,
        hover,
        &palette(line, area, grid, text, font),
    )
}

#[wasm_bindgen]
pub fn draw_spark_values(
    canvas: &HtmlCanvasElement,
    values: Vec<f64>,
    w: f64,
    h: f64,
    dpr: f64,
    color: &str,
) -> Result<(), JsValue> {
    draw::sparkline(canvas, &values, w, h, dpr, color)
}

#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn draw_bars(
    canvas: &HtmlCanvasElement,
    values: Vec<f64>,
    w: f64,
    h: f64,
    dpr: f64,
    hover: f64,
    up: &str,
    down: &str,
    grid: &str,
    text: &str,
    font: &str,
) -> Result<String, JsValue> {
    draw::bars(
        canvas,
        &values,
        w,
        h,
        dpr,
        hover,
        up,
        down,
        &palette(text, "", grid, text, font),
    )
}

#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn draw_candles(
    canvas: &HtmlCanvasElement,
    ohlc: Vec<f64>,
    ema: Vec<f64>,
    marks: Vec<u32>,
    w: f64,
    h: f64,
    dpr: f64,
    hover: f64,
    up: &str,
    down: &str,
    line: &str,
    grid: &str,
    text: &str,
    font: &str,
) -> Result<String, JsValue> {
    draw::candles(
        canvas,
        &ohlc,
        &ema,
        &marks,
        w,
        h,
        dpr,
        hover,
        up,
        down,
        &palette(line, "", grid, text, font),
    )
}

#[wasm_bindgen]
pub fn pack_layout(spans: Vec<u8>, cols: u8) -> Vec<u16> {
    let spans: Vec<moonrise_grid::Span> = spans
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| moonrise_grid::Span { w: c[0], h: c[1] })
        .collect();
    let (cells, rows) = moonrise_grid::pack(&spans, cols);
    let mut out = Vec::with_capacity(cells.len() * 4 + 1);
    for c in cells {
        out.extend_from_slice(&[c.x as u16, c.y, c.w as u16, c.h as u16]);
    }
    out.push(rows);
    out
}
