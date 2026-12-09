#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_09_part_1_ref"
edition = "2024"
[dependencies]
---

// Directions as bits: up, right, down, left.
const U: u8 = 1;
const R: u8 = 2;
const D: u8 = 4;
const L: u8 = 8;
const SHAPES: [u8; 6] = [b'|', b'-', b'F', b'7', b'L', b'J'];

// The directions a trace connects to (0 for '#' and '.').
fn conns(c: u8) -> u8 {
    match c {
        b'|' => U | D,
        b'-' => L | R,
        b'F' => D | R,
        b'7' => D | L,
        b'L' => U | R,
        b'J' => U | L,
        _ => 0,
    }
}

fn opposite(d: u8) -> u8 {
    match d {
        U => D,
        D => U,
        L => R,
        _ => L,
    }
}

fn base(c: u8) -> u64 {
    match c {
        b'|' => 2,
        b'-' => 3,
        b'F' => 5,
        b'7' => 7,
        b'L' => 11,
        b'J' => 13,
        _ => 0,
    }
}

// The tile next to (r, c) in direction d, or None off the board.
fn step(g: &[Vec<u8>], r: usize, c: usize, d: u8) -> Option<u8> {
    let (r, c) = match d {
        U => (r.checked_sub(1)?, c),
        D => (r + 1, c),
        L => (r, c.checked_sub(1)?),
        _ => (r, c + 1),
    };
    g.get(r)?.get(c).copied()
}

// The shapes (r, c) can take given its neighbours: a known trace that
// connects towards it forces a connection that way; a known trace that
// doesn't, an obstruction or the edge forbids one; a damaged tile allows
// either.
fn candidates(g: &[Vec<u8>], r: usize, c: usize) -> Vec<u8> {
    SHAPES
        .iter()
        .copied()
        .filter(|&s| {
            [U, R, D, L].iter().all(|&d| {
                let want = conns(s) & d != 0;
                match step(g, r, c, d) {
                    None | Some(b'#') => !want,
                    Some(b'.') => true,
                    Some(n) => want == (conns(n) & opposite(d) != 0),
                }
            })
        })
        .collect()
}

fn main() {
    let input = std::io::read_to_string(std::io::stdin()).unwrap();
    let mut g: Vec<Vec<u8>> = input.lines().map(|l| l.as_bytes().to_vec()).collect();
    for row in &g {
        assert_eq!(row.len(), g[0].len(), "ragged rows");
        assert!(row.iter().all(|c| b"#.|-F7LJ".contains(c)), "bad tile");
    }
    // Fix every damaged tile that can take only one shape, until none can.
    loop {
        let mut changed = false;
        for r in 0..g.len() {
            for c in 0..g[r].len() {
                if g[r][c] == b'.' {
                    let s = candidates(&g, r, c);
                    if s.len() == 1 {
                        g[r][c] = s[0];
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    // A consistent board: every tile, known or not, can still take a shape
    // that fits (a known one its own). Then the result doesn't depend on
    // the order of the deductions.
    for r in 0..g.len() {
        for c in 0..g[r].len() {
            match g[r][c] {
                b'#' => {}
                b'.' => assert!(!candidates(&g, r, c).is_empty(), "no shape fits"),
                t => assert!(candidates(&g, r, c).contains(&t), "trace doesn't fit"),
            }
        }
    }
    if std::env::var_os("SHOW").is_some() {
        for row in &g {
            eprintln!("{}", String::from_utf8_lossy(row));
        }
    }
    let mut answer = 0;
    for (r, row) in g.iter().enumerate() {
        for (c, &t) in row.iter().enumerate() {
            answer += base(t) * (1 + r as u64 + 1000 * c as u64);
        }
    }
    println!("{answer}");
}
