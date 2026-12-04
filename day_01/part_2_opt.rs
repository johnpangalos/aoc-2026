#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_01_part_2"
edition = "2024"

# aoc::for_each_chunk instead of aoc::input (see aoc.rs).
[features]
default = ["chunked"]
chunked = []
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

#[path = "../aoc.rs"]
mod aoc;

// Counts per number, aligned so the scan can read them in pairs.
#[repr(align(8))]
struct Counts([u32; 1000]);

// One byte of the general parser: digits build n, a line end counts it.
fn step(b: u8, n: &mut usize, digits: &mut bool, counts: &mut [u32; 1000]) {
    match b {
        b'0'..=b'9' => {
            *n = *n * 10 + (b - b'0') as usize;
            *digits = true;
        }
        // '\n', or the '\r' of a CRLF ending (its '\n' then sees no digits)
        b'\n' | b'\r' => {
            if *digits {
                counts[*n] += 1;
            }
            *n = 0;
            *digits = false;
        }
        _ => panic!("not a digit: {b}"),
    }
}

// Product of the three least frequent numbers (one 3-digit number per line).
fn main() {
    let mut counts = Counts([0; 1000]);
    let counts = &mut counts.0;
    // The number so far on the current line, and whether it has any digits
    // yet. Kept across chunks: a line can straddle a chunk boundary.
    let mut n = 0;
    let mut digits = false;
    aoc::for_each_chunk(|chunk| {
        let mut rest = chunk;
        // Finish a line the previous chunk ended in the middle of.
        while let [b, tail @ ..] = rest {
            if !digits {
                break;
            }
            step(*b, &mut n, &mut digits, counts);
            rest = tail;
        }
        // Fast path, from a line start: lines of exactly three digits and
        // '\n', two at a time. After the xor, each line's bytes (low first)
        // are 0..=9, 0..=9, 0..=9, 0 exactly when they were three ASCII digits
        // and '\n'. Adding 6 sets bit 4 of a 0x0a..=0x0f lane; any other bad
        // lane has a bit in the mask already, and a carry out of a lane (or of
        // the u64) needs a lane >= 0xfa, which does.
        while let [a, b, c, d, e, f, g, h, tail @ ..] = rest {
            let x = u64::from_le_bytes([*a, *b, *c, *d, *e, *f, *g, *h]) ^ 0x0a30_3030_0a30_3030;
            if (x | x.wrapping_add(0x0006_0606_0006_0606)) & 0xfff0_f0f0_fff0_f0f0 != 0 {
                break;
            }
            for w in [x as u32, (x >> 32) as u32] {
                let n = (w & 15) * 100 + (w >> 8 & 15) * 10 + (w >> 16 & 15);
                // SAFETY: each digit is at most 9, so n <= 999.
                unsafe { *counts.get_unchecked_mut(n as usize) += 1 };
            }
            rest = tail;
        }
        // Anything else to the chunk's end: an odd last line, other widths,
        // CRLF, a line cut off by the chunk boundary.
        for &b in rest {
            step(b, &mut n, &mut digits, counts);
        }
    });
    if digits {
        counts[n] += 1;
    }

    // Keys pack (count, number) so one compare ranks by count; bottom
    // three kept lowest first. Numbers that never appear are skipped.
    let mut low = [u32::MAX; 3];
    // Counts are read two at a time as one u64 (lane 0 = even number). A
    // pair is looked at closely only if a lane holds 1 <= c < t, where t is
    // the count of the current third lowest: numbers only grow, so a later
    // count >= t can never rank below it. Counts stay below 2^31 (that many
    // lines would take 4 GiB; wasm input is at most 1 MiB), so with each
    // lane's top bit set first, the lane-wise subtractions below never
    // borrow across lanes.
    const H: u64 = 0x8000_0000_8000_0000;
    const L: u64 = 0x0000_0001_0000_0001;
    let mut t = L * (u32::MAX >> 10) as u64;
    // SAFETY: Counts is 8-byte aligned and 4000 bytes long, so it is
    // exactly 500 u64s; this shared view is only used while counts is not
    // written again.
    let pairs = unsafe { &*(counts.as_ptr() as *const [u64; 500]) };
    for (i, &x) in pairs.iter().enumerate() {
        let y = x | H;
        if (y - L) & !(y - t) & H == 0 {
            continue;
        }
        for (j, c) in [x as u32, (x >> 32) as u32].into_iter().enumerate() {
            let key = c << 10 | (2 * i + j) as u32;
            if c != 0 && key < low[2] {
                low[2] = key;
                if low[2] < low[1] {
                    low.swap(1, 2);
                    if low[1] < low[0] {
                        low.swap(0, 1);
                    }
                }
                t = L * (low[2] >> 10) as u64;
            }
        }
    }
    let seen = low.iter().filter(|&&key| key != u32::MAX);
    aoc::answer(seen.map(|&key| (key & 1023) as u64).product());
}
