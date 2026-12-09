#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_09_part_2_ref"
edition = "2024"
[dependencies]
---

// Part 2 (reconstructed, not official text): the traces form one loop
// through every tile that isn't an obstruction. Deduction as in part 1,
// plus: a damaged tile can't connect to a neighbour that is already in the
// same piece of trace (cells joined by known connections), unless that
// connection closes the single loop through all of them. Scored as in
// part 1, counting the traces known at the end.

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

struct Board {
    g: Vec<Vec<u8>>,
    w: usize,
    // Union-find over cells (r * w + c) joined by known connections.
    parent: Vec<usize>,
    // Known connections, and tiles that aren't obstructions.
    edges: usize,
    cells: usize,
}

impl Board {
    // The cell next to (r, c) in direction d, or None off the board.
    fn step(&self, r: usize, c: usize, d: u8) -> Option<(usize, usize)> {
        let (r, c) = match d {
            U => (r.checked_sub(1)?, c),
            D => (r + 1, c),
            L => (r, c.checked_sub(1)?),
            _ => (r, c + 1),
        };
        (r < self.g.len() && c < self.w).then_some((r, c))
    }

    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            self.parent[x] = self.parent[self.parent[x]];
            x = self.parent[x];
        }
        x
    }

    // Joins two cells; false if they were already joined.
    fn union(&mut self, a: usize, b: usize) -> bool {
        let (a, b) = (self.find(a), self.find(b));
        self.parent[a] = b;
        a != b
    }

    // Whether the connection from (r, c) towards d is known: either end is
    // a trace that connects to the other.
    fn known(&self, r: usize, c: usize, d: u8) -> bool {
        let Some((nr, nc)) = self.step(r, c, d) else { return false };
        conns(self.g[r][c]) & d != 0 || conns(self.g[nr][nc]) & opposite(d) != 0
    }

    // Rebuilds the pieces from the known connections; false if they hold a
    // loop that isn't one through every cell.
    fn rebuild(&mut self) -> bool {
        let n = self.g.len() * self.w;
        self.parent = (0..n).collect();
        self.edges = 0;
        let mut loops = 0;
        for r in 0..self.g.len() {
            for c in 0..self.w {
                for d in [R, D] {
                    if self.known(r, c, d) {
                        let (nr, nc) = self.step(r, c, d).unwrap();
                        self.edges += 1;
                        if !self.union(r * self.w + c, nr * self.w + nc) {
                            loops += 1;
                        }
                    }
                }
            }
        }
        loops == 0 || (loops == 1 && self.edges == self.cells)
    }

    // The shapes (r, c) can take: part 1's rule, plus no connection that
    // isn't known yet between two cells of one piece, but the one that
    // would close the loop through every cell.
    fn candidates(&mut self, r: usize, c: usize) -> Vec<u8> {
        let mut out = Vec::new();
        'shape: for s in SHAPES {
            for d in [U, R, D, L] {
                let want = conns(s) & d != 0;
                let Some((nr, nc)) = self.step(r, c, d) else {
                    if want {
                        continue 'shape;
                    }
                    continue;
                };
                let n = self.g[nr][nc];
                let fits = match n {
                    b'#' => !want,
                    b'.' => true,
                    _ => want == (conns(n) & opposite(d) != 0),
                };
                if !fits {
                    continue 'shape;
                }
                if want
                    && !self.known(r, c, d)
                    && self.find(r * self.w + c) == self.find(nr * self.w + nc)
                    && self.edges + 1 != self.cells
                {
                    continue 'shape;
                }
            }
            out.push(s);
        }
        out
    }

    // Sets (r, c) to s and joins it to the cells it now connects to.
    fn set(&mut self, r: usize, c: usize, s: u8) {
        for d in [U, R, D, L] {
            if conns(s) & d != 0 && !self.known(r, c, d) {
                let (nr, nc) = self.step(r, c, d).unwrap();
                self.edges += 1;
                self.union(r * self.w + c, nr * self.w + nc);
            }
        }
        self.g[r][c] = s;
    }
}

// Runs the deduction to its end, scanning the board in reading order (or
// in reverse), and checks that the result is consistent.
fn deduce(g: Vec<Vec<u8>>, w: usize, cells: usize, reverse: bool) -> Board {
    let mut b = Board { g, w, parent: Vec::new(), edges: 0, cells };
    assert!(b.rebuild(), "a small loop");
    let h = b.g.len();
    // Fix every damaged tile that can take only one shape, until none can.
    loop {
        let mut changed = false;
        for k in 0..h * w {
            let k = if reverse { h * w - 1 - k } else { k };
            let (r, c) = (k / w, k % w);
            if b.g[r][c] == b'.' {
                let s = b.candidates(r, c);
                if s.len() == 1 {
                    b.set(r, c, s[0]);
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    // A consistent board: no loop but the full one, and every tile can
    // still take a shape that fits (a known one its own).
    assert!(b.rebuild(), "a small loop");
    for r in 0..h {
        for c in 0..w {
            match b.g[r][c] {
                b'#' => {}
                b'.' => assert!(!b.candidates(r, c).is_empty(), "no shape fits"),
                t => {
                    // Its own connections are known: test the shape against
                    // the neighbours only, as part 1 does.
                    let fits = [U, R, D, L].iter().all(|&d| {
                        let want = conns(t) & d != 0;
                        match b.step(r, c, d) {
                            None => !want,
                            Some((nr, nc)) => match b.g[nr][nc] {
                                b'#' => !want,
                                b'.' => true,
                                n => want == (conns(n) & opposite(d) != 0),
                            },
                        }
                    });
                    assert!(fits, "trace doesn't fit");
                }
            }
        }
    }
    b
}

fn main() {
    let input = std::io::read_to_string(std::io::stdin()).unwrap();
    let g: Vec<Vec<u8>> = input.lines().map(|l| l.as_bytes().to_vec()).collect();
    let w = g.first().map_or(0, |r| r.len());
    for row in &g {
        assert_eq!(row.len(), w, "ragged rows");
        assert!(row.iter().all(|c| b"#.|-F7LJ".contains(c)), "bad tile");
    }
    let cells = g.iter().flatten().filter(|&&t| t != b'#').count();
    let b = deduce(g.clone(), w, cells, false);
    // The single-loop rule can make the order of the deductions matter on
    // a board that has no solution: reject a board where it does.
    assert!(deduce(g, w, cells, true).g == b.g, "order-dependent board");
    if std::env::var_os("SHOW").is_some() {
        for row in &b.g {
            eprintln!("{}", String::from_utf8_lossy(row));
        }
        let left = b.g.iter().flatten().filter(|&&t| t == b'.').count();
        eprintln!("damaged left: {left}, pieces' connections: {} of {}", b.edges, b.cells);
    }
    let mut answer = 0;
    for (r, row) in b.g.iter().enumerate() {
        for (c, &t) in row.iter().enumerate() {
            answer += base(t) * (1 + r as u64 + 1000 * c as u64);
        }
    }
    println!("{answer}");
}
