#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_02_part_1"
edition = "2024"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

#[path = "../aoc.rs"]
mod aoc;

// Position of a colour on the "roygbv" wheel.
fn colour(b: u8) -> usize {
    match b {
        b'r' => 0,
        b'o' => 1,
        b'y' => 2,
        b'g' => 3,
        b'b' => 4,
        b'v' => 5,
        _ => panic!("not a colour: {b}"),
    }
}

fn main() {
    let mut pos = 0;
    let mut total = 0;
    // The program is the first line.
    for &b in aoc::input() {
        if b == b'\n' || b == b'\r' {
            break;
        }
        let next = colour(b);
        // Steps forward around the 6-colour wheel, a full lap if already there.
        total += (next + 5 - pos) % 6 + 1;
        pos = next;
    }
    aoc::answer(total as u64);
}
