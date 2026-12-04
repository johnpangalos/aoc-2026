#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_03_part_1"
edition = "2024"
[package.metadata.wasm]
# Its frame holds the 256 KiB list of every '#' (MAX_HASH x usize), plus
# 16 KiB for the rest (build-wasm.sh reads this).
stack-size = 278528
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

#[path = "../aoc.rs"]
mod aoc;

use core::mem::MaybeUninit;

// Bit 0 of every byte. The input holds only '.', '#' and line endings,
// and of those only '#' (0x23) has both bit 0 and bit 5 set ('.' is 0x2e,
// '\n' 0x0a, '\r' 0x0d), so `w & w >> 5 & ONES` marks exactly the '#'.
const ONES: u64 = 0x0101_0101_0101_0101;

// Room for the grid's '#'; a grid with nearly this many or more panics
// (traps under wasm).
const MAX_HASH: usize = 1 << 16;

// Counts the squares whose top corners are the '#' at offsets `xs` (in
// order) of one row. The grid is rectangular, so every row is `stride`
// bytes apart (line plus "\n" or "\r\n"): the corners below a pair
// (p, q), q - p apart, are q - p rows further down.
fn row_squares(g: &[u8], xs: &[usize], stride: usize) -> usize {
    let Some(&last) = xs.last() else { return 0 };
    // How far down a square may reach: the rows below, counted from the
    // row's last '#' so that every lookup below is in bounds. In a
    // rectangular grid that is exactly the rows below; for any other
    // input the answer may be wrong but nothing reads out of bounds.
    // last < len: xs holds offsets into g.
    let below = (g.len() - 1 - last) / stride;
    let mut count = 0;
    for (a, &p) in xs.iter().enumerate() {
        let lim = p + below;
        for &q in &xs[a + 1..] {
            if q > lim {
                break;
            }
            let down = (q - p) * stride;
            // SAFETY: p < q <= last and q - p <= below, so
            // p + down < q + down <= last + below * stride <= len - 1.
            let (x, y) = unsafe { (*g.get_unchecked(p + down), *g.get_unchecked(q + down)) };
            // Of '.', '#', '\n' and '\r', only '#' & '#' gives '#'.
            count += (x & y == b'#') as usize;
        }
    }
    count
}

// xs[..n], which the caller has written.
//
// SAFETY: the caller must have initialised xs[..n].
unsafe fn written(xs: &[MaybeUninit<usize>], n: usize) -> &[usize] {
    // SAFETY: MaybeUninit<usize> has usize's layout, and xs[..n] is
    // initialised (the caller's promise).
    unsafe { &*(&raw const xs[..n] as *const [usize]) }
}

fn solve(g: &[u8]) -> usize {
    let len = g.len();
    let stride = g.iter().position(|&b| b == b'\n').map_or(len + 1, |i| i + 1);
    // Every '#' offset, in order. Left uninitialised: zeroing it would
    // touch 256 KiB of fresh wasm memory, and every fresh 4 KiB page costs
    // about 2 us, more than the whole solve. Only xs[..n] is ever read;
    // xs[n] and xs[n + 1] may hold junk.
    let mut xs = [const { MaybeUninit::<usize>::uninit() }; MAX_HASH];
    let mut n = 0;
    // Pass 1: find them, 8 bytes at a time. Unpredictable branches cost
    // more than the work here, so the first two '#' of each 8 bytes are
    // stored unconditionally (n only moves past real ones); only the
    // rare third and later take the loop.
    let mut i = 0;
    while i < len {
        let w = match g.get(i..i + 8) {
            Some(c) => u64::from_le_bytes(c.try_into().unwrap()),
            // Past the end reads as zero bytes, which are not '#'.
            None => g[i..].iter().rev().fold(0, |w, &b| w << 8 | b as u64),
        };
        let mut found = w & w >> 5 & ONES;
        xs[n].write(i + (found.trailing_zeros() >> 3) as usize);
        n += (found != 0) as usize;
        found &= found.wrapping_sub(1);
        xs[n].write(i + (found.trailing_zeros() >> 3) as usize);
        n += (found != 0) as usize;
        found &= found.wrapping_sub(1);
        while found != 0 {
            xs[n].write(i + (found.trailing_zeros() >> 3) as usize);
            n += 1;
            found &= found - 1;
        }
        i += 8;
    }
    // SAFETY: xs[..n] were all written above.
    let xs = unsafe { written(&xs, n) };
    // Pass 2: row by row.
    let mut count = 0;
    let mut a = 0;
    let mut row = 0;
    while a < n {
        let mut e = a;
        while e < n && xs[e] < row + stride {
            e += 1;
        }
        count += row_squares(g, &xs[a..e], stride);
        a = e;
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
