use crate::scene::Frame;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Phase {
    Playing = 0,
    Holding = 1,
    Ready = 2,
    Dissolving = 3,
    Done = 4,
}

#[derive(Clone, Copy, Debug)]
struct Beat {
    rise: f32,
    start: f32,
    title: f32,
    hold: f32,
    dissolve: f32,
}

const FIRST: Beat = Beat {
    rise: 2.3,
    start: 0.0,
    title: 0.8,
    hold: 0.45,
    dissolve: 0.6,
};

const RETURNING: Beat = Beat {
    rise: 1.1,
    start: 0.25,
    title: 0.45,
    hold: 0.2,
    dissolve: 0.45,
};

pub const MAX_STEP: f32 = 0.05;

#[derive(Clone, Debug)]
pub struct Timeline {
    beat: Beat,
    reduced: bool,
    t: f32,
    rise: f32,
    shown: f32,
    title: f32,
    title_done_at: Option<f32>,
    dissolve: f32,
    phase: Phase,
}

impl Timeline {
    pub fn new(returning: bool, reduced: bool) -> Self {
        let beat = if returning { RETURNING } else { FIRST };
        Timeline {
            beat,
            reduced,
            t: 0.0,
            rise: beat.start,
            shown: 0.0,
            title: 0.0,
            title_done_at: None,
            dissolve: 0.0,
            phase: Phase::Playing,
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn elapsed(&self) -> f32 {
        self.t
    }

    pub fn begin_dissolve(&mut self) {
        if self.phase == Phase::Ready {
            self.phase = Phase::Dissolving;
        }
    }

    pub fn step(&mut self, dt: f32, progress: f32, loaded: bool, clear_rise: f32) -> Frame {
        let dt = if dt.is_finite() {
            dt.clamp(0.0, MAX_STEP)
        } else {
            0.0
        };
        let progress = if loaded {
            1.0
        } else {
            progress.clamp(0.0, 0.98)
        };
        self.t += dt;

        if self.reduced {
            self.rise = 1.0;
            self.title = 1.0;
            if loaded && self.phase == Phase::Playing {
                self.phase = Phase::Ready;
            }
            if self.phase == Phase::Dissolving {
                self.dissolve = (self.dissolve + dt / 0.3).min(1.0);
                if self.dissolve >= 1.0 {
                    self.phase = Phase::Done;
                }
            }
            return Frame {
                time: 0.0,
                rise: 1.0,
                title: 1.0,
                stars: 1.0,
                dissolve: 0.0,
            };
        }

        self.shown += (progress - self.shown) * (1.0 - (-dt * 6.0).exp());
        if loaded && 1.0 - self.shown < 0.01 {
            self.shown = 1.0;
        }
        let clear = clear_rise.clamp(0.0, 0.9);
        let cap = (clear + 0.08) + (1.0 - clear - 0.08) * self.shown;
        let by_time = self.beat.start + (1.0 - self.beat.start) * (self.t / self.beat.rise);
        let target = by_time.min(cap).min(1.0);
        if target > self.rise {
            let gated = by_time > cap;
            self.rise += (target - self.rise) * if gated { 1.0 - (-dt * 8.0).exp() } else { 1.0 };
            if target >= 1.0 && 1.0 - self.rise < 0.002 {
                self.rise = 1.0;
            }
        }

        if self.rise >= clear {
            self.title = (self.title + dt / self.beat.title).min(1.0);
            if self.title >= 1.0 && self.title_done_at.is_none() {
                self.title_done_at = Some(self.t);
            }
        }

        match self.phase {
            Phase::Playing | Phase::Holding => {
                let held = self
                    .title_done_at
                    .is_some_and(|at| self.t - at >= self.beat.hold);
                if loaded && self.rise >= 1.0 && held {
                    self.phase = Phase::Ready;
                } else if by_time > cap || (self.rise >= 1.0 && held) {
                    self.phase = Phase::Holding;
                } else {
                    self.phase = Phase::Playing;
                }
            }
            Phase::Dissolving => {
                self.dissolve = (self.dissolve + dt / self.beat.dissolve).min(1.0);
                if self.dissolve >= 1.0 {
                    self.phase = Phase::Done;
                }
            }
            Phase::Ready | Phase::Done => {}
        }

        Frame {
            time: self.t,
            rise: self.rise,
            title: self.title,
            stars: (self.t / 0.8).min(1.0),
            dissolve: self.dissolve,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLEAR: f32 = 0.4;
    const DT: f32 = 1.0 / 60.0;

    fn run_until_ready(tl: &mut Timeline, progress: impl Fn(f32) -> (f32, bool)) -> f32 {
        for _ in 0..60 * 30 {
            let (p, l) = progress(tl.elapsed());
            tl.step(DT, p, l, CLEAR);
            if tl.phase() == Phase::Ready {
                return tl.elapsed();
            }
        }
        panic!("never ready");
    }

    #[test]
    fn early_load_does_not_cut_the_beat() {
        let mut tl = Timeline::new(false, false);
        let at = run_until_ready(&mut tl, |_| (1.0, true));
        assert!(at >= FIRST.rise - DT, "{at}");
        let total = at + FIRST.dissolve;
        assert!((2.5..=4.0).contains(&total), "{total}");
    }

    #[test]
    fn returning_visit_is_shorter() {
        let mut first = Timeline::new(false, false);
        let mut back = Timeline::new(true, false);
        let a = run_until_ready(&mut first, |_| (1.0, true)) + FIRST.dissolve;
        let b = run_until_ready(&mut back, |_| (1.0, true)) + RETURNING.dissolve;
        assert!(b < a * 0.6, "{a} {b}");
        assert!(b <= 2.0, "{b}");
    }

    #[test]
    fn slow_load_holds_with_title_resolved() {
        let mut tl = Timeline::new(false, false);
        let mut f = Frame::default();
        for _ in 0..60 * 12 {
            f = tl.step(DT, 0.2, false, CLEAR);
        }
        assert_eq!(tl.phase(), Phase::Holding);
        assert!(f.title >= 1.0);
        assert!(f.rise < 1.0 && f.rise >= CLEAR);
        let t0 = f.time;
        f = tl.step(DT, 0.2, false, CLEAR);
        assert!(f.time > t0);
        let at = run_until_ready(&mut tl, |_| (1.0, true));
        assert!(at > 12.0);
    }

    #[test]
    fn rise_never_goes_backwards() {
        let mut tl = Timeline::new(false, false);
        let mut last = 0.0;
        for i in 0..400 {
            let p = if i % 50 < 25 { 0.8 } else { 0.1 };
            let f = tl.step(DT, p, false, CLEAR);
            assert!(f.rise >= last);
            last = f.rise;
        }
    }

    #[test]
    fn big_gaps_are_clamped() {
        let mut tl = Timeline::new(false, false);
        tl.step(30.0, 1.0, true, CLEAR);
        assert!(tl.elapsed() <= MAX_STEP + 1e-6);
        tl.step(f32::NAN, 1.0, true, CLEAR);
        assert!(tl.elapsed().is_finite());
    }

    #[test]
    fn reduced_motion_is_static_and_waits() {
        let mut tl = Timeline::new(false, true);
        let f = tl.step(DT, 0.0, false, CLEAR);
        assert_eq!(f.rise, 1.0);
        assert_eq!(f.title, 1.0);
        assert_eq!(f.time, 0.0);
        assert_eq!(tl.phase(), Phase::Playing);
        tl.step(DT, 1.0, true, CLEAR);
        assert_eq!(tl.phase(), Phase::Ready);
    }

    #[test]
    fn dissolve_completes() {
        let mut tl = Timeline::new(true, false);
        run_until_ready(&mut tl, |_| (1.0, true));
        tl.begin_dissolve();
        assert_eq!(tl.phase(), Phase::Dissolving);
        let mut n = 0;
        while tl.phase() != Phase::Done {
            tl.step(DT, 1.0, true, CLEAR);
            n += 1;
            assert!(n < 200);
        }
    }
}
