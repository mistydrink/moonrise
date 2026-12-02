use moonrise_ascii::{glyph_count, GridSpec, GLYPHS};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    CanvasRenderingContext2d, HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlProgram,
    WebGlShader, WebGlTexture, WebGlUniformLocation,
};

pub(crate) const VERT: &str = r#"#version 300 es
void main() {
  vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
"#;

const FRAG: &str = r#"#version 300 es
precision highp float;
uniform sampler2D u_cells;
uniform sampler2D u_atlas;
uniform vec2 u_grid;
uniform vec2 u_cell;
uniform float u_glyphs;
uniform float u_height;
uniform float u_dissolve;
uniform vec2 u_moon;
out vec4 o;

vec3 pal(float h) {
  vec3 p = vec3(0.04, 0.08, 0.24);
  vec3 m = vec3(0.18, 0.48, 1.00);
  vec3 c = vec3(0.95, 0.96, 1.00);
  return h < 0.5 ? mix(p, m, h * 2.0) : mix(m, c, (h - 0.5) * 2.0);
}

float hash(vec2 p) {
  return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}

void main() {
  vec2 px = vec2(gl_FragCoord.x, u_height - gl_FragCoord.y);
  vec2 cf = px / u_cell;
  ivec2 ci = clamp(ivec2(floor(cf)), ivec2(0), ivec2(u_grid) - 1);
  vec4 d = texelFetch(u_cells, ci, 0);
  vec2 local = fract(cf);
  float gi = floor(d.r * 255.0 + 0.5);
  float a = texture(u_atlas, vec2((gi + local.x) / u_glyphs, local.y)).a;
  float b = d.g;
  float flags = floor(d.a * 255.0 + 0.5);
  float moon = mod(flags, 2.0);
  float title = step(2.0, flags);
  vec3 col = pal(d.b);
  col = mix(col, vec3(0.93, 0.95, 1.0), moon * 0.6 + title * 0.12);
  vec3 rgb = col * a * (0.18 + 1.05 * b);

  vec2 uv = cf / u_grid;
  vec2 t = 1.0 / u_grid;
  vec4 s0 = texture(u_cells, uv);
  float g = s0.g * 0.34
    + texture(u_cells, uv + vec2(t.x * 1.6, 0.0)).g * 0.13
    + texture(u_cells, uv - vec2(t.x * 1.6, 0.0)).g * 0.13
    + texture(u_cells, uv + vec2(0.0, t.y * 1.2)).g * 0.13
    + texture(u_cells, uv - vec2(0.0, t.y * 1.2)).g * 0.13
    + texture(u_cells, uv + t * 2.5).g * 0.07
    + texture(u_cells, uv - t * 2.5).g * 0.07;
  rgb += pal(s0.b) * g * g * (0.5 + title * 0.5);

  float vis = 1.0;
  if (u_dissolve > 0.0) {
    float dist = length((vec2(ci) - u_moon) * vec2(1.0, u_cell.y / u_cell.x)) / length(u_grid * vec2(1.0, u_cell.y / u_cell.x));
    float th = 0.18 + 0.62 * dist + 0.2 * hash(vec2(ci));
    float e = u_dissolve * 1.25;
    vis = 1.0 - smoothstep(th - 0.06, th, e);
    float flash = smoothstep(th - 0.2, th - 0.06, e) * vis;
    rgb += vec3(0.40, 0.62, 1.0) * flash * a * 0.9;
  }
  o = vec4(rgb * vis, vis);
}
"#;

struct Uniforms {
    grid: Option<WebGlUniformLocation>,
    cell: Option<WebGlUniformLocation>,
    glyphs: Option<WebGlUniformLocation>,
    height: Option<WebGlUniformLocation>,
    dissolve: Option<WebGlUniformLocation>,
    moon: Option<WebGlUniformLocation>,
}

pub struct Gpu {
    gl: Gl,
    program: WebGlProgram,
    cells: WebGlTexture,
    atlas: WebGlTexture,
    u: Uniforms,
    atlas_ready: bool,
}

pub(crate) fn err(msg: &str) -> JsValue {
    JsValue::from_str(msg)
}

pub(crate) fn shader(gl: &Gl, kind: u32, src: &str) -> Result<WebGlShader, JsValue> {
    let s = gl.create_shader(kind).ok_or_else(|| err("shader"))?;
    gl.shader_source(&s, src);
    gl.compile_shader(&s);
    if gl
        .get_shader_parameter(&s, Gl::COMPILE_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        Ok(s)
    } else {
        Err(err(&gl.get_shader_info_log(&s).unwrap_or_default()))
    }
}

fn texture(gl: &Gl, filter: u32) -> Result<WebGlTexture, JsValue> {
    let t = gl.create_texture().ok_or_else(|| err("texture"))?;
    gl.bind_texture(Gl::TEXTURE_2D, Some(&t));
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, filter as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MAG_FILTER, filter as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE as i32);
    Ok(t)
}

impl Gpu {
    pub fn new(canvas: &HtmlCanvasElement) -> Result<Gpu, JsValue> {
        let opts = js_sys::Object::new();
        js_sys::Reflect::set(&opts, &"alpha".into(), &true.into())?;
        js_sys::Reflect::set(&opts, &"antialias".into(), &false.into())?;
        js_sys::Reflect::set(&opts, &"depth".into(), &false.into())?;
        js_sys::Reflect::set(&opts, &"premultipliedAlpha".into(), &true.into())?;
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
        let u = Uniforms {
            grid: loc("u_grid"),
            cell: loc("u_cell"),
            glyphs: loc("u_glyphs"),
            height: loc("u_height"),
            dissolve: loc("u_dissolve"),
            moon: loc("u_moon"),
        };
        gl.uniform1i(loc("u_cells").as_ref(), 0);
        gl.uniform1i(loc("u_atlas").as_ref(), 1);
        gl.uniform1f(u.glyphs.as_ref(), glyph_count() as f32);
        gl.pixel_storei(Gl::UNPACK_ALIGNMENT, 1);
        let cells = texture(&gl, Gl::LINEAR)?;
        let atlas = texture(&gl, Gl::NEAREST)?;
        gl.disable(Gl::BLEND);
        gl.clear_color(0.0, 0.0, 0.0, 1.0);
        Ok(Gpu {
            gl,
            program,
            cells,
            atlas,
            u,
            atlas_ready: false,
        })
    }

    pub fn has_atlas(&self) -> bool {
        self.atlas_ready
    }

    pub fn resize_cells(&mut self, cols: u32, rows: u32) -> Result<(), JsValue> {
        let gl = &self.gl;
        gl.active_texture(Gl::TEXTURE0);
        gl.delete_texture(Some(&self.cells));
        self.cells = texture(gl, Gl::LINEAR)?;
        gl.tex_storage_2d(Gl::TEXTURE_2D, 1, Gl::RGBA8, cols as i32, rows as i32);
        Ok(())
    }

    pub fn build_atlas(&mut self, cw: u32, ch: u32, font: &str) -> Result<(), JsValue> {
        let doc = web_sys::window()
            .and_then(|w| w.document())
            .ok_or_else(|| err("document"))?;
        let c: HtmlCanvasElement = doc.create_element("canvas")?.dyn_into()?;
        let n = glyph_count() as u32;
        c.set_width(cw * n);
        c.set_height(ch);
        let ctx: CanvasRenderingContext2d =
            c.get_context("2d")?.ok_or_else(|| err("2d"))?.dyn_into()?;
        let size = (ch as f32 * 0.8).min(cw as f32 / 0.6).floor().max(4.0);
        ctx.set_font(&format!("{size}px {font}"));
        ctx.set_text_align("center");
        ctx.set_text_baseline("middle");
        ctx.set_fill_style_str("#fff");
        for (i, g) in GLYPHS.chars().enumerate() {
            let x = i as f64 * cw as f64 + cw as f64 / 2.0;
            ctx.fill_text(&g.to_string(), x, ch as f64 * 0.54)?;
        }
        let gl = &self.gl;
        gl.active_texture(Gl::TEXTURE1);
        if self.atlas_ready {
            gl.delete_texture(Some(&self.atlas));
            self.atlas = texture(gl, Gl::NEAREST)?;
        }
        gl.bind_texture(Gl::TEXTURE_2D, Some(&self.atlas));
        gl.tex_image_2d_with_u32_and_u32_and_html_canvas_element(
            Gl::TEXTURE_2D,
            0,
            Gl::RGBA as i32,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            &c,
        )?;
        self.atlas_ready = true;
        Ok(())
    }

    pub fn draw(&self, g: &GridSpec, buf: &[u8], dissolve: f32, mx: f32, my: f32) {
        let gl = &self.gl;
        let (w, h) = (g.canvas_w() as i32, g.canvas_h() as i32);
        gl.viewport(0, 0, w, h);
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&self.cells));
        let _ = gl.tex_sub_image_2d_with_i32_and_i32_and_u32_and_type_and_opt_u8_array(
            Gl::TEXTURE_2D,
            0,
            0,
            0,
            g.cols as i32,
            g.rows as i32,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            Some(buf),
        );
        gl.active_texture(Gl::TEXTURE1);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&self.atlas));
        gl.uniform2f(self.u.grid.as_ref(), g.cols as f32, g.rows as f32);
        gl.uniform2f(self.u.cell.as_ref(), g.cell_w as f32, g.cell_h as f32);
        gl.uniform1f(self.u.height.as_ref(), h as f32);
        gl.uniform1f(self.u.dissolve.as_ref(), dissolve);
        gl.uniform2f(self.u.moon.as_ref(), mx, my);
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);
    }

    pub fn release(self) {
        let gl = &self.gl;
        gl.delete_texture(Some(&self.cells));
        gl.delete_texture(Some(&self.atlas));
        gl.delete_program(Some(&self.program));
        if let Ok(Some(ext)) = gl.get_extension("WEBGL_lose_context") {
            if let Ok(f) = js_sys::Reflect::get(&ext, &"loseContext".into()) {
                if let Some(f) = f.dyn_ref::<js_sys::Function>() {
                    let _ = f.call0(&ext);
                }
            }
        }
    }
}
