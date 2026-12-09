#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_08_part_1_ref"
edition = "2024"
[dependencies]
---

// Input: three non-blank lines, in order, "Seed: <lowercase letters>",
// "Password start: <n>" and "Password length: <n>" (blank lines and ASCII
// whitespace around lines and values ignored). Letters are numbered from 1.
//
// Builds the string step by step until it holds the password's last letter:
// step n appends the n letters from the nth, reversed. A step that would
// read past the end of the string (seeds under 2 letters) panics.

fn parse(input: &str) -> (Vec<u8>, u64, u64) {
    let mut lines = input.lines().map(str::trim_ascii).filter(|l| !l.is_empty());
    let mut field = |name: &str| lines.next().unwrap().strip_prefix(name).unwrap().trim_ascii();
    let seed = field("Seed:").as_bytes().to_vec();
    let start: u64 = field("Password start:").parse().unwrap();
    let length: u64 = field("Password length:").parse().unwrap();
    assert!(lines.next().is_none(), "trailing lines");
    assert!(seed.iter().all(u8::is_ascii_lowercase), "seed not lowercase");
    assert!(start >= 1, "letters count from 1");
    (seed, start, length)
}

fn main() {
    let input = std::io::read_to_string(std::io::stdin()).unwrap();
    let (mut s, start, length) = parse(&input);
    let from = usize::try_from(start - 1).unwrap();
    let to = from.checked_add(usize::try_from(length).unwrap()).unwrap();
    let mut n = 1;
    while s.len() < to {
        let block: Vec<u8> = s[n - 1..2 * n - 1].iter().rev().copied().collect();
        s.extend(block);
        n += 1;
    }
    println!("{}", String::from_utf8(s[from..to].to_vec()).unwrap());
}
