#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub lo: f64,
    pub hi: f64,
}

pub fn bounds(v: &[f64]) -> Option<Range> {
    let mut it = v.iter().copied().filter(|x| x.is_finite());
    let first = it.next()?;
    let (lo, hi) = it.fold((first, first), |(l, h), x| (l.min(x), h.max(x)));
    Some(Range { lo, hi })
}

pub fn pad(r: Range, frac: f64) -> Range {
    let span = r.hi - r.lo;
    if span <= f64::EPSILON {
        let d = (r.lo.abs() * 0.005).max(0.01);
        return Range {
            lo: r.lo - d,
            hi: r.hi + d,
        };
    }
    Range {
        lo: r.lo - span * frac,
        hi: r.hi + span * frac,
    }
}

pub fn nice_step(span: f64, count: usize) -> f64 {
    if !(span.is_finite() && span > 0.0) || count == 0 {
        return 1.0;
    }
    let raw = span / count as f64;
    let mag = 10f64.powf(raw.log10().floor());
    let f = raw / mag;
    let m = if f <= 1.0 {
        1.0
    } else if f <= 2.0 {
        2.0
    } else if f <= 5.0 {
        5.0
    } else {
        10.0
    };
    m * mag
}

pub fn ticks(r: Range, count: usize) -> Vec<f64> {
    let step = nice_step(r.hi - r.lo, count);
    let mut t = (r.lo / step).ceil() * step;
    let mut out = Vec::new();
    while t <= r.hi + step * 1e-9 && out.len() < 64 {
        out.push((t / step).round() * step);
        t += step;
    }
    out
}

pub fn scale(v: f64, r: Range, top: f64, bottom: f64) -> f64 {
    let span = r.hi - r.lo;
    if span <= 0.0 {
        return (top + bottom) / 2.0;
    }
    bottom - (v - r.lo) / span * (bottom - top)
}

pub fn x_at(i: usize, n: usize, left: f64, right: f64) -> f64 {
    if n < 2 {
        return right;
    }
    left + (right - left) * i as f64 / (n - 1) as f64
}

pub fn index_at(x: f64, n: usize, left: f64, right: f64) -> usize {
    if n < 2 || right <= left {
        return n.saturating_sub(1);
    }
    let t = ((x - left) / (right - left)).clamp(0.0, 1.0);
    (t * (n - 1) as f64).round() as usize
}

pub fn decimals(step: f64) -> usize {
    if step >= 1.0 {
        0
    } else {
        ((-step.log10().floor()) as usize).min(6)
    }
}

pub fn label(v: f64, dec: usize) -> String {
    format!("{v:.dec$}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_ignore_nan() {
        assert_eq!(bounds(&[]), None);
        assert_eq!(
            bounds(&[3.0, f64::NAN, 1.0, 2.0]),
            Some(Range { lo: 1.0, hi: 3.0 })
        );
    }

    #[test]
    fn pad_handles_flat_series() {
        let r = pad(
            Range {
                lo: 100.0,
                hi: 100.0,
            },
            0.1,
        );
        assert!(r.lo < 100.0 && r.hi > 100.0);
        let r = pad(Range { lo: 10.0, hi: 20.0 }, 0.1);
        assert_eq!((r.lo, r.hi), (9.0, 21.0));
    }

    #[test]
    fn nice_steps() {
        assert_eq!(nice_step(10.0, 5), 2.0);
        assert_eq!(nice_step(7.0, 3), 5.0);
        assert_eq!(nice_step(0.3, 3), 0.1);
        assert_eq!(nice_step(480.0, 4), 200.0);
        assert_eq!(nice_step(0.0, 3), 1.0);
    }

    #[test]
    fn ticks_are_nice_and_inside() {
        let t = ticks(Range { lo: 1.3, hi: 9.2 }, 4);
        assert_eq!(t, vec![2.0, 4.0, 6.0, 8.0]);
        let t = ticks(Range { lo: 0.0, hi: 1.0 }, 5);
        assert_eq!(t.len(), 6);
        assert!(t.iter().all(|&v| (0.0..=1.0).contains(&v)));
    }

    #[test]
    fn scale_maps_ends() {
        let r = Range { lo: 0.0, hi: 10.0 };
        assert_eq!(scale(0.0, r, 10.0, 110.0), 110.0);
        assert_eq!(scale(10.0, r, 10.0, 110.0), 10.0);
        assert_eq!(scale(5.0, r, 10.0, 110.0), 60.0);
        assert_eq!(scale(1.0, Range { lo: 1.0, hi: 1.0 }, 0.0, 10.0), 5.0);
    }

    #[test]
    fn x_and_index_round_trip() {
        for i in 0..10 {
            let x = x_at(i, 10, 0.0, 90.0);
            assert_eq!(index_at(x, 10, 0.0, 90.0), i);
        }
        assert_eq!(index_at(-50.0, 10, 0.0, 90.0), 0);
        assert_eq!(index_at(500.0, 10, 0.0, 90.0), 9);
        assert_eq!(index_at(5.0, 0, 0.0, 1.0), 0);
    }

    #[test]
    fn label_decimals() {
        assert_eq!(decimals(0.01), 2);
        assert_eq!(decimals(5.0), 0);
        assert_eq!(label(12.5, 2), "12.50");
    }
}
