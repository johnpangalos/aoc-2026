#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_06_part_2_ref"
edition = "2024"
[dependencies]
---

// Part 2 (reconstructed rule, not the official text): lay the grid out in
// the frame where light 1 is at (47, 30), light 2 at (29, 59) and light 3
// at (56, 35), in whichever of the 8 orientations (rotations and
// reflections) puts all three there, and print light 2026's position as
// "x,y". Panics unless the input is a full square grid with exactly one
// such orientation.

use std::collections::{HashMap, HashSet, VecDeque};

const ANCHORS: [(u32, (i64, i64)); 3] = [(1, (47, 30)), (2, (29, 59)), (3, (56, 35))];
const TARGET: u32 = 2026;

fn bfs(adj: &HashMap<u32, Vec<u32>>, from: u32) -> HashMap<u32, i64> {
    let mut dist = HashMap::from([(from, 0)]);
    let mut queue = VecDeque::from([from]);
    while let Some(v) = queue.pop_front() {
        let d = dist[&v];
        for &w in &adj[&v] {
            if !dist.contains_key(&w) {
                dist.insert(w, d + 1);
                queue.push_back(w);
            }
        }
    }
    dist
}

fn main() {
    let input = std::io::read_to_string(std::io::stdin()).unwrap();
    let mut adj: HashMap<u32, Vec<u32>> = HashMap::new();
    for line in input.lines().filter(|l| !l.trim().is_empty()) {
        let (a, rest) = line.trim().split_once('-').unwrap();
        let a: u32 = a.parse().unwrap();
        adj.entry(a).or_default();
        for b in rest.split(',') {
            let b: u32 = b.parse().unwrap();
            if !adj[&a].contains(&b) {
                adj.get_mut(&a).unwrap().push(b);
                adj.entry(b).or_default().push(a);
            }
        }
    }

    // Grid coordinates from two neighbouring corners C0 (at (0, 0)) and
    // CA (at (s - 1, 0)): dist(C0, v) = x + y, dist(CA, v) = s - 1 - x + y.
    let n = adj.len() as i64;
    let s = (n as f64).sqrt().round() as i64;
    assert!(s >= 2 && s * s == n, "not a square number of lights");
    let mut corners: Vec<u32> = adj.iter().filter(|(_, nb)| nb.len() == 2).map(|(&v, _)| v).collect();
    corners.sort();
    assert_eq!(corners.len(), 4, "not four corners");
    let d0 = bfs(&adj, corners[0]);
    let ca = *corners.iter().find(|c| d0.get(c) == Some(&(s - 1))).expect("no neighbouring corner");
    let da = bfs(&adj, ca);
    let mut pos: HashMap<u32, (i64, i64)> = HashMap::new();
    for &v in adj.keys() {
        let (a, b) = (d0[&v], da[&v]);
        assert!((a - b + s - 1) % 2 == 0, "not a grid");
        let p = ((a - b + s - 1) / 2, (a + b - (s - 1)) / 2);
        assert!((0..s).contains(&p.0) && (0..s).contains(&p.1), "not a grid");
        pos.insert(v, p);
    }
    // n lights on n distinct cells, and every connection between
    // neighbouring cells: with 2s(s - 1) connections, exactly the grid.
    let cells: HashSet<(i64, i64)> = pos.values().copied().collect();
    assert_eq!(cells.len() as i64, n, "not a grid");
    let mut edges = 0;
    for (&v, nb) in &adj {
        for w in nb {
            let (p, q) = (pos[&v], pos[w]);
            assert_eq!((p.0 - q.0).abs() + (p.1 - q.1).abs(), 1, "not a grid");
            edges += 1;
        }
    }
    assert_eq!(edges, 4 * s * (s - 1), "not a grid");

    // The 8 orientations: optionally swap x and y, then optionally negate
    // each. Each maps light 1 to its anchor; keep those that map 2 and 3 to
    // theirs too.
    let rel = |v: u32| {
        let (p, o) = (pos[&v], pos[&ANCHORS[0].0]);
        (p.0 - o.0, p.1 - o.1)
    };
    let orient = |(x, y): (i64, i64), swap: bool, sx: i64, sy: i64| {
        let (x, y) = if swap { (y, x) } else { (x, y) };
        (sx * x, sy * y)
    };
    let origin = ANCHORS[0].1;
    let mut found = Vec::new();
    for swap in [false, true] {
        for sx in [1, -1] {
            for sy in [1, -1] {
                let place = |v: u32| {
                    let (x, y) = orient(rel(v), swap, sx, sy);
                    (origin.0 + x, origin.1 + y)
                };
                if ANCHORS.iter().all(|&(v, a)| place(v) == a) {
                    found.push(place(TARGET));
                }
            }
        }
    }
    assert_eq!(found.len(), 1, "no single orientation fits the anchors");
    println!("{},{}", found[0].0, found[0].1);
}
