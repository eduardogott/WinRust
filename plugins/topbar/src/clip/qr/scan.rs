//! Finding and reading the codes of a grey picture with `rqrr`. Runs in the decoder process only: see `child`.
use super::wire::{Found, MAX_CODES};

fn pass(w: usize, h: usize, gray: &[u8], invert: bool, out: &mut Vec<Found>) {
    let mask = if invert { 255 } else { 0 };
    let mut picture = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| gray[y * w + x] ^ mask);
    for grid in picture.detect_grids() {
        if out.len() >= MAX_CODES { return; }
        let mut bytes = Vec::new();
        if grid.decode_to(&mut bytes).is_err() || bytes.is_empty() { continue; }
        let found = Found { corners: grid.bounds.map(|p| (p.x, p.y)), bytes };
        if !out.iter().any(|f| same(f, &found)) { out.push(found); }
    }
}

/// The same text at the same place.
pub(crate) fn same(a: &Found, b: &Found) -> bool {
    let centre = |f: &Found| f.corners.iter().fold((0i64, 0i64), |s, c| (s.0 + c.0 as i64 / 4, s.1 + c.1 as i64 / 4));
    let side = (a.corners[1].0 as i64 - a.corners[0].0 as i64).abs().max((a.corners[1].1 as i64 - a.corners[0].1 as i64).abs()).max(8);
    let (p, q) = (centre(a), centre(b));
    a.bytes == b.bytes && (p.0 - q.0).abs() <= side / 2 && (p.1 - q.1).abs() <= side / 2
}

/// Dark codes on light, then light on dark. `gray` holds `w` × `h` bytes.
pub(crate) fn scan(w: usize, h: usize, gray: &[u8]) -> Vec<Found> {
    let mut out = Vec::new();
    if w < 21 || h < 21 || gray.len() != w * h { return out; }
    pass(w, h, gray, false, &mut out);
    pass(w, h, gray, true, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "https://winrust.test/a"
    const CODE: [&str; 25] = [
        "#######..#..#.##..#######",
        "#.....#.###.####..#.....#",
        "#.###.#..#........#.###.#",
        "#.###.#..#....###.#.###.#",
        "#.###.#.#.##...#..#.###.#",
        "#.....#..####..#..#.....#",
        "#######.#.#.#.#.#.#######",
        ".........#.####.#........",
        "#.#.#.#..#..##.##...#..#.",
        "##.#.#....#..##..##.....#",
        ".##.#.##..###...#..#..###",
        "####.#.##.##.#.##......#.",
        "##.##.####.#.##..###.#.##",
        "..#.#...#.##....###..#..#",
        "#..#.##.#.#..#...#.#..###",
        ".#####.#...#.##..##.#..#.",
        "#...###..##.##..######...",
        "........#.####..#...##.##",
        "#######..#.##.###.#.##.##",
        "#.....#..#..###.#...##.##",
        "#.###.#.##.#..#.######.##",
        "#.###.#....#.......####..",
        "#.###.#.##...#.###..#...#",
        "#.....#...##....##..##.#.",
        "#######.##..#..##..#...##",
    ];

    fn draw(picture: &mut [u8], w: usize, at: (usize, usize), module: usize, dark: u8, light: u8) {
        let side = (CODE.len() + 8) * module;
        for y in 0..side {
            for x in 0..side {
                let (mx, my) = ((x / module).wrapping_sub(4), (y / module).wrapping_sub(4));
                let black = CODE.get(my).is_some_and(|r| r.as_bytes().get(mx) == Some(&b'#'));
                picture[(at.1 + y) * w + at.0 + x] = if black { dark } else { light };
            }
        }
    }

    fn texts(found: &[Found]) -> Vec<&[u8]> {
        found.iter().map(|f| &f.bytes[..]).collect()
    }

    #[test]
    fn several_codes_light_and_inverted_at_different_scales() {
        let (w, h) = (900, 500);
        let mut picture = vec![90; w * h];
        assert!(scan(w, h, &picture).is_empty());
        draw(&mut picture, w, (10, 20), 3, 20, 235);
        draw(&mut picture, w, (300, 100), 9, 0, 255);
        draw(&mut picture, w, (130, 250), 4, 230, 25); // light on dark
        let found = scan(w, h, &picture);
        assert_eq!(texts(&found), vec![&b"https://winrust.test/a"[..]; 3]);
        assert!(found.iter().any(|f| (f.corners[0].0 - 336).abs() < 9 && (f.corners[0].1 - 136).abs() < 9), "{found:?}");
    }

    #[test]
    fn odd_sizes_find_nothing() {
        assert!(scan(0, 0, &[]).is_empty());
        assert!(scan(30, 30, &[0; 10]).is_empty());
        assert!(scan(5000, 1, &[0; 5000]).is_empty());
        assert!(scan(64, 64, &[0; 4096]).is_empty());
    }
}
