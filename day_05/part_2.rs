#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_05_part_2_ref"
edition = "2024"
[dependencies]
---

// Part 1's buttons, pressed any number of times, on a screen of four digits:
// a press whose result would be above 9999 does nothing. Results that are no
// number at all (an append of "+5" to a nonzero value, a replace leaving no
// digits or other characters) panic, as they do in part 1.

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

// What the screen shows for the decimal number s (an optional '+', then
// digits), or None if it has more than four digits.
fn display(s: &str) -> Option<u32> {
    let d = s.strip_prefix('+').unwrap_or(s);
    assert!(!d.is_empty() && d.bytes().all(|c| c.is_ascii_digit()), "not a number: {s:?}");
    let t = d.trim_start_matches('0');
    if t.len() > 4 { None } else { Some(t.parse().unwrap_or(0)) }
}

// The value after pressing b on v, or None if the press does nothing.
fn press(v: u32, b: &Button) -> Option<u32> {
    match b {
        Button::Append(a) => display(&if v == 0 { a.clone() } else { format!("{v}{a}") }),
        Button::Mul(a) => (v as u128).checked_mul(*a).filter(|&w| w <= 9999).map(|w| w as u32),
        Button::Div(a) => Some((v as u128 / a) as u32),
        Button::Replace(a, c) => display(&v.to_string().replace(a.as_str(), c)),
        Button::Oct => display(&format!("{v:o}")),
        Button::Bksp => Some(v / 10),
    }
}

fn main() {
    let input = std::io::read_to_string(std::io::stdin()).unwrap();
    let buttons = parse(&input);
    let mut seen = vec![false; 10000];
    seen[0] = true;
    let mut stack = vec![0u32];
    let mut sum: u64 = 0;
    while let Some(v) = stack.pop() {
        sum += v as u64;
        for b in &buttons {
            if let Some(w) = press(v, b) {
                if !seen[w as usize] {
                    seen[w as usize] = true;
                    stack.push(w);
                }
            }
        }
    }
    println!("{sum}");
}
