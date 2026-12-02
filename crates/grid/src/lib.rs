#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub w: u8,
    pub h: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub x: u8,
    pub y: u16,
    pub w: u8,
    pub h: u8,
}

pub const MAX_ITEMS: usize = 64;

pub fn pack(spans: &[Span], cols: u8) -> (Vec<Cell>, u16) {
    let cols = cols.clamp(1, 12) as usize;
    let mut used: Vec<Vec<bool>> = Vec::new();
    let mut out = Vec::with_capacity(spans.len().min(MAX_ITEMS));
    for s in spans.iter().take(MAX_ITEMS) {
        let w = (s.w.max(1) as usize).min(cols);
        let h = (s.h.clamp(1, 4)) as usize;
        let mut y = 0;
        let placed = loop {
            while used.len() < y + h {
                used.push(vec![false; cols]);
            }
            let fit = (0..=cols - w).find(|&x| (y..y + h).all(|r| (x..x + w).all(|c| !used[r][c])));
            if let Some(x) = fit {
                break (x, y);
            }
            y += 1;
        };
        let (x, y) = placed;
        for row in used.iter_mut().skip(y).take(h) {
            for c in row.iter_mut().skip(x).take(w) {
                *c = true;
            }
        }
        out.push(Cell {
            x: x as u8,
            y: y as u16,
            w: w as u8,
            h: h as u8,
        });
    }
    let rows = out.iter().map(|c| c.y + c.h as u16).max().unwrap_or(0);
    (out, rows)
}

pub fn hit(cells: &[Cell], col: f32, row: f32) -> Option<usize> {
    cells.iter().position(|c| {
        col >= c.x as f32
            && col < (c.x + c.w) as f32
            && row >= c.y as f32
            && row < (c.y + c.h as u16) as f32
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(w: u8, h: u8) -> Span {
        Span { w, h }
    }

    fn overlaps(a: &Cell, b: &Cell) -> bool {
        a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h as u16 && b.y < a.y + a.h as u16
    }

    #[test]
    fn packs_without_overlap() {
        let spans = [
            s(2, 2),
            s(1, 1),
            s(1, 1),
            s(4, 1),
            s(1, 2),
            s(2, 1),
            s(1, 1),
            s(2, 2),
        ];
        for cols in [1, 2, 3, 4, 6] {
            let (cells, rows) = pack(&spans, cols);
            assert_eq!(cells.len(), spans.len());
            for (i, a) in cells.iter().enumerate() {
                assert!(a.x + a.w <= cols, "{cols} {a:?}");
                assert!(a.y + a.h as u16 <= rows);
                for b in &cells[i + 1..] {
                    assert!(!overlaps(a, b), "{cols} {a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn fills_holes_densely() {
        let (cells, rows) = pack(&[s(2, 2), s(1, 1), s(1, 1), s(1, 1), s(1, 1)], 4);
        assert_eq!(rows, 2);
        assert_eq!(
            cells[1],
            Cell {
                x: 2,
                y: 0,
                w: 1,
                h: 1
            }
        );
        assert_eq!(
            cells[4],
            Cell {
                x: 3,
                y: 1,
                w: 1,
                h: 1
            }
        );
    }

    #[test]
    fn clamps_wide_spans_and_bad_input() {
        let (cells, _) = pack(&[s(4, 1), s(0, 0), s(9, 9)], 2);
        assert_eq!(cells[0].w, 2);
        assert_eq!(
            cells[1],
            Cell {
                x: 0,
                y: 1,
                w: 1,
                h: 1
            }
        );
        assert_eq!(cells[2].h, 4);
        let (none, rows) = pack(&[], 4);
        assert!(none.is_empty() && rows == 0);
        let many = vec![s(1, 1); 500];
        assert_eq!(pack(&many, 4).0.len(), MAX_ITEMS);
    }

    #[test]
    fn hit_finds_cells() {
        let (cells, _) = pack(&[s(2, 1), s(1, 2)], 4);
        assert_eq!(hit(&cells, 1.5, 0.5), Some(0));
        assert_eq!(hit(&cells, 2.2, 1.4), Some(1));
        assert_eq!(hit(&cells, 3.5, 0.5), None);
    }
}
