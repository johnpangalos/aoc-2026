#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
edition = "2024"
---


const PATTERN: &str = "roygbv";

fn main() {
    let input = std::io::read_to_string(std::io::stdin()).unwrap();
    let program: &str = input
        .lines().next().unwrap();

    let mut counts = [0usize; 6];
    for c in program.chars() {
        counts[PATTERN.find(c).unwrap()] += 1;
    }
    let mut pos = 0;
    let mut total = 0;
    for i in [0, 5, 4, 3, 2, 1] {
        let n = counts[i];
        if n == 0 {
            continue;
        }
        let step = (i + 5 - pos) % 6 + 1;
        total += step + 6 * (n - 1);
        pos = i;
    }
    println!("{total}");
}
