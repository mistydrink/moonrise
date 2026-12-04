use crate::gl::{err, shader, VERT};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{
    HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlProgram, WebGlUniformLocation,
};

const FRAG: &str = r#"#version 300 es
precision highp float;
uniform vec2 u_res;
uniform float u_time;
uniform float u_scroll;
uniform float u_reeds;
uniform vec2 u_ptr;
uniform vec3 u_tint;
uniform float u_tint_amt;
out vec4 o;

float hash(vec2 p) {
  p = fract(p * vec2(123.34, 456.21));
  p += dot(p, p + 45.32);
  return fract(p.x * p.y);
}

vec3 scene(vec2 p, float asp) {
  float rise = smoothstep(0.0, 1.0, u_scroll);
  vec3 col = mix(vec3(0.063, 0.082, 0.192), vec3(0.016, 0.024, 0.078), smoothstep(0.0, 1.0, p.y));
  float r = 0.36;
  vec2 mc = vec2(asp * 0.68, mix(0.74, 0.2, rise)) + u_ptr * vec2(0.025, 0.018);
  vec2 d = p - mc;
  float dist = length(d);
  float halo = exp(-max(dist - r, 0.0) * 7.0);
  col += vec3(0.09, 0.15, 0.4) * halo * (0.35 + 0.4 * rise);
  if (dist < r + 0.002) {
    vec3 n = vec3(d / r, 0.0);
    n.z = sqrt(max(0.0, 1.0 - dot(n.xy, n.xy)));
    vec3 l = normalize(vec3(-0.6, -0.7, 0.45));
    float diff = max(dot(n, l), 0.0);
    float rim = pow(1.0 - n.z, 2.5);
    vec3 moon = vec3(0.02, 0.03, 0.08) + vec3(0.5, 0.57, 0.8) * pow(diff, 1.7) + vec3(0.78, 0.84, 1.0) * rim * pow(diff, 0.6) * 0.75;
    moon = mix(moon, moon * u_tint * 1.35, u_tint_amt * diff);
    col = mix(col, moon, smoothstep(r + 0.002, r - 0.006, dist));
  }
  float x = p.x / asp;
  float ry = 1.05 - 0.95 * x + 0.05 * sin(x * 5.0 + u_time * 0.12) - 0.25 * rise;
  float dd = abs(p.y - ry);
  col += vec3(0.62, 0.72, 1.0) * exp(-dd * 110.0) * 0.45 + vec3(0.1, 0.16, 0.4) * exp(-dd * 12.0) * 0.35;
  return col;
}

void main() {
  vec2 uv = gl_FragCoord.xy / u_res;
  uv.y = 1.0 - uv.y;
  float asp = u_res.x / u_res.y;
  vec2 p = vec2(uv.x * asp, uv.y);
  float w = 0.06;
  float f = fract((p.x + u_scroll * 0.04 - u_ptr.x * 0.012) / w);
  float k = f - 0.5;
  float bend = k * abs(k) * 2.0;
  float wob = 0.004 * sin(p.y * 9.0 + u_time * 0.35);
  float mask = u_reeds * smoothstep(asp * 0.95, asp * 0.45, p.x);
  vec2 q = p + vec2((bend * 0.075 + wob) * mask, 0.0);
  vec3 col = scene(q, asp);
  float flute = 0.86 + 0.22 * sin(f * 3.14159);
  col *= mix(1.0, flute, mask);
  float edge = exp(-f * 30.0) * mask;
  float near = exp(-pow((uv.x - (0.5 + 0.5 * u_ptr.x)) * 5.0, 2.0));
  col += vec3(0.05, 0.07, 0.16) * edge * (1.0 + 2.2 * near);
  col += u_tint * edge * u_tint_amt * 0.3;
  col *= 1.0 - 0.45 * pow(length(uv - vec2(0.55, 0.45)) * 1.15, 2.2);
  col += (hash(floor(gl_FragCoord.xy)) - 0.5) * 0.006;
  o = vec4(max(col, 0.0), 1.0);
}
"#;

#[wasm_bindgen]
pub struct Backdrop {
    canvas: HtmlCanvasElement,
    gl: Gl,
    program: WebGlProgram,
    res: Option<WebGlUniformLocation>,
    time: Option<WebGlUniformLocation>,
    scroll: Option<WebGlUniformLocation>,
    reeds: Option<WebGlUniformLocation>,
    ptr: Option<WebGlUniformLocation>,
    tint: Option<WebGlUniformLocation>,
    tint_amt: Option<WebGlUniformLocation>,
    w: u32,
    h: u32,
}

#[wasm_bindgen]
impl Backdrop {
    #[wasm_bindgen(constructor)]
    pub fn new(canvas: HtmlCanvasElement) -> Result<Backdrop, JsValue> {
        let opts = js_sys::Object::new();
        js_sys::Reflect::set(&opts, &"antialias".into(), &false.into())?;
        js_sys::Reflect::set(&opts, &"depth".into(), &false.into())?;
        js_sys::Reflect::set(&opts, &"alpha".into(), &false.into())?;
        let gl: Gl = canvas
            .get_context_with_context_options("webgl2", &opts)?
            .ok_or_else(|| err("webgl2"))?
            .dyn_into()?;
        let vs = shader(&gl, Gl::VERTEX_SHADER, VERT)?;
        let fs = shader(&gl, Gl::FRAGMENT_SHADER, FRAG)?;
        let program = gl.create_program().ok_or_else(|| err("program"))?;
        gl.attach_shader(&program, &vs);
        gl.attach_shader(&program, &fs);
        gl.link_program(&program);
        if !gl
            .get_program_parameter(&program, Gl::LINK_STATUS)
            .as_bool()
            .unwrap_or(false)
        {
            return Err(err(&gl.get_program_info_log(&program).unwrap_or_default()));
        }
        gl.delete_shader(Some(&vs));
        gl.delete_shader(Some(&fs));
        gl.use_program(Some(&program));
        let loc = |n: &str| gl.get_uniform_location(&program, n);
        let b = Backdrop {
            res: loc("u_res"),
            time: loc("u_time"),
            scroll: loc("u_scroll"),
            reeds: loc("u_reeds"),
            ptr: loc("u_ptr"),
            tint: loc("u_tint"),
            tint_amt: loc("u_tint_amt"),
            canvas,
            gl,
            program,
            w: 0,
            h: 0,
        };
        b.gl.uniform1f(b.reeds.as_ref(), 1.0);
        Ok(b)
    }

    pub fn resize(&mut self, css_w: f32, css_h: f32, scale: f32) {
        let s = if scale.is_finite() {
            scale.clamp(0.25, 1.5)
        } else {
            0.6
        };
        let w = (css_w.max(1.0) * s).round().min(2400.0) as u32;
        let h = (css_h.max(1.0) * s).round().min(1600.0) as u32;
        if w == self.w && h == self.h {
            return;
        }
        self.w = w;
        self.h = h;
        self.canvas.set_width(w);
        self.canvas.set_height(h);
        self.gl.viewport(0, 0, w as i32, h as i32);
        self.gl.uniform2f(self.res.as_ref(), w as f32, h as f32);
    }

    pub fn set_pointer(&self, x: f32, y: f32) {
        let c = |v: f32| {
            if v.is_finite() {
                v.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        };
        self.gl.uniform2f(self.ptr.as_ref(), c(x), c(y));
    }

    pub fn set_tint(&self, r: f32, g: f32, b: f32, amount: f32) {
        let c = |v: f32| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        self.gl.uniform3f(self.tint.as_ref(), c(r), c(g), c(b));
        self.gl.uniform1f(self.tint_amt.as_ref(), c(amount));
    }

    pub fn set_reeds(&self, amount: f32) {
        self.gl
            .uniform1f(self.reeds.as_ref(), amount.clamp(0.0, 1.0));
    }

    pub fn draw(&self, time: f32, scroll: f32) {
        self.gl.uniform1f(self.time.as_ref(), time);
        self.gl
            .uniform1f(self.scroll.as_ref(), scroll.clamp(0.0, 1.0));
        self.gl.draw_arrays(Gl::TRIANGLES, 0, 3);
    }

    pub fn release(&self) {
        self.gl.delete_program(Some(&self.program));
    }
}
