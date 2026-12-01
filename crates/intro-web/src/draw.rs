use moonrise_chart::{bounds, decimals, index_at, label, pad, scale, ticks, x_at};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

pub struct Palette {
    pub line: String,
    pub area: String,
    pub grid: String,
    pub text: String,
    pub font: String,
}

fn ctx(canvas: &HtmlCanvasElement) -> Result<CanvasRenderingContext2d, JsValue> {
    canvas
        .get_context("2d")?
        .ok_or_else(|| JsValue::from_str("2d"))?
        .dyn_into::<CanvasRenderingContext2d>()
        .map_err(|_| JsValue::from_str("2d"))
}

fn prices(h: &std::collections::VecDeque<i64>) -> Vec<f64> {
    h.iter().map(|&v| v as f64 / 100.0).collect()
}

pub fn sparkline(
    canvas: &HtmlCanvasElement,
    h: &std::collections::VecDeque<i64>,
    w: f64,
    ht: f64,
    dpr: f64,
    color: &str,
) -> Result<(), JsValue> {
    canvas.set_width((w * dpr) as u32);
    canvas.set_height((ht * dpr) as u32);
    let c = ctx(canvas)?;
    c.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0)?;
    c.clear_rect(0.0, 0.0, w, ht);
    let v = prices(h);
    let Some(r) = bounds(&v).map(|r| pad(r, 0.1)) else {
        return Ok(());
    };
    c.set_stroke_style_str(color);
    c.set_line_width(1.5);
    c.set_line_join("round");
    c.begin_path();
    for (i, &p) in v.iter().enumerate() {
        let x = x_at(i, v.len(), 1.0, w - 1.0);
        let y = scale(p, r, 2.0, ht - 2.0);
        if i == 0 {
            c.move_to(x, y);
        } else {
            c.line_to(x, y);
        }
    }
    c.stroke();
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn chart(
    canvas: &HtmlCanvasElement,
    h: &std::collections::VecDeque<i64>,
    w: f64,
    ht: f64,
    dpr: f64,
    hover: f64,
    p: &Palette,
) -> Result<String, JsValue> {
    canvas.set_width((w * dpr) as u32);
    canvas.set_height((ht * dpr) as u32);
    let c = ctx(canvas)?;
    c.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0)?;
    c.clear_rect(0.0, 0.0, w, ht);
    let v = prices(h);
    let Some(r) = bounds(&v).map(|r| pad(r, 0.12)) else {
        return Ok(String::new());
    };
    let axis = 56.0;
    let (left, right, top, bottom) = (0.0, w - axis, 8.0, ht - 8.0);
    let tk = ticks(r, 3);
    let step = if tk.len() > 1 { tk[1] - tk[0] } else { 1.0 };
    let dec = decimals(step).max(2);
    c.set_font(&p.font);
    c.set_text_baseline("middle");
    c.set_text_align("left");
    c.set_line_width(1.0);
    for &t in &tk {
        let y = scale(t, r, top, bottom).round() + 0.5;
        c.set_stroke_style_str(&p.grid);
        c.begin_path();
        c.move_to(left, y);
        c.line_to(right, y);
        c.stroke();
        c.set_fill_style_str(&p.text);
        c.fill_text(&label(t, dec), right + 8.0, y)?;
    }
    let pts: Vec<(f64, f64)> = v
        .iter()
        .enumerate()
        .map(|(i, &q)| (x_at(i, v.len(), left, right), scale(q, r, top, bottom)))
        .collect();
    if let Some(&(x0, _)) = pts.first() {
        c.begin_path();
        c.move_to(x0, bottom);
        for &(x, y) in &pts {
            c.line_to(x, y);
        }
        c.line_to(pts[pts.len() - 1].0, bottom);
        c.close_path();
        c.set_fill_style_str(&p.area);
        c.fill();
    }
    c.set_stroke_style_str(&p.line);
    c.set_line_width(2.0);
    c.set_line_join("round");
    c.begin_path();
    for (i, &(x, y)) in pts.iter().enumerate() {
        if i == 0 {
            c.move_to(x, y);
        } else {
            c.line_to(x, y);
        }
    }
    c.stroke();
    if hover < 0.0 || pts.is_empty() {
        return Ok(String::new());
    }
    let i = index_at(hover, pts.len(), left, right);
    let (x, y) = pts[i];
    let xs = x.round() + 0.5;
    c.set_stroke_style_str(&p.text);
    c.set_line_width(1.0);
    c.begin_path();
    c.move_to(xs, top);
    c.line_to(xs, bottom);
    c.stroke();
    c.set_fill_style_str(&p.line);
    c.begin_path();
    c.arc(x, y, 3.5, 0.0, std::f64::consts::TAU)?;
    c.fill();
    Ok(label(v[i], 2))
}
