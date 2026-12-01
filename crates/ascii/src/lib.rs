mod font;
mod grid;
mod noise;
mod scene;
mod timeline;

pub use grid::{fit_grid, GridSpec, MAX_COLS, MAX_DPR, MIN_COLS};
pub use scene::{Frame, Scene, CELL_BYTES, FLAG_MOON, FLAG_TITLE};
pub use timeline::{Phase, Timeline};

pub const GLYPHS: &str = " .:-=+*#%@~^/\\|<>01x";
pub const RAMP_LEN: u8 = 10;
pub const GLYPH_WAVE: u8 = 10;
pub const NOISE_START: u8 = 11;
pub const NOISE_LEN: u8 = 9;

pub fn glyph_count() -> usize {
    GLYPHS.chars().count()
}
