#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_02_part_1"
edition = "2024"
[profile.release]
opt-level = "z"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

#[path = "../aoc.rs"]
mod aoc;

// Position of each colour on the "roygbv" wheel, packed as 3-bit fields at
// bit (byte & 31): r at 18, o at 15, y at 25, g at 7, b at 2, v at 22.
// The fields don't overlap, so `rank` is one shift and one mask (wasm's
// i32.shr_u already takes the shift amount mod 32).
const RANKS: u32 = 0 << 18 | 1 << 15 | 2 << 25 | 3 << 7 | 4 << 2 | 5 << 22;

fn rank(b: u8) -> u32 {
    RANKS.wrapping_shr(b as u32) & 7
}

fn main() {
    // Each step goes forward to the next colour, a full lap if already there,
    // so the steps telescope: the total is the last position (counted from
    // r at 0) plus 6 for every step whose colour is not after the previous
    // one on the wheel.
    let mut pos = 0;
    let mut laps = 0;
    // The program is the first line: stop at its '\n' (or the '\r' of a
    // "\r\n"); both sort below every colour letter.
    for &b in aoc::input() {
        if b < b'a' {
            break;
        }
        let next = rank(b);
        laps += (next <= pos) as u32;
        pos = next;
    }
    aoc::answer((pos + 6 * laps) as u64);
}
