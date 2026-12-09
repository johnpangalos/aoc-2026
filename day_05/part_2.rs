#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_05_part_2_ref"
edition = "2024"
[dependencies]
---

// Part 1's buttons, pressed any number of times, on a screen of at most four
// digits: a press whose result would show more than four digits does
// nothing. The answer is the sum of every distinct value reachable from 0.
//
// Buttons parse as in part 1. A press whose result is no number at all
// (append "+5" to a nonzero value, a replace that leaves no digits or a
// stray '+') panics, as it does in part 1; so does a divide by 0.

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

// The value of the decimal string s (as u128 parses it: an optional '+',
// then digits), or None if it shows more than four digits.
fn screen(s: &str) -> Option<u32> {
    let digits = s.strip_prefix('+').unwrap_or(s);
    assert!(!digits.is_empty() && digits.bytes().all(|c| c.is_ascii_digit()), "not a number: {s:?}");
    let t = digits.trim_start_matches('0');
    if t.len() > 4 { None } else { Some(t.parse().unwrap_or(0)) }
}

// The value after pressing b on v, or None if the press does nothing.
fn press(v: u32, b: &Button) -> Option<u32> {
    let w = match b {
        Button::Append(a) => return screen(&if v == 0 { a.clone() } else { format!("{v}{a}") }),
        Button::Mul(a) => (v as u128).checked_mul(*a)?,
        Button::Div(a) => v as u128 / a,
        Button::Replace(a, c) => return screen(&v.to_string().replace(a.as_str(), c)),
        Button::Oct => return screen(&format!("{v:o}")),
        Button::Bksp => v as u128 / 10,
    };
    if w > 9999 { None } else { Some(w as u32) }
}

fn main() {
    let input = std::io::read_to_string(std::io::stdin()).unwrap();
    let buttons = parse(&input);
    let mut seen = HashSet::from([0u32]);
    let mut frontier = vec![0u32];
    while !frontier.is_empty() {
        let mut next = Vec::new();
        for &v in &frontier {
            for b in &buttons {
                if let Some(w) = press(v, b) {
                    if seen.insert(w) {
                        next.push(w);
                    }
                }
            }
        }
        frontier = next;
    }
    let answer: u64 = seen.iter().map(|&v| v as u64).sum();
    println!("{answer}");
}
