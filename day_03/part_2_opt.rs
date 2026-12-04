#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_03_part_2"
edition = "2024"
[package.metadata.wasm]
stack-size = 32768
[profile.release]
opt-level = "s"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

#[path = "../aoc.rs"]
mod aoc;

use core::mem::MaybeUninit;

// Every square (any orientation) is counted once, from its first corner A
// in reading order (top row, then leftmost). Its two sides from A both go
// to later corners, so one is v = (a, b) with a >= 1, b >= 0 and the other
// is v turned a quarter, (-b, a): the corners are
//   A, B = A + (a, b), D = A + (-b, a), C = A + (a - b, a + b).
// The other choice of v, (b, -a), goes up, so the pair (A, v) is unique.
// All four are in the grid exactly when b <= x, a <= w - 1 - x and
// a + b <= h - 1 - y (A = (x, y)). The reference finds the same squares
// from every pair of '#' and drops duplicates.
//
// For one A and one b, as a goes 1, 2, ..., B walks right along a row, D
// down a column and C down a diagonal; for one A and one a, as b goes 0,
// 1, ..., B walks down a column, D left along a row and C down an
// anti-diagonal. So the grid is kept as bits five times (by rows, by rows
// read right to left, by columns, by diagonals and by anti-diagonals),
// and the count for (A, b) or (A, a) is the popcount of the AND of three
// bit strings, up to 56 bits at a time. Each A walks whichever of a and b
// has fewer values: b for A in the left half, a in the right.

// Bit 0 of every byte. The input holds only '.', '#' and line endings,
// and of those only '#' (0x23) has both bit 0 and bit 5 set ('.' is 0x2e,
// '\n' 0x0a, '\r' 0x0d), so `w & w >> 5 & ONES` marks exactly the '#'.
const ONES: u64 = 0x0101_0101_0101_0101;

// Bytes for the five bit grids. The real 141x141 input needs 24 KiB; up to
// 152x152 fits. Bigger grids go to `big_squares`. The frontmatter's 32 KiB
// stack holds it (the default is 16 KiB) and still leaves the real input
// in the module's one 64 KiB page.
const CAP: usize = 28672;

// How many bits `bits` returns that mean anything: 64 less up to 7 shifted
// out, rounded down to whole bytes.
const CHUNK: usize = 56;

// Bits at..at + 56 of the bit string at p (bit i of byte j is bit 8j + i),
// as the low 56 bits; the bits above them are junk.
//
// SAFETY: p.add(at / 8)..p.add(at / 8 + 8) must be initialised bytes.
#[inline(always)]
unsafe fn bits(p: *const u8, at: usize) -> u64 {
    // SAFETY: the caller's promise.
    let w = unsafe { p.add(at >> 3).cast::<u64>().read_unaligned() };
    u64::from_le(w) >> (at & 7)
}

// How many t in 0..n (n >= 1) have bit t set in all three of the bit
// strings starting at bit i of p, bit j of q and bit k of r. It ANDs whole
// 56-bit chunks, unmasked: for t from n to the end of the last chunk, the
// caller must make sure one of the three is clear.
//
// SAFETY: for each string, the 8 bytes from the one holding any of its
// bits 0..n must be initialised.
#[inline(always)]
unsafe fn and3(p: *const u8, i: usize, q: *const u8, j: usize, r: *const u8, k: usize, n: usize) -> usize {
    let mut count = 0;
    let mut off = 0;
    loop {
        // SAFETY: off < n, so each read starts at a byte holding one of
        // bits 0..n: the caller's promise covers its 8 bytes.
        let all = unsafe { bits(p, i + off) & bits(q, j + off) & bits(r, k + off) };
        count += (all & (1 << CHUNK) - 1).count_ones() as usize;
        off += CHUNK;
        if off >= n {
            break;
        }
    }
    count
}

// The count for a grid too big for the bit grids, straight from the
// input, one candidate at a time. Same squares as `solve`; every lookup
// is checked, so no input reads out of bounds.
fn big_squares(g: &[u8], stride: usize, w: usize, h: usize) -> usize {
    let at = |x: usize, y: usize| g.get(y * stride + x) == Some(&b'#');
    let mut count = 0;
    for (i, &c) in g.iter().enumerate() {
        let (x, y) = (i % stride, i / stride);
        if c != b'#' || x + 1 >= w || y + 1 >= h {
            continue;
        }
        for b in 0..=x.min(h - 2 - y) {
            for a in 1..=(w - 1 - x).min(h - 1 - y - b) {
                count += (at(x + a, y + b) && at(x - b, y + a) && at(x + a - b, y + b + a)) as usize;
            }
        }
    }
    count
}

fn solve(g: &[u8]) -> usize {
    let len = g.len();
    // The grid is rectangular: every row is `stride` bytes apart (line plus
    // "\n" or "\r\n"). A '#' at offset i is at x = i % stride, y = i /
    // stride, so x <= w and y < h. A '\r' column counts in w but holds no
    // '#'. For ragged input the answer may be wrong, but every '#' still
    // lands inside the grids.
    let stride = g.iter().position(|&b| b == b'\n').map_or(len + 1, |i| i + 1);
    let w = stride - 1;
    let h = len.div_ceil(stride);
    if w < 2 || h < 2 {
        return 0;
    }
    // (x, y), x in 0..=w, is bit y * rb8 + x of rows, y * rb8 + w - x of
    // rrows, x * cb8 + y of cols, (x + h - 1 - y) * db8 + y of diags and
    // (x + y) * db8 + y of antis: each row, column or (anti-)diagonal is
    // its own run of rb, cb or db bytes, and the grids follow each other in
    // buf. Each run of rows, rrows, diags and antis ends in at least 64 zero
    // bits (rb8 >= w + 65, db8 >= h + 65). So a walk past the grid's right
    // or left edge (rows, rrows; column w is the line ending, never '#') or
    // its bottom (diags, antis) reads zeros there to the end of and3's
    // chunk, and an 8-byte read from any bit of a grid cell stays in buf.
    let (rb, cb, db) = (w / 8 + 9, h / 8 + 1, h / 8 + 9);
    let (rb8, cb8, db8) = (rb * 8, cb * 8, db * 8);
    let rrows_at = h * rb;
    let cols_at = 2 * h * rb;
    let diags_at = cols_at + (w + 1) * cb;
    let antis_at = diags_at + (w + h) * db;
    let size = antis_at + (w + h) * db;
    // The diagonal grids alone take 2 * (w + h) * db >= 18 * (w + h) bytes,
    // so no grid with w + h > CAP / 16 fits. That test comes first: on a
    // tall or wide input the products above can overflow a 32-bit usize
    // (wasm), and then size means nothing.
    if w + h > CAP / 16 || size > CAP {
        return big_squares(g, stride, w, h);
    }
    // Only buf[..size] is used, and it is zeroed first: the rest stays
    // untouched (no fresh stack pages).
    let mut buf = [const { MaybeUninit::<u8>::uninit() }; CAP];
    let rows = buf.as_mut_ptr().cast::<u8>();
    // SAFETY: size <= CAP, so all of it is inside buf, and every offset
    // here is below size.
    let (rrows, cols, diags, antis) = unsafe {
        rows.write_bytes(0, size);
        (rows.add(rrows_at), rows.add(cols_at), rows.add(diags_at), rows.add(antis_at))
    };

    // Set the '#' bits, 8 bytes of input at a time.
    let mut i = 0;
    while i < len {
        let v = match g.get(i..i + 8) {
            Some(c) => u64::from_le_bytes(c.try_into().unwrap()),
            // Past the end reads as zero bytes, which are not '#'.
            None => g[i..].iter().rev().fold(0, |v, &b| v << 8 | b as u64),
        };
        let mut found = v & v >> 5 & ONES;
        while found != 0 {
            let p = i + (found.trailing_zeros() >> 3) as usize;
            let (x, y) = (p % stride, p / stride);
            // SAFETY: p < len, so y < h and x <= w: each bit is in its
            // grid's run for that row, column or (anti-)diagonal (both
            // diagonal numbers are at most w + h - 1), inside buf[..size].
            unsafe {
                *rows.add((y * rb8 + x) >> 3) |= 1 << (x & 7);
                *rrows.add((y * rb8 + w - x) >> 3) |= 1 << ((w - x) & 7);
                *cols.add((x * cb8 + y) >> 3) |= 1 << (y & 7);
                *diags.add(((x + h - 1 - y) * db8 + y) >> 3) |= 1 << (y & 7);
                *antis.add(((x + y) * db8 + y) >> 3) |= 1 << (y & 7);
            }
            found &= found - 1;
        }
        i += 8;
    }

    // Each A = (x, y) with x <= w - 2 and y <= h - 2 (any other has no
    // room for a square).
    let mut count = 0;
    for y in 0..h - 1 {
        let mut base = 0;
        while base < w - 1 {
            // SAFETY: base <= w - 2, so the read starts inside row y and
            // ends by byte (y + 1) * rb + 7 < size. Keep x <= w - 2 only.
            let mut xs = unsafe { bits(rows, y * rb8 + base) } & !0 >> (64 - (w - 1 - base).min(CHUNK));
            while xs != 0 {
                let x = base + xs.trailing_zeros() as usize;
                xs &= xs - 1;
                // SAFETY (both arms): and3 asks for the bits of a = 1..=n
                // (or b = 0..n), and for each the three corners are in the
                // grid, as a + b <= h - 1 - y, b <= x and a <= w - 1 - x.
                // So each 8-byte read starts at a grid cell's bit and stays
                // in buf (above). Past n, the walk leaves the grid through
                // the edge whose bound made n: B's row (right) or C's
                // diagonal (bottom) for b, D's row (left) or C's
                // anti-diagonal (bottom) for a, which read as zeros.
                if 2 * x + 2 <= w {
                    // At most x + 1 values of b, at least as many of a.
                    let (mut at_b, mut at_d) = (y * rb8 + x + 1, x * cb8 + y + 1);
                    let mut at_c = (x + h - 1 - y) * db8 + y + 1;
                    for b in 0..=x.min(h - 2 - y) {
                        // B = (x + a, r) along row r, D = (x - b, y + a)
                        // down column x - b, C = (x - b + a, r + a) down
                        // diagonal x - y - 2b + h - 1; n >= 1 as r <= h - 2.
                        let r = y + b;
                        let n = (h - 1 - r).min(w - 1 - x);
                        count += unsafe { and3(rows, at_b, cols, at_d, diags, at_c, n) };
                        at_b += rb8;
                        at_d = at_d.wrapping_sub(cb8);
                        at_c = at_c.wrapping_sub(2 * db8 - 1);
                    }
                } else {
                    // At most w - 1 - x values of a, fewer than of b.
                    let (mut at_b, mut at_d) = (x * cb8 + y, y * rb8 + w - x);
                    let mut at_c = (x + y) * db8 + y;
                    for a in 1..=(w - 1 - x).min(h - 1 - y) {
                        // B = (x + a, y + b) down column x + a, D = (x - b,
                        // s) left along row s, C = (x + a - b, s + b) down
                        // anti-diagonal x + y + 2a; b in 0..=x.min(h - 1 - s).
                        let s = y + a;
                        let n = x.min(h - 1 - s) + 1;
                        at_b += cb8;
                        at_d += rb8;
                        at_c += 2 * db8 + 1;
                        count += unsafe { and3(cols, at_b, rrows, at_d, antis, at_c, n) };
                    }
                }
            }
            base += CHUNK;
        }
    }
    count
}

fn main() {
    aoc::answer(solve(aoc::input()) as u64);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_1() {
        assert_eq!(solve(include_bytes!("example-p2-1.txt")), 1);
    }

    #[test]
    fn example_2() {
        assert_eq!(solve(include_bytes!("example-p2-2.txt")), 1);
    }

    #[test]
    fn example_3() {
        assert_eq!(solve(include_bytes!("example-p2-3.txt")), 1);
    }

    #[test]
    fn example_4() {
        assert_eq!(solve(include_bytes!("example-p2-4.txt")), 1);
    }

    #[test]
    fn example_5() {
        assert_eq!(solve(include_bytes!("example-p2-5.txt")), 6);
    }

    #[test]
    fn example_6() {
        assert_eq!(solve(include_bytes!("example-p2-6.txt")), 6);
    }

    #[test]
    fn example_7() {
        assert_eq!(solve(include_bytes!("example-p2-7.txt")), 5);
    }

    #[test]
    fn example_8() {
        assert_eq!(solve(include_bytes!("example-p2-8.txt")), 196);
    }

    #[test]
    fn crlf_and_no_final_newline() {
        let lf = include_str!("example-p2-8.txt");
        let crlf = lf.replace('\n', "\r\n");
        assert_eq!(solve(crlf.as_bytes()), 196);
        assert_eq!(solve(crlf.trim_end().as_bytes()), 196);
        assert_eq!(solve(lf.trim_end().as_bytes()), 196);
        let six = include_str!("example-p2-6.txt").replace('\n', "\r\n");
        assert_eq!(solve(six.trim_end().as_bytes()), 6);
    }

    // D = (-2, 2) would be the last byte of row 1 in flat offsets.
    #[test]
    fn no_wrap_left() {
        assert_eq!(solve(b"#....\n....#\n..#..\n.....\n#....\n"), 0);
    }

    // B = (4, 0) and C = (4, 2) would be the first bytes of rows 1 and 3.
    #[test]
    fn no_wrap_right() {
        assert_eq!(solve(b"..#\n#..\n..#\n#..\n"), 0);
        assert_eq!(solve(b"..#\r\n#..\r\n..#\r\n#.."), 0);
    }

    // Corners above row 0 or below the last row: the reference's other
    // rotation of these pairs would need them.
    #[test]
    fn no_corner_outside_rows() {
        assert_eq!(solve(b"#.#\n"), 0);
        assert_eq!(solve(b".#.\n#.#\n"), 0);
        assert_eq!(solve(b"#.#\n.#.\n"), 0);
        assert_eq!(solve(b".#.\n#.#\n.#.\n"), 1);
    }

    #[test]
    fn degenerate() {
        assert_eq!(solve(b""), 0);
        assert_eq!(solve(b"\n"), 0);
        assert_eq!(solve(b"#"), 0);
        assert_eq!(solve(b"####\n"), 0);
        assert_eq!(solve(b"#\n#\n#\n#\n"), 0);
        assert_eq!(solve(b"##\n##"), 1);
    }

    // Tall and wide thin grids (w + h past CAP / 16; on wasm32 the 3-wide
    // one's grid sizes would overflow usize) go to big_squares.
    #[test]
    fn thin_grids() {
        let tall = format!("...\n{}.##\n.##\n", "...\n".repeat(185_000));
        assert_eq!(solve(tall.as_bytes()), 1);
        let wide = format!("{0}##\n{0}##\n", ".".repeat(5000));
        assert_eq!(solve(wide.as_bytes()), 1);
    }

    // A tilted square (v = (3, 1)) and an axis one in a grid too big for
    // the bit grids, so big_squares counts them.
    #[test]
    fn big_grid() {
        let (w, h) = (300, 200);
        let mut g = vec![b'.'; (w + 1) * h];
        for y in 0..h {
            g[y * (w + 1) + w] = b'\n';
        }
        for (x, y) in [(100, 0), (103, 1), (102, 4), (99, 3), (0, 190), (9, 190), (0, 199), (9, 199)] {
            g[y * (w + 1) + x] = b'#';
        }
        assert_eq!(solve(&g), 2);
    }

    // Both paths agree on mixed grids, dense and sparse, w != h, up to the
    // biggest the bit grids take.
    #[test]
    fn bit_grids_match_big_squares() {
        let mut s = 1u32;
        let sizes = [(40, 30, 30), (17, 60, 60), (64, 9, 90), (57, 57, 8), (5, 70, 100), (150, 150, 10), (120, 70, 50)];
        for (w, h, pct) in sizes {
            let mut g = Vec::new();
            for _ in 0..h {
                for _ in 0..w {
                    s = s.wrapping_mul(1_103_515_245).wrapping_add(12345);
                    g.push(if (s >> 16) % 100 < pct { b'#' } else { b'.' });
                }
                g.push(b'\n');
            }
            assert_eq!(solve(&g), big_squares(&g, w + 1, w, h), "{w}x{h}");
        }
    }
}
