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

    let mut pos = 0;
    let mut total = 0;
    for next in program.chars() {
        let next_pos = PATTERN.find(next).unwrap();
        if next_pos == pos {
            total = total + 6;
        } else if next_pos > pos {
            total = total + next_pos - pos;
        } else {
            total = total + next_pos - pos + 6;
        }
        pos = total % 6;
    }
    println!("{total}");
}
