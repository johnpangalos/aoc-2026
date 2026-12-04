#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
edition = "2024"
[dependencies]
rustc-hash = { version = "2.1.1" }
---

use rustc_hash::FxHashMap;

fn main() {
    let input = std::io::read_to_string(std::io::stdin()).unwrap();
    let mut hash: FxHashMap<usize, usize> = FxHashMap::default();
    for num in input.lines().map(|l| l.parse().unwrap()) {
        *hash.entry(num).or_default() += 1;
    }
    let mut v: Vec<_> = hash.into_iter().collect();
    v.sort_by_key(|&(_, c)| c);
    let t: usize = v.iter().rev().take(3).map(|(n, _)| n).product();
    println!("{}", t);
}
