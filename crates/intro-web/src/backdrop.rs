use crate::gl::{err, shader, VERT};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{
    HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlFramebuffer, WebGlProgram, WebGlTexture,
    WebGlUniformLocation,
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
uniform vec2 u_origin;
uniform float u_zoom;
uniform float u_rise;
uniform float u_water;
uniform float u_text_rev;
uniform float u_text_a;
uniform float u_cell_s;
uniform sampler2D u_text;
out vec4 o;

const float HZ = 0.74;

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
  mc.y = mix(HZ + r + 0.06, mc.y, u_rise);
  vec2 d = p - mc;
  float dist = length(d);
  float halo = exp(-max(dist - r, 0.0) * 7.0);
  col += vec3(0.09, 0.15, 0.4) * halo * (0.35 + 0.4 * rise) * u_rise;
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
  col += (vec3(0.62, 0.72, 1.0) * exp(-dd * 110.0) * 0.45 + vec3(0.1, 0.16, 0.4) * exp(-dd * 12.0) * 0.35) * smoothstep(0.0, 0.5, u_rise);
  return col;
}

void main() {
  vec2 frag = (gl_FragCoord.xy - u_origin) / u_zoom + u_origin;
  vec2 uv = frag / u_res;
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
  if (u_water > 0.001) {
    vec3 wc = col;
    if (p.y > HZ) {
      float kk = (p.y - HZ) / (1.0 - HZ);
      float py = frag.y;
      vec2 rp = vec2(p.x + sin(py * 0.17 + u_time * 2.2) * 0.006 * kk + sin(py * 0.045 - u_time * 0.9) * 0.003, 2.0 * HZ - p.y);
      wc = scene(rp, asp) * (0.38 + 0.5 * (1.0 - kk)) + vec3(0.0, 0.012, 0.05);
      wc += vec3(0.06, 0.1, 0.3) * (1.0 - kk) * 0.8;
      wc += vec3(0.3, 0.55, 1.0) * pow(abs(sin(py * 0.35 + u_time * 1.5 + frag.x * 0.006)), 10.0) * 0.45 * (1.0 - kk * 0.7);
    }
    wc += vec3(0.35, 0.6, 1.0) * exp(-abs(p.y - HZ) / 0.007) * 0.65;
    col = mix(col, wc, u_water);
  }
  float flute = 0.86 + 0.22 * sin(f * 3.14159);
  col *= mix(1.0, flute, mask);
  float edge = exp(-f * 30.0) * mask;
  float near = exp(-pow((uv.x - (0.5 + 0.5 * u_ptr.x)) * 5.0, 2.0));
  col += vec3(0.05, 0.07, 0.16) * edge * (1.0 + 2.2 * near);
  col += u_tint * edge * u_tint_amt * 0.3;
  col *= 1.0 - 0.45 * pow(length(uv - vec2(0.55, 0.45)) * 1.15, 2.2);
  col += (hash(floor(gl_FragCoord.xy)) - 0.5) * 0.006;
  if (u_text_a > 0.001) {
    vec2 tu = frag / u_res;
    vec4 tx = vec4(0.0);
    for (int i = -1; i <= 1; i++) {
      for (int j = -1; j <= 1; j++) {
        vec4 s = texture(u_text, (frag + vec2(float(i), float(j)) * u_cell_s * 0.34) / u_res);
        if (s.a > tx.a) tx = s;
      }
    }
    tx *= step(0.0, tu.x) * step(tu.x, 1.0) * step(0.0, tu.y) * step(tu.y, 1.0);
    float sweep = step(tu.x + (1.0 - tu.y) * 0.35, u_text_rev * 1.4);
    col = mix(col, tx.rgb, tx.a * sweep * u_text_a);
  }
  o = vec4(max(col, 0.0), 1.0);
}
"#;

const ASCII: &str = r#"#version 300 es
precision highp float;
uniform sampler2D u_scene;
uniform sampler2D u_glyphs;
uniform vec2 u_res;
uniform float u_cell;
uniform float u_mix;
uniform float u_count;
uniform float u_rev;
out vec4 o;

float h(vec2 p) {
  return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

void main() {
  vec2 p = gl_FragCoord.xy;
  vec2 cell = floor(p / u_cell);
  vec3 s = texture(u_scene, (cell + 0.5) * u_cell / u_res).rgb;
  float l = clamp(dot(s, vec3(0.299, 0.587, 0.114)) * 1.9, 0.0, 1.0);
  float g = floor(l * (u_count - 1.0) + 0.5);
  vec2 ic = fract(p / u_cell);
  float gy = texture(u_glyphs, vec2((g + ic.x) / u_count, 1.0 - ic.y)).r;
  vec3 ne = mix(vec3(0.5, 0.28, 1.0), vec3(0.498, 0.839, 1.0), smoothstep(0.12, 0.55, l));
  ne = mix(ne, vec3(1.0), smoothstep(0.72, 1.0, l));
  vec3 a = ne * gy * (0.4 + l * 1.3);
  float rt = 1.0 - (cell.y + 0.5) * u_cell / u_res.y;
  a *= step(rt, u_rev + h(cell.yy) * 0.04);
  float t = clamp((u_mix * 1.25 - h(cell)) / 0.25, 0.0, 1.0);
  vec3 real = texture(u_scene, p / u_res).rgb;
  o = vec4(mix(a, real, t), 1.0);
}
"#;

type Loc = Option<WebGlUniformLocation>;

struct SceneU {
    res: Loc,
    time: Loc,
    scroll: Loc,
    reeds: Loc,
    ptr: Loc,
    tint: Loc,
    tint_amt: Loc,
    origin: Loc,
    zoom: Loc,
    rise: Loc,
    water: Loc,
    text_rev: Loc,
    text_a: Loc,
    cell_s: Loc,
}

struct AsciiU {
    res: Loc,
    cell: Loc,
    mix: Loc,
    count: Loc,
    rev: Loc,
}

#[wasm_bindgen]
pub struct Backdrop {
    canvas: HtmlCanvasElement,
    gl: Gl,
    program: WebGlProgram,
    ascii: WebGlProgram,
    u: SceneU,
    a: AsciiU,
    fbo: WebGlFramebuffer,
    scene_tex: WebGlTexture,
    glyphs: Option<WebGlTexture>,
    text: Option<WebGlTexture>,
    glyph_count: f32,
    intro: bool,
    cell: f32,
    mix: f32,
    rev: f32,
    w: u32,
    h: u32,
}

fn link(gl: &Gl, frag: &str) -> Result<WebGlProgram, JsValue> {
    let vs = shader(gl, Gl::VERTEX_SHADER, VERT)?;
    let fs = shader(gl, Gl::FRAGMENT_SHADER, frag)?;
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
    Ok(program)
}

fn texture(gl: &Gl) -> Result<WebGlTexture, JsValue> {
    let t = gl.create_texture().ok_or_else(|| err("texture"))?;
    gl.bind_texture(Gl::TEXTURE_2D, Some(&t));
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, Gl::LINEAR as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MAG_FILTER, Gl::LINEAR as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE as i32);
    Ok(t)
}

fn clamp01(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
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
        let program = link(&gl, FRAG)?;
        let ascii = link(&gl, ASCII)?;
        let sl = |n: &str| gl.get_uniform_location(&program, n);
        let u = SceneU {
            res: sl("u_res"),
            time: sl("u_time"),
            scroll: sl("u_scroll"),
            reeds: sl("u_reeds"),
            ptr: sl("u_ptr"),
            tint: sl("u_tint"),
            tint_amt: sl("u_tint_amt"),
            origin: sl("u_origin"),
            zoom: sl("u_zoom"),
            rise: sl("u_rise"),
            water: sl("u_water"),
            text_rev: sl("u_text_rev"),
            text_a: sl("u_text_a"),
            cell_s: sl("u_cell_s"),
        };
        let text_unit = sl("u_text");
        let al = |n: &str| gl.get_uniform_location(&ascii, n);
        let a = AsciiU {
            res: al("u_res"),
            cell: al("u_cell"),
            mix: al("u_mix"),
            count: al("u_count"),
            rev: al("u_rev"),
        };
        gl.use_program(Some(&ascii));
        gl.uniform1i(al("u_scene").as_ref(), 0);
        gl.uniform1i(al("u_glyphs").as_ref(), 1);
        gl.use_program(Some(&program));
        gl.uniform1i(text_unit.as_ref(), 2);
        gl.uniform1f(u.reeds.as_ref(), 1.0);
        gl.uniform1f(u.zoom.as_ref(), 1.0);
        gl.uniform1f(u.rise.as_ref(), 1.0);
        let scene_tex = texture(&gl)?;
        let fbo = gl.create_framebuffer().ok_or_else(|| err("framebuffer"))?;
        Ok(Backdrop {
            canvas,
            gl,
            program,
            ascii,
            u,
            a,
            fbo,
            scene_tex,
            glyphs: None,
            text: None,
            glyph_count: 1.0,
            intro: false,
            cell: 8.0,
            mix: 1.0,
            rev: 1.0,
            w: 0,
            h: 0,
        })
    }

    pub fn width(&self) -> u32 {
        self.w
    }

    pub fn height(&self) -> u32 {
        self.h
    }

    pub fn resize(&mut self, css_w: f32, css_h: f32, scale: f32) -> Result<(), JsValue> {
        let s = if scale.is_finite() {
            scale.clamp(0.25, 1.5)
        } else {
            0.6
        };
        let w = (css_w.max(1.0) * s).round().min(3200.0) as u32;
        let h = (css_h.max(1.0) * s).round().min(2000.0) as u32;
        if w == self.w && h == self.h {
            return Ok(());
        }
        self.w = w;
        self.h = h;
        self.canvas.set_width(w);
        self.canvas.set_height(h);
        let gl = &self.gl;
        gl.viewport(0, 0, w as i32, h as i32);
        gl.use_program(Some(&self.program));
        gl.uniform2f(self.u.res.as_ref(), w as f32, h as f32);
        gl.use_program(Some(&self.ascii));
        gl.uniform2f(self.a.res.as_ref(), w as f32, h as f32);
        gl.use_program(Some(&self.program));
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&self.scene_tex));
        gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
            Gl::TEXTURE_2D,
            0,
            Gl::RGBA8 as i32,
            w as i32,
            h as i32,
            0,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            None,
        )?;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&self.fbo));
        gl.framebuffer_texture_2d(
            Gl::FRAMEBUFFER,
            Gl::COLOR_ATTACHMENT0,
            Gl::TEXTURE_2D,
            Some(&self.scene_tex),
            0,
        );
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        Ok(())
    }

    pub fn set_pointer(&self, x: f32, y: f32) {
        let c = |v: f32| {
            if v.is_finite() {
                v.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        };
        self.gl.use_program(Some(&self.program));
        self.gl.uniform2f(self.u.ptr.as_ref(), c(x), c(y));
    }

    pub fn set_tint(&self, r: f32, g: f32, b: f32, amount: f32) {
        self.gl.use_program(Some(&self.program));
        self.gl
            .uniform3f(self.u.tint.as_ref(), clamp01(r), clamp01(g), clamp01(b));
        self.gl.uniform1f(self.u.tint_amt.as_ref(), clamp01(amount));
    }

    pub fn set_reeds(&self, amount: f32) {
        self.gl.use_program(Some(&self.program));
        self.gl.uniform1f(self.u.reeds.as_ref(), clamp01(amount));
    }

    pub fn set_glyphs(&mut self, atlas: &HtmlCanvasElement, count: u32) -> Result<(), JsValue> {
        let gl = &self.gl;
        let t = match self.glyphs.take() {
            Some(t) => t,
            None => texture(gl)?,
        };
        gl.active_texture(Gl::TEXTURE1);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&t));
        gl.tex_image_2d_with_u32_and_u32_and_html_canvas_element(
            Gl::TEXTURE_2D,
            0,
            Gl::RGBA as i32,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            atlas,
        )?;
        self.glyphs = Some(t);
        self.glyph_count = count.max(1) as f32;
        Ok(())
    }

    pub fn set_text(&mut self, layer: &HtmlCanvasElement) -> Result<(), JsValue> {
        let gl = &self.gl;
        let t = match self.text.take() {
            Some(t) => t,
            None => texture(gl)?,
        };
        gl.active_texture(Gl::TEXTURE2);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&t));
        gl.pixel_storei(Gl::UNPACK_FLIP_Y_WEBGL, 1);
        let r = gl.tex_image_2d_with_u32_and_u32_and_html_canvas_element(
            Gl::TEXTURE_2D,
            0,
            Gl::RGBA as i32,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            layer,
        );
        gl.pixel_storei(Gl::UNPACK_FLIP_Y_WEBGL, 0);
        r?;
        self.text = Some(t);
        Ok(())
    }

    pub fn intro(&mut self, v: &[f32]) {
        if v.len() < 11 || self.glyphs.is_none() {
            return;
        }
        let gl = &self.gl;
        gl.use_program(Some(&self.program));
        gl.uniform1f(self.u.zoom.as_ref(), v[0].clamp(0.2, 4.0));
        gl.uniform2f(self.u.origin.as_ref(), v[1], v[2]);
        gl.uniform1f(self.u.rise.as_ref(), clamp01(v[3]));
        gl.uniform1f(self.u.water.as_ref(), clamp01(v[4]));
        gl.uniform1f(self.u.text_rev.as_ref(), clamp01(v[5]));
        let text = if self.text.is_some() {
            clamp01(v[6])
        } else {
            0.0
        };
        gl.uniform1f(self.u.text_a.as_ref(), text);
        self.cell = v[7].clamp(2.0, 64.0);
        self.mix = clamp01(v[8]);
        self.rev = clamp01(v[9]);
        gl.uniform1f(self.u.cell_s.as_ref(), v[10].clamp(0.0, 64.0));
        self.intro = true;
    }

    pub fn end_intro(&mut self) {
        let gl = &self.gl;
        gl.use_program(Some(&self.program));
        gl.uniform1f(self.u.zoom.as_ref(), 1.0);
        gl.uniform1f(self.u.rise.as_ref(), 1.0);
        gl.uniform1f(self.u.water.as_ref(), 0.0);
        gl.uniform1f(self.u.text_a.as_ref(), 0.0);
        if let Some(t) = self.text.take() {
            gl.delete_texture(Some(&t));
        }
        self.intro = false;
    }

    pub fn draw(&self, time: f32, scroll: f32) {
        let gl = &self.gl;
        gl.use_program(Some(&self.program));
        gl.uniform1f(self.u.time.as_ref(), time);
        gl.uniform1f(self.u.scroll.as_ref(), clamp01(scroll));
        if !self.intro {
            gl.draw_arrays(Gl::TRIANGLES, 0, 3);
            return;
        }
        gl.active_texture(Gl::TEXTURE2);
        gl.bind_texture(Gl::TEXTURE_2D, self.text.as_ref());
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&self.fbo));
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        gl.use_program(Some(&self.ascii));
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&self.scene_tex));
        gl.active_texture(Gl::TEXTURE1);
        gl.bind_texture(Gl::TEXTURE_2D, self.glyphs.as_ref());
        gl.uniform1f(self.a.cell.as_ref(), self.cell);
        gl.uniform1f(self.a.mix.as_ref(), self.mix);
        gl.uniform1f(self.a.count.as_ref(), self.glyph_count);
        gl.uniform1f(self.a.rev.as_ref(), self.rev);
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);
    }

    pub fn release(&self) {
        self.gl.delete_program(Some(&self.program));
        self.gl.delete_program(Some(&self.ascii));
    }
}
