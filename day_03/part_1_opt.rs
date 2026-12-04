#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_03_part_1"
edition = "2024"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

#[path = "../aoc.rs"]
mod aoc;

const LO7: u64 = 0x7f7f_7f7f_7f7f_7f7f;
const HASH: u64 = 0x2323_2323_2323_2323;

// One bit (the top bit of its byte) per '#' among the up to 8 bytes at
// g[i..end]. Reads 8 bytes at once while they lie inside the input; only
// the last few bytes of the input go byte by byte.
fn hashes(g: &[u8], i: usize, end: usize) -> u64 {
    let w = match g.get(i..i + 8) {
        Some(c) => u64::from_le_bytes(c.try_into().unwrap()),
        None => g[i..].iter().rev().fold(0, |w, &b| w << 8 | b as u64),
    };
    // Exact zero-byte test on w ^ '#': no false hits from carries.
    let x = w ^ HASH;
    let found = !(((x & LO7) + LO7) | x | LO7);
    let n = end - i;
    if n < 8 { found & ((1 << (8 * n)) - 1) } else { found }
}

// Most '#' one row may hold; a row with more panics (traps under wasm).
const MAX_ROW: usize = 4096;

// Counts squares whose four corners are '#'. The grid is rectangular, so
// every row is `stride` bytes apart (line plus "\n" or "\r\n"): the corners
// below a pair (p, q) on one row, q - p apart, are q - p rows further down.
fn solve(g: &[u8]) -> usize {
    let len = g.len();
    let stride = g.iter().position(|&b| b == b'\n').map_or(len + 1, |i| i + 1);
    let mut xs = [0; MAX_ROW];
    let mut count = 0;
    let mut row = 0;
    while row < len {
        let end = len.min(row + stride);
        let mut n = 0;
        let mut i = row;
        while i < end {
            let mut found = hashes(g, i, end);
            while found != 0 {
                xs[n] = i + (found.trailing_zeros() >> 3) as usize;
                n += 1;
                found &= found - 1;
            }
            i += 8;
        }
        // Rows below this one: no square is taller, and it keeps
        // p + (q - p) * stride below 2 * len.
        let below = (len - 1 - row) / stride;
        let xs = &xs[..n];
        for (a, &p) in xs.iter().enumerate() {
            for &q in &xs[a + 1..] {
                if q - p > below {
                    break;
                }
                let down = (q - p) * stride;
                if g.get(p + down) == Some(&b'#') && g.get(q + down) == Some(&b'#') {
                    count += 1;
                }
            }
        }
        row += stride;
    }
    count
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
