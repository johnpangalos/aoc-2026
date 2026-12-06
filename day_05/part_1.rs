#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_05_part_1_ref"
edition = "2024"
[dependencies]
---

use std::collections::HashSet;

enum Button {
    Append(String),
    Mul(u128),
    Div(u128),
    Replace(String, String),
    Oct,
    Bksp,
}

fn parse(input: &str) -> Vec<Button> {
    input
        .split_whitespace()
        .map(|tok| {
            let b = tok.trim_start_matches('[').trim_end_matches(']');
            if b == "oct" {
                Button::Oct
            } else if b == "bksp" {
                Button::Bksp
            } else if let Some(n) = b.strip_prefix('*') {
                Button::Mul(n.parse().unwrap())
            } else if let Some(n) = b.strip_prefix('/') {
                Button::Div(n.parse().unwrap())
            } else if let Some((a, c)) = b.split_once("->") {
                Button::Replace(a.to_string(), c.to_string())
            } else {
                b.parse::<u128>().unwrap();
                Button::Append(b.to_string())
            }
        })
        .collect()
}

fn press(v: u128, b: &Button) -> u128 {
    match b {
        Button::Append(a) => {
            if v == 0 {
                a.parse().unwrap()
            } else {
                format!("{v}{a}").parse().unwrap()
            }
        }
        Button::Mul(a) => v.checked_mul(*a).unwrap(),
        Button::Div(a) => v / a,
        Button::Replace(a, c) => v.to_string().replace(a.as_str(), c).parse().unwrap(),
        Button::Oct => format!("{v:o}").parse().unwrap(),
        Button::Bksp => v / 10,
    }
}

fn main() {
    let input = std::io::read_to_string(std::io::stdin()).unwrap();
    let buttons = parse(&input);
    let mut seen = HashSet::from([0u128]);
    let mut frontier = vec![0u128];
    for _ in 0..3 {
        let mut next = Vec::new();
        for &v in &frontier {
            for b in &buttons {
                let w = press(v, b);
                if seen.insert(w) {
                    next.push(w);
                }
            }
        }
        frontier = next;
    }
    let answer: u128 = seen.iter().sum();
    println!("{answer}");
}
