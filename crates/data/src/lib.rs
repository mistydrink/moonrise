use std::collections::VecDeque;

pub const MAX_LINE: usize = 256;
pub const MAX_QUOTES: usize = 64;
pub const MAX_CALLOUTS: usize = 50;
pub const HISTORY_CAP: usize = 600;
const MAX_CENTS: i64 = 100_000_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quote {
    pub sym: String,
    pub price: i64,
    pub open: i64,
    pub version: u32,
    history: VecDeque<i64>,
}

impl Quote {
    pub fn history(&self) -> &VecDeque<i64> {
        &self.history
    }

    fn push(&mut self, price: i64) {
        if self.history.len() == HISTORY_CAP {
            self.history.pop_front();
        }
        self.history.push_back(price);
    }

    pub fn seed_history(&mut self, seed: u64, n: usize) {
        let n = n.min(HISTORY_CAP);
        let mut walk = Vec::with_capacity(n);
        let mut p = self.price;
        let mut x = seed
            ^ (self
                .sym
                .bytes()
                .fold(0u64, |a, b| a.wrapping_mul(31).wrapping_add(b as u64)));
        for _ in 0..n {
            walk.push(p);
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let r = (x % 2001) as i64 - 1000;
            let step = p * r / 400_000;
            p = (p - step).max(1);
        }
        walk.reverse();
        let old = std::mem::take(&mut self.history);
        self.history = walk.into();
        self.history.extend(old);
        while self.history.len() > HISTORY_CAP {
            self.history.pop_front();
        }
    }

    pub fn high(&self) -> i64 {
        self.history.iter().copied().max().unwrap_or(self.price)
    }

    pub fn low(&self) -> i64 {
        self.history.iter().copied().min().unwrap_or(self.price)
    }

    pub fn change_bp(&self) -> i64 {
        if self.open <= 0 {
            return 0;
        }
        (self.price - self.open) * 10_000 / self.open
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Long,
    Short,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Callout {
    pub id: u64,
    pub ts: i64,
    pub author: String,
    pub side: Side,
    pub sym: String,
    pub entry: i64,
    pub target: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Msg {
    Hello(i64),
    Tick { sym: String, price: i64, open: i64 },
    Callout(Callout),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseError {
    TooLong,
    Empty,
    Kind,
    Field,
}

fn valid_sym(s: &str) -> bool {
    (1..=8).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
}

fn valid_author(s: &str) -> bool {
    (1..=24).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn cents(s: &str) -> Result<i64, ParseError> {
    let v: i64 = s.parse().map_err(|_| ParseError::Field)?;
    if (1..=MAX_CENTS).contains(&v) {
        Ok(v)
    } else {
        Err(ParseError::Field)
    }
}

pub fn parse_line(line: &str) -> Result<Msg, ParseError> {
    if line.len() > MAX_LINE {
        return Err(ParseError::TooLong);
    }
    let mut it = line.split_ascii_whitespace();
    let kind = it.next().ok_or(ParseError::Empty)?;
    let f: Vec<&str> = it.collect();
    let msg = match (kind, f.as_slice()) {
        ("h", [ts]) => Msg::Hello(ts.parse().map_err(|_| ParseError::Field)?),
        ("t", [sym, price, open]) if valid_sym(sym) => Msg::Tick {
            sym: (*sym).to_string(),
            price: cents(price)?,
            open: cents(open)?,
        },
        ("c", [id, ts, author, side, sym, entry, target])
            if valid_sym(sym) && valid_author(author) =>
        {
            Msg::Callout(Callout {
                id: id.parse().map_err(|_| ParseError::Field)?,
                ts: ts.parse().map_err(|_| ParseError::Field)?,
                author: (*author).to_string(),
                side: match *side {
                    "L" => Side::Long,
                    "S" => Side::Short,
                    _ => return Err(ParseError::Field),
                },
                sym: (*sym).to_string(),
                entry: cents(entry)?,
                target: cents(target)?,
            })
        }
        ("h" | "t" | "c", _) => return Err(ParseError::Field),
        _ => return Err(ParseError::Kind),
    };
    Ok(msg)
}

pub fn format_cents(v: i64) -> String {
    let sign = if v < 0 { "-" } else { "" };
    let a = v.unsigned_abs();
    format!("{sign}{}.{:02}", a / 100, a % 100)
}

pub fn format_bp(bp: i64) -> String {
    let sign = if bp > 0 {
        "+"
    } else if bp < 0 {
        "-"
    } else {
        ""
    };
    let a = bp.unsigned_abs();
    format!("{sign}{}.{:02}%", a / 100, a % 100)
}

pub const BAD_SYM: u32 = 1;
pub const BAD_ENTRY: u32 = 2;
pub const BAD_TARGET: u32 = 4;
pub const BAD_SIDE: u32 = 8;

pub fn parse_price(s: &str) -> Option<i64> {
    let s = s.trim();
    let (whole, frac) = match s.split_once('.') {
        Some((w, f)) => (w, f),
        None => (s, ""),
    };
    if whole.is_empty() && frac.is_empty()
        || whole.len() > 9
        || frac.len() > 2
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || !frac.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let w: i64 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let f: i64 = match frac.len() {
        0 => 0,
        1 => frac.parse::<i64>().ok()? * 10,
        _ => frac.parse().ok()?,
    };
    let v = w * 100 + f;
    (1..=MAX_CENTS).contains(&v).then_some(v)
}

pub fn validate_callout(sym: &str, side: &str, entry: &str, target: &str) -> u32 {
    let mut bad = 0;
    if !valid_sym(sym.trim()) {
        bad |= BAD_SYM;
    }
    if !matches!(side, "L" | "S") {
        bad |= BAD_SIDE;
    }
    let e = parse_price(entry);
    let t = parse_price(target);
    if e.is_none() {
        bad |= BAD_ENTRY;
    }
    if t.is_none() {
        bad |= BAD_TARGET;
    }
    if let (Some(e), Some(t)) = (e, t) {
        let ok = match side {
            "L" => t > e,
            "S" => t < e,
            _ => true,
        };
        if !ok {
            bad |= BAD_TARGET;
        }
    }
    bad
}

pub fn momentum(history: &VecDeque<i64>) -> (i32, u32) {
    let n = history.len();
    if n < 8 {
        return (0, 0);
    }
    let last = history[n - 1] as f64;
    let mean = |a: usize, b: usize| -> f64 {
        history.range(a..b).map(|&v| v as f64).sum::<f64>() / (b - a) as f64
    };
    let fast = mean(n - n.min(20).max(4) / 2, n);
    let slow = mean(n.saturating_sub(60), n);
    let diff = (fast - slow) / last.max(1.0);
    let mut vol = 0.0;
    for i in n.saturating_sub(60) + 1..n {
        vol += ((history[i] - history[i - 1]) as f64 / last.max(1.0)).abs();
    }
    vol /= (n.min(60) - 1) as f64;
    let strength = if vol > 0.0 {
        diff.abs() / (vol * 6.0)
    } else {
        0.0
    };
    let conf = (strength.min(1.0) * 100.0).round() as u32;
    let dir = if conf < 8 {
        0
    } else if diff > 0.0 {
        1
    } else {
        -1
    };
    (dir, conf)
}

pub const CHANGED_QUOTES: u32 = 1;
pub const CHANGED_CALLOUTS: u32 = 2;
pub const CHANGED_HELLO: u32 = 4;

#[derive(Default, Debug)]
pub struct Book {
    quotes: Vec<Quote>,
    callouts: VecDeque<Callout>,
    rejected: u32,
}

impl Book {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn quotes(&self) -> &[Quote] {
        &self.quotes
    }

    pub fn callouts(&self) -> &VecDeque<Callout> {
        &self.callouts
    }

    pub fn rejected(&self) -> u32 {
        self.rejected
    }

    pub fn apply_msg(&mut self, m: Msg) -> u32 {
        match m {
            Msg::Hello(_) => CHANGED_HELLO,
            Msg::Tick { sym, price, open } => {
                if let Some(q) = self.quotes.iter_mut().find(|q| q.sym == sym) {
                    if q.price == price && q.open == open {
                        return 0;
                    }
                    q.price = price;
                    q.open = open;
                    q.version = q.version.wrapping_add(1);
                    q.push(price);
                } else if self.quotes.len() < MAX_QUOTES {
                    let mut q = Quote {
                        sym,
                        price,
                        open,
                        version: 1,
                        history: VecDeque::new(),
                    };
                    q.push(price);
                    self.quotes.push(q);
                } else {
                    return 0;
                }
                CHANGED_QUOTES
            }
            Msg::Callout(c) => {
                if self.callouts.iter().any(|x| x.id == c.id) {
                    return 0;
                }
                let pos = self
                    .callouts
                    .iter()
                    .position(|x| (x.ts, x.id) < (c.ts, c.id))
                    .unwrap_or(self.callouts.len());
                self.callouts.insert(pos, c);
                self.callouts.truncate(MAX_CALLOUTS);
                CHANGED_CALLOUTS
            }
        }
    }

    pub fn seed_history(&mut self, seed: u64) {
        for q in &mut self.quotes {
            q.seed_history(seed, HISTORY_CAP);
        }
    }

    pub fn apply(&mut self, text: &str) -> u32 {
        let mut changed = 0;
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            match parse_line(line) {
                Ok(m) => changed |= self.apply_msg(m),
                Err(_) => self.rejected = self.rejected.saturating_add(1),
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ticks_and_callouts() {
        assert_eq!(
            parse_line("t NVDA 124012 120000"),
            Ok(Msg::Tick {
                sym: "NVDA".into(),
                price: 124012,
                open: 120000
            })
        );
        let c = parse_line("c 7 1700000000 juno L BRK.B 41000 44000").unwrap();
        assert!(matches!(
            c,
            Msg::Callout(Callout {
                side: Side::Long,
                ..
            })
        ));
        assert_eq!(parse_line("h 5"), Ok(Msg::Hello(5)));
    }

    #[test]
    fn rejects_bad_input() {
        for bad in [
            "",
            "z 1",
            "t nvda 1 1",
            "t NVDA -5 1",
            "t NVDA 0 1",
            "t NVDA 1",
            "t NVDA 1 1 1",
            "t TOOLONGSYM 1 1",
            "t NVDA 99999999999999999999 1",
            "c x 1 juno L NVDA 1 2",
            "c 1 1 Juno L NVDA 1 2",
            "c 1 1 juno X NVDA 1 2",
            "c 1 1 <script> L NVDA 1 2",
        ] {
            assert!(parse_line(bad).is_err(), "{bad}");
        }
        assert_eq!(parse_line(&"t ".repeat(200)), Err(ParseError::TooLong));
    }

    #[test]
    fn book_updates_versions_and_dedupes() {
        let mut b = Book::new();
        let ch = b.apply("t AAPL 20000 19000\nt NVDA 12000 12500\nbad line\n");
        assert_eq!(ch, CHANGED_QUOTES);
        assert_eq!(b.rejected(), 1);
        assert_eq!(b.quotes()[0].change_bp(), 526);
        assert_eq!(b.quotes()[1].change_bp(), -400);
        assert_eq!(b.apply("t AAPL 20000 19000"), 0);
        b.apply("t AAPL 20100 19000");
        assert_eq!(b.quotes()[0].version, 2);
        b.apply("c 1 10 ren L AAPL 100 200\nc 2 20 kai S NVDA 300 250\nc 1 10 ren L AAPL 100 200");
        assert_eq!(b.callouts().len(), 2);
        assert_eq!(b.callouts()[0].id, 2);
    }

    #[test]
    fn book_is_bounded() {
        let mut b = Book::new();
        for i in 0..500 {
            b.apply(&format!("t S{i} 100 100\nc {i} {i} ren L AAPL 1 2"));
        }
        assert_eq!(b.quotes().len(), MAX_QUOTES);
        assert_eq!(b.callouts().len(), MAX_CALLOUTS);
        assert_eq!(b.callouts()[0].id, 499);
    }

    #[test]
    fn formats_money_and_change() {
        assert_eq!(format_cents(124012), "1240.12");
        assert_eq!(format_cents(5), "0.05");
        assert_eq!(format_bp(526), "+5.26%");
        assert_eq!(format_bp(-4), "-0.04%");
        assert_eq!(format_bp(0), "0.00%");
    }

    #[test]
    fn history_pushes_on_change_and_is_capped() {
        let mut b = Book::new();
        b.apply("t AAPL 1000 1000");
        b.apply("t AAPL 1000 1000");
        b.apply("t AAPL 1010 1000");
        assert_eq!(b.quotes()[0].history().len(), 2);
        for i in 0..1000 {
            b.apply(&format!("t AAPL {} 1000", 2000 + i));
        }
        let h = b.quotes()[0].history();
        assert_eq!(h.len(), HISTORY_CAP);
        assert_eq!(*h.back().unwrap(), 2999);
    }

    #[test]
    fn seed_history_ends_at_price_and_is_deterministic() {
        let mut a = Book::new();
        a.apply("t NVDA 12000 11900");
        let mut b = Book::new();
        b.apply("t NVDA 12000 11900");
        a.seed_history(9);
        b.seed_history(9);
        let h = a.quotes()[0].history();
        assert_eq!(h.len(), HISTORY_CAP);
        assert_eq!(*h.back().unwrap(), 12000);
        assert_eq!(h, b.quotes()[0].history());
        assert!(h.iter().all(|&v| v > 0));
        assert!(h.iter().any(|&v| v != 12000));
    }

    #[test]
    fn parses_prices() {
        assert_eq!(parse_price("124.5"), Some(12450));
        assert_eq!(parse_price("0.07"), Some(7));
        assert_eq!(parse_price("10"), Some(1000));
        for bad in ["", ".", "1.234", "-1", "abc", "0", "1e3", "1,5"] {
            assert_eq!(parse_price(bad), None, "{bad}");
        }
    }

    #[test]
    fn validates_callouts() {
        assert_eq!(validate_callout("NVDA", "L", "100", "110"), 0);
        assert_eq!(validate_callout("NVDA", "S", "100", "90.5"), 0);
        assert_eq!(validate_callout("nvda", "L", "100", "110"), BAD_SYM);
        assert_eq!(validate_callout("NVDA", "L", "100", "90"), BAD_TARGET);
        assert_eq!(validate_callout("NVDA", "S", "100", "110"), BAD_TARGET);
        assert_eq!(
            validate_callout("NVDA", "", "x", "y"),
            BAD_SIDE | BAD_ENTRY | BAD_TARGET
        );
    }

    #[test]
    fn momentum_follows_trend() {
        let up: VecDeque<i64> = (0..100).map(|i| 10_000 + i * 20).collect();
        let down: VecDeque<i64> = (0..100).map(|i| 10_000 - i * 20).collect();
        let flat: VecDeque<i64> = (0..100).map(|_| 10_000).collect();
        let (d, c) = momentum(&up);
        assert_eq!(d, 1);
        assert!(c > 50);
        assert_eq!(momentum(&down).0, -1);
        assert_eq!(momentum(&flat), (0, 0));
        assert_eq!(momentum(&VecDeque::new()), (0, 0));
    }

    #[test]
    fn high_low_track_history() {
        let mut b = Book::new();
        b.apply("t AAPL 1000 1000\nt AAPL 1200 1000\nt AAPL 900 1000");
        assert_eq!(b.quotes()[0].high(), 1200);
        assert_eq!(b.quotes()[0].low(), 900);
    }
}
