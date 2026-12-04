#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_01_part_2"
edition = "2024"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

#[path = "../aoc.rs"]
mod aoc;

// Product of the three least frequent numbers (one 3-digit number per line).
fn main() {
    let mut counts = [0u32; 1000];
    let mut rest = aoc::input();
    // Fast path: lines of exactly three digits and '\n'.
    while let [a @ b'0'..=b'9', b @ b'0'..=b'9', c @ b'0'..=b'9', b'\n', tail @ ..] = rest {
        counts[(*a - b'0') as usize * 100 + (*b - b'0') as usize * 10 + (*c - b'0') as usize] += 1;
        rest = tail;
    }
    // Anything else from there on: other widths, CRLF, no final '\n'.
    let mut n = 0;
    let mut digits = false;
    for &b in rest {
        match b {
            b'0'..=b'9' => {
                n = n * 10 + (b - b'0') as usize;
                digits = true;
            }
            // '\n', or the '\r' of a CRLF ending (its '\n' then sees no digits)
            b'\n' | b'\r' => {
                if digits {
                    counts[n] += 1;
                }
                n = 0;
                digits = false;
            }
            _ => panic!("not a digit: {b}"),
        }
    }
    if digits {
        counts[n] += 1;
    }

    // Keys pack (count, number) so one compare ranks by count; bottom
    // three kept lowest first. Numbers that never appear are skipped.
    let mut low = [u32::MAX; 3];
    for (n, &c) in counts.iter().enumerate() {
        let key = c << 10 | n as u32;
        if c != 0 && key < low[2] {
            low[2] = key;
            if low[2] < low[1] {
                low.swap(1, 2);
                if low[1] < low[0] {
                    low.swap(0, 1);
                }
            }
        }
    }
    let seen = low.iter().filter(|&&key| key != u32::MAX);
    aoc::answer(seen.map(|&key| (key & 1023) as u64).product());
}
