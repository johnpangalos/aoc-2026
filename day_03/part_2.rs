#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
edition = "2024"
[dependencies]
---

fn main() {
    let input = std::io::read_to_string(std::io::stdin()).unwrap();
    let answer = input.lines().count();
    println!("{answer}");
}
