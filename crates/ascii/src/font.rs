pub const W: usize = 5;
pub const H: usize = 7;
pub const ADVANCE: usize = 6;
pub const WORD: &[u8] = b"MOONRISE";

pub fn word_width() -> usize {
    WORD.len() * ADVANCE - 1
}

fn rows(c: u8) -> [u8; H] {
    match c {
        b'M' => [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
        b'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        b'N' => [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
        b'R' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
        b'I' => [
            0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        b'S' => [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        b'E' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        _ => [0; H],
    }
}

pub fn word_pixel(px: usize, py: usize) -> bool {
    if py >= H {
        return false;
    }
    let letter = px / ADVANCE;
    let x = px % ADVANCE;
    if letter >= WORD.len() || x >= W {
        return false;
    }
    rows(WORD[letter])[py] & (1 << (W - 1 - x)) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_has_pixels() {
        for (i, _) in WORD.iter().enumerate() {
            let lit = (0..W)
                .flat_map(|x| (0..H).map(move |y| (x, y)))
                .filter(|&(x, y)| word_pixel(i * ADVANCE + x, y))
                .count();
            assert!(lit >= 10, "letter {i} has {lit}");
        }
        assert!(!word_pixel(W, 0));
        assert!(!word_pixel(word_width() + 1, 0));
    }
}
