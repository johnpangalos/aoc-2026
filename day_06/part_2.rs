#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_06_part_2_ref"
edition = "2024"
[dependencies]
---

// Part 2 as reconstructed from public solutions (the official text was
// not available): lay the grid out in the frame where light 1 sits at
// (47, 30), light 2 at (29, 59) and light 3 at (56, 35), in the one of the
// 8 orientations (rotations and reflections) that puts all three there,
// and print light 2026's position there as "x,y". Panics unless the input
// is a full square grid and exactly one orientation fits.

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
        for b in rest.split(',') {
            let b: u32 = b.parse().unwrap();
            assert_ne!(a, b, "a light connected to itself");
            if !adj.entry(a).or_default().contains(&b) {
                adj.get_mut(&a).unwrap().push(b);
                adj.entry(b).or_default().push(a);
            }
        }
    }

    // Grid positions (x, y), 0 <= x, y < s: corner C at (0, 0) and a
    // neighbouring corner D at (s - 1, 0). Then dist(C, v) = x + y and
    // dist(D, v) = s - 1 - x + y.
    let n = adj.len() as i64;
    let s = (n as f64).sqrt().round() as i64;
    assert!(s >= 2 && s * s == n, "not a square number of lights");
    let mut corners: Vec<u32> = adj.iter().filter(|(_, l)| l.len() == 2).map(|(&v, _)| v).collect();
    corners.sort();
    assert_eq!(corners.len(), 4, "not four corners");
    let dc = bfs(&adj, corners[0]);
    assert_eq!(dc.len() as i64, n, "not connected");
    let d = *corners.iter().find(|&c| dc[c] == s - 1).expect("no neighbouring corner");
    let dd = bfs(&adj, d);
    let mut pos: HashMap<u32, (i64, i64)> = HashMap::new();
    for &v in adj.keys() {
        let (a, b) = (dc[&v], dd[&v]);
        let (x2, y2) = (a - b + s - 1, a + b - (s - 1));
        assert!(x2 % 2 == 0 && y2 % 2 == 0, "not a grid");
        let p = (x2 / 2, y2 / 2);
        assert!((0..s).contains(&p.0) && (0..s).contains(&p.1), "not a grid");
        pos.insert(v, p);
    }
    // Every light on its own cell and every connection between
    // neighbouring cells; with 2s(s - 1) connections that is the grid.
    let cells: HashSet<_> = pos.values().collect();
    assert_eq!(cells.len() as i64, n, "two lights on one cell");
    let mut links = 0;
    for (v, l) in &adj {
        for w in l {
            let (p, q) = (pos[v], pos[w]);
            assert_eq!((p.0 - q.0).abs() + (p.1 - q.1).abs(), 1, "not a grid");
            links += 1;
        }
    }
    assert_eq!(links, 2 * 2 * s * (s - 1), "not a grid");

    // Positions relative to light 1, turned and/or mirrored (swap the axes
    // or not, then flip each or not), placed at light 1's anchor.
    let at = |v: u32| *pos.get(&v).unwrap_or_else(|| panic!("no light {v}"));
    let origin = at(ANCHORS[0].0);
    let mut fits = Vec::new();
    for swap in [false, true] {
        for fx in [1, -1] {
            for fy in [1, -1] {
                let place = |v: u32| {
                    let (x, y) = at(v);
                    let (dx, dy) = (x - origin.0, y - origin.1);
                    let (dx, dy) = if swap { (dy, dx) } else { (dx, dy) };
                    (ANCHORS[0].1.0 + fx * dx, ANCHORS[0].1.1 + fy * dy)
                };
                if ANCHORS.iter().all(|&(v, xy)| place(v) == xy) {
                    fits.push(((swap, fx, fy), place(TARGET)));
                }
            }
        }
    }
    assert_eq!(fits.len(), 1, "{} orientations fit the anchors", fits.len());
    let (orient, (x, y)) = fits[0];
    if std::env::var_os("D6P2_VERBOSE").is_some() {
        eprintln!("orientation (swap, flip x, flip y) {orient:?}; side {s}");
        for (v, xy) in ANCHORS {
            eprintln!("light {v}: grid {:?}, frame {xy:?}", at(v));
        }
        eprintln!("light {TARGET}: grid {:?}", at(TARGET));
    }
    println!("{x},{y}");
}
