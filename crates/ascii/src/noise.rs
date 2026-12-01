#[inline]
pub fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

#[inline]
pub fn hash2(x: u32, y: u32) -> f32 {
    let h = hash_u32(x.wrapping_mul(0x9e37_79b9) ^ hash_u32(y.wrapping_add(0x632b_e5ab)));
    (h >> 8) as f32 / (1u32 << 24) as f32
}

#[inline]
pub fn hash3(x: u32, y: u32, z: u32) -> u32 {
    hash_u32(x.wrapping_mul(0x9e37_79b9) ^ hash_u32(y ^ hash_u32(z.wrapping_add(0x27d4_eb2d))))
}

#[inline]
fn hash1f(i: i32) -> f32 {
    (hash_u32(i as u32 ^ 0x5bd1_e995) >> 8) as f32 / (1u32 << 24) as f32
}

#[inline]
pub fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

#[inline]
pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    smooth(((x - e0) / (e1 - e0)).clamp(0.0, 1.0))
}

pub fn noise1(x: f32) -> f32 {
    let i = x.floor();
    let f = x - i;
    let a = hash1f(i as i32);
    let b = hash1f(i as i32 + 1);
    a + (b - a) * smooth(f)
}

pub fn noise2(x: f32, y: f32) -> f32 {
    let ix = x.floor();
    let iy = y.floor();
    let fx = smooth(x - ix);
    let fy = smooth(y - iy);
    let (xi, yi) = (ix as i32 as u32, iy as i32 as u32);
    let a = hash2(xi, yi);
    let b = hash2(xi.wrapping_add(1), yi);
    let c = hash2(xi, yi.wrapping_add(1));
    let d = hash2(xi.wrapping_add(1), yi.wrapping_add(1));
    let top = a + (b - a) * fx;
    let bot = c + (d - c) * fx;
    top + (bot - top) * fy
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_in_unit_range() {
        for i in 0..2000 {
            let x = i as f32 * 0.173 - 50.0;
            let n = noise1(x);
            let m = noise2(x, x * 0.7);
            assert!((0.0..=1.0).contains(&n));
            assert!((0.0..=1.0).contains(&m));
            assert!((0.0..1.0).contains(&hash2(i, i * 3)));
        }
    }
}
