#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_01_part_1"
edition = "2024"

# aoc::for_each_chunk instead of aoc::input (see aoc.rs).
[features]
default = ["chunked"]
chunked = []
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

#[path = "../aoc.rs"]
mod aoc;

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

// Product of the three most frequent numbers (one 3-digit number per line).
fn main() {
    let mut counts = [0u32; 1000];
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
            step(*b, &mut n, &mut digits, &mut counts);
            rest = tail;
        }
        // Fast path, from a line start: lines of exactly three digits and '\n'.
        while let [a @ b'0'..=b'9', b @ b'0'..=b'9', c @ b'0'..=b'9', b'\n', tail @ ..] = rest {
            counts[(*a - b'0') as usize * 100 + (*b - b'0') as usize * 10 + (*c - b'0') as usize] += 1;
            rest = tail;
        }
        // Anything else to the chunk's end: other widths, CRLF, a line cut
        // off by the chunk boundary.
        for &b in rest {
            step(b, &mut n, &mut digits, &mut counts);
        }
    });
    if digits {
        counts[n] += 1;
    }

    // Keys pack (count, number) so one compare ranks by count; top three
    // kept highest first. Numbers that never appear have count 0.
    let mut top = [0u32; 3];
    for (n, &c) in counts.iter().enumerate() {
        let key = c << 10 | n as u32;
        if key > top[2] {
            top[2] = key;
            if top[2] > top[1] {
                top.swap(1, 2);
                if top[1] > top[0] {
                    top.swap(0, 1);
                }
            }
        }
    }
    let seen = top.iter().filter(|&&key| key >> 10 != 0);
    aoc::answer(seen.map(|&key| (key & 1023) as u64).product());
}
