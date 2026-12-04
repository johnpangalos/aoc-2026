#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_02_part_2"
edition = "2024"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

#[path = "../aoc.rs"]
mod aoc;

fn main() {
    // How often each byte occurs in the program (the first line).
    let mut counts = [0usize; 256];
    let mut len = 0;
    for &b in aoc::input() {
        if b == b'\n' || b == b'\r' {
            break;
        }
        counts[b as usize] += 1;
        len += 1;
    }

    // Visit the colours of the "roygbv" wheel starting at "r" and going
    // backwards; colour k of "rvbgyo" sits at wheel position i.
    let mut pos = 0;
    let mut total = 0;
    let mut seen = 0;
    for (k, &colour) in b"rvbgyo".iter().enumerate() {
        let i = (6 - k) % 6;
        let n = counts[colour as usize];
        seen += n;
        if n == 0 {
            continue;
        }
        let step = (i + 5 - pos) % 6 + 1;
        total += step + 6 * (n - 1);
        pos = i;
    }
    assert!(seen == len, "the program has a byte that is not a colour");
    aoc::answer(total as u64);
}
