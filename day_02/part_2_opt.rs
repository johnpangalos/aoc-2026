#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_02_part_2"
edition = "2024"
[profile.release]
opt-level = "z"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

#[path = "../aoc.rs"]
mod aoc;

// Bit for each colour byte, offset by b'`' so all six fit in a u32.
const fn bit(c: u8) -> u32 {
    1 << (c - b'`')
}
const COLOURS: u32 = bit(b'r') | bit(b'o') | bit(b'y') | bit(b'g') | bit(b'b') | bit(b'v');

fn main() {
    // Which colours occur in the program (the first line), and its length.
    let mut seen = 0u32;
    let mut len = 0u32;
    for &b in aoc::input() {
        if b == b'\n' || b == b'\r' {
            break;
        }
        // Anything outside b'`'..=b'\x7f' is not a colour; flag it as such.
        let x = (b as u32).wrapping_sub(b'`' as u32);
        seen |= if x < 32 { 1 << x } else { 1 };
        len += 1;
    }
    assert!(seen & !COLOURS == 0, "the program has a byte that is not a colour");

    // The reference visits the colours in "rvbgyo" order (wheel positions 0,
    // 5, 4, 3, 2, 1) starting at r, each colour costing one step per
    // occurrence plus a forward walk from the previous colour. Each visited
    // colour's first walk is 6 minus how far back the wheel it moved, and
    // those backward moves add up to k, the "rvbgyo" index of the last colour
    // present. So the total is 6 * len - k.
    let k = if seen & bit(b'o') != 0 {
        5
    } else if seen & bit(b'y') != 0 {
        4
    } else if seen & bit(b'g') != 0 {
        3
    } else if seen & bit(b'b') != 0 {
        2
    } else if seen & bit(b'v') != 0 {
        1
    } else {
        0
    };
    aoc::answer(6 * len as u64 - k);
}
