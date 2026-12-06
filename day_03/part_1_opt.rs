#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_03_part_1"
edition = "2024"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

#[path = "../aoc.rs"]
mod aoc;

// Counts the squares with a '#' at every corner. The grid is rectangular,
// so every row is `stride` bytes apart (line plus "\n" or "\r\n") and
// cell (x, y) is input byte y * stride + x. Grids of up to SMAX x HMAX
// bytes (the real input is 141 x 141) take `small`, which never looks at
// a pair of '#'; any other input takes `general`, the pair search.

// Bit k set iff p[k] is '#', for the 64 bytes at p.
//
// SAFETY: p[..64] must be readable.
#[cfg(target_arch = "wasm32")]
#[target_feature(enable = "simd128")]
#[inline]
unsafe fn hashes64(p: *const u8) -> u64 {
    use core::arch::wasm32::*;
    let h = u8x16_splat(b'#');
    let m = |k: usize| unsafe { u8x16_bitmask(u8x16_eq(v128_load(p.add(16 * k).cast()), h)) as u64 };
    m(0) | m(1) << 16 | m(2) << 32 | m(3) << 48
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn hashes64(p: *const u8) -> u64 {
    (0..64).fold(0, |m, k| m | ((unsafe { *p.add(k) } == b'#') as u64) << k)
}

// Bit k set iff g[i + k] is '#', for k in 0..64 (bytes past the end are
// not '#').
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
#[inline]
fn block(g: &[u8], i: usize) -> u64 {
    match g.get(i..i + 64) {
        // SAFETY: c is 64 bytes long.
        Some(c) => unsafe { hashes64(c.as_ptr()) },
        None => {
            let mut t = [0u8; 64];
            t[..g.len() - i].copy_from_slice(&g[i..]);
            unsafe { hashes64(t.as_ptr()) }
        }
    }
}

// ---- Small grids: bit sets.
//
// A square is counted at its bottom-right corner p = (x, y): it has side d
// (1 <= d <= min(x, y)) if (x - d, y), (x, y - d) and (x - d, y - d) are
// all '#'. Three bit sets answer that for every d at once, each read as a
// window of bits ending just before p's own bit: the input's '#' by offset
// (row y, leftwards from x), the grid by column (column x, upwards from y)
// and by diagonal (x - y's diagonal, upwards from y). AND, popcount. The
// '#' are visited in input order and each joins its column and diagonal
// after it is counted, so those windows only ever hold rows above it.
const SMAX: usize = 160;
const HMAX: usize = 160;
// Bytes before the bits of `cols` and `diags`: a window's lowest byte is
// 21 below its last one, which is at least FRONT - 1.
const FRONT: usize = 32;
const SET: usize = FRONT + SMAX * HMAX / 8 + 8;

// The 8 bytes at s[b..], little-endian.
//
// SAFETY: s[b..b + 8] in bounds.
#[inline(always)]
unsafe fn ld<const N: usize>(s: &[u8; N], b: usize) -> u64 {
    u64::from_le(unsafe { s.as_ptr().add(b).cast::<u64>().read_unaligned() })
}

// Needs stride <= SMAX and len.div_ceil(stride) <= HMAX.
#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
fn small(g: &[u8], stride: usize) -> usize {
    let len = g.len();
    let h = len.div_ceil(stride);
    // Bits per column and per diagonal, a whole number of bytes so that
    // both put row y at bit y % 8 of a byte.
    let hp = (h + 7) & !7;
    // Diagonal x - y is stored as x - y mod m: any m >= stride keeps a
    // row's cells on distinct diagonals, so the window above p (rows
    // y - d, columns x - d >= 0) only holds p's own diagonal's cells.
    let m = stride.max(h);
    // y = o / stride, exactly, for every offset o < 2^40 / stride.
    let mul = ((1u64 << 40) + stride as u64 - 1) / stride as u64;
    // The '#' of the last five 64-byte blocks, oldest first (zero before
    // the input): with block i at bytes 32..40, bit 256 + o - i is byte o.
    let mut recent = [0u8; 40];
    // Bit FRONT * 8 + x * hp + y: (x, y) is '#'.
    let mut cols = [0u8; SET];
    // Bit FRONT * 8 + (x - y mod m) * hp + y: (x, y) is '#'.
    let mut diags = [0u8; SET];
    let mut count = 0;
    let mut i = 0;
    while i < len {
        let mut found = block(g, i);
        recent.copy_within(8..40, 0);
        recent[32..40].copy_from_slice(&found.to_le_bytes());
        while found != 0 {
            let o = i + found.trailing_zeros() as usize;
            found &= found - 1;
            let y = ((o as u64 * mul) >> 40) as usize;
            let x = o - y * stride;
            let k = if x >= y { x - y } else { x + m - y };
            // The last bit of each window (d = 1), its last byte and how
            // far that bit is from the byte's top.
            let er = 256 + o - i - 1;
            let ec = FRONT * 8 + x * hp + y - 1;
            let ed = FRONT * 8 + k * hp + y - 1;
            let (sr, sc) = (7 - (er & 7), 7 - (ec & 7));
            let (br, bc, bd) = ((er >> 3) - 7, (ec >> 3) - 7, (ed >> 3) - 7);
            // Word j holds sides d = 56j + 1 ..= 56j + 56 at bits 63 down
            // to 8: the 8 bytes ending 7j bytes below each window's last,
            // shifted so its last bit is on top (cols and diags put it at
            // the same bit, y - 1 mod 8).
            // SAFETY: er >> 3 is in 31..=39, and ec >> 3, ed >> 3 are at
            // least FRONT - 1 and at most FRONT + SMAX * HMAX / 8 (x and k
            // are below SMAX, y below hp <= HMAX); j <= 2 reads from 21
            // bytes below those up to them.
            let word = |j: usize| unsafe {
                ld(&recent, br - 7 * j) << sr & (ld(&cols, bc - 7 * j) & ld(&diags, bd - 7 * j)) << sc
            };
            // Only sides up to min(x, y) fit; the window bits past them
            // belong to other rows, columns or diagonals.
            let l = x.min(y);
            let top = |n: usize| !(u64::MAX >> n);
            count += (word(0) & top(l.min(56))).count_ones() as usize
                + (word(1) & top(l.clamp(56, 112) - 56)).count_ones() as usize;
            if l > 112 {
                // l < SMAX <= 168.
                count += (word(2) & top(l - 112)).count_ones() as usize;
            }
            let bit = 1 << (y & 7);
            // SAFETY: as for the windows, both bytes are below SET.
            unsafe {
                *cols.get_unchecked_mut(FRONT + (x * hp + y) / 8) |= bit;
                *diags.get_unchecked_mut(FRONT + (k * hp + y) / 8) |= bit;
            }
        }
        i += 64;
    }
    count
}

// ---- Any other input: pairs.
//
// For each pair (p, q) of '#' in a row, q - p apart, the corners below
// are q - p rows further down.

// Room for the '#' offsets of the rows not yet counted (at most a row and
// a bit; a row with more is counted by `big_row_squares` from the input).
const MAX_ROW: usize = 512;

// Counts the squares whose top corners are the '#' at offsets `xs` (in
// order) of one row.
fn row_squares(g: &[u8], xs: &[u32], stride: usize) -> usize {
    let Some(&last) = xs.last() else { return 0 };
    // How far down a square may reach: the rows below, counted from the
    // row's last '#' so that every lookup below is in bounds. In a
    // rectangular grid that is exactly the rows below; for any other
    // input the answer may be wrong but nothing reads out of bounds.
    // last < len: xs holds offsets into g.
    let below = (g.len() - 1 - last as usize) / stride;
    let mut count = 0;
    for (a, &p) in xs.iter().enumerate() {
        let p = p as usize;
        let lim = p + below;
        for &q in &xs[a + 1..] {
            let q = q as usize;
            if q > lim {
                break;
            }
            let down = (q - p) * stride;
            // SAFETY: p < q <= last and q - p <= below, so
            // p + down < q + down <= last + below * stride <= len - 1.
            let (x, y) = unsafe { (*g.get_unchecked(p + down), *g.get_unchecked(q + down)) };
            count += (x == b'#') as usize & (y == b'#') as usize;
        }
    }
    count
}

// row_squares for the row of g[start..end] (a row with too many '#' for
// the list), reading the '#' from the input. Same bound on `below` as
// row_squares, so every lookup is in bounds.
fn big_row_squares(g: &[u8], start: usize, end: usize, stride: usize) -> usize {
    let Some(last) = (start..end).rev().find(|&x| g[x] == b'#') else { return 0 };
    let below = (g.len() - 1 - last) / stride;
    let mut count = 0;
    for p in start..=last {
        if g[p] != b'#' {
            continue;
        }
        for q in p + 1..=last.min(p + below) {
            let down = (q - p) * stride;
            count += (g[q] == b'#' && g[p + down] == b'#' && g[q + down] == b'#') as usize;
        }
    }
    count
}

#[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
fn general(g: &[u8], stride: usize) -> usize {
    let len = g.len();
    let mut count = 0;
    // The '#' offsets of the rows not yet counted, in order, in xs[lo..n].
    let mut xs = [0u32; MAX_ROW];
    let (mut lo, mut n) = (0, 0);
    // Start of the first row not yet counted.
    let mut row = 0;
    // The row whose '#' overflowed xs, if any (usize::MAX: none).
    let mut big = usize::MAX;
    // Find them, 64 bytes at a time. Unpredictable branches cost more than
    // the work here, so the first eight '#' of each 64 bytes are stored
    // unconditionally (n only moves past real ones); only the rare ninth
    // and later take the loop.
    let mut i = 0;
    while i < len {
        let mut found = block(g, i);
        if n > MAX_ROW - 80 {
            xs.copy_within(lo..n, 0);
            n -= lo;
            lo = 0;
            if n > MAX_ROW - 80 {
                // Every entry is the current row's (finished rows are
                // counted as soon as the scan passes them): drop them and
                // count the row from the input instead.
                n = 0;
                big = row;
            }
        }
        let c = found.count_ones() as usize;
        for k in 0..8 {
            xs[n + k] = (i + found.trailing_zeros() as usize) as u32;
            found &= found.wrapping_sub(1);
        }
        let mut k = n + 8;
        while found != 0 {
            xs[k] = (i + found.trailing_zeros() as usize) as u32;
            k += 1;
            found &= found - 1;
        }
        n += c;
        i += 64;
        // Count every row the scan has passed (all of its '#' are in), and
        // at the end every row left.
        let done = i >= len;
        while row + stride <= i || (done && row < len) {
            let mut e = lo;
            while e < n && (xs[e] as usize) < row + stride {
                e += 1;
            }
            count += if row == big {
                big_row_squares(g, row, len.min(row + stride), stride)
            } else {
                row_squares(g, &xs[lo..e], stride)
            };
            lo = e;
            row += stride;
        }
    }
    count
}

fn solve(g: &[u8]) -> usize {
    let len = g.len();
    let stride = g.iter().position(|&b| b == b'\n').map_or(len + 1, |i| i + 1);
    if stride <= SMAX && len.div_ceil(stride) <= HMAX {
        small(g, stride)
    } else {
        general(g, stride)
    }
}

fn main() {
    aoc::answer(solve(aoc::input()) as u64);
}

#[cfg(test)]
mod tests {
    use super::*;

    // Answer: 1
    #[test]
    fn example_1() {
        assert_eq!(solve(include_bytes!("example-1.txt")), 1);
    }

    #[test]
    fn example_2() {
        assert_eq!(solve(include_bytes!("example-2.txt")), 1);
    }

    #[test]
    fn example_3() {
        assert_eq!(solve(include_bytes!("example-3.txt")), 1);
    }

    #[test]
    fn example_4() {
        assert_eq!(solve(include_bytes!("example-4.txt")), 1);
    }

    // Answer: 1
    #[test]
    fn example_5() {
        assert_eq!(solve(include_bytes!("example-5.txt")), 2);
    }

    #[test]
    fn example_6() {
        assert_eq!(solve(include_bytes!("example-6.txt")), 2);
    }

    #[test]
    fn example_7() {
        assert_eq!(solve(include_bytes!("example-7.txt")), 2);
    }

    #[test]
    fn example_8() {
        assert_eq!(solve(include_bytes!("example-8.txt")), 2);
    }

    #[test]
    fn example_9() {
        assert_eq!(solve(include_bytes!("example-9.txt")), 5);
    }

    #[test]
    fn example_10() {
        assert_eq!(solve(include_bytes!("example-10.txt")), 30);
    }
}
