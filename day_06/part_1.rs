#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_06_part_1_ref"
edition = "2024"
[dependencies]
---

use std::collections::{HashMap, VecDeque};

fn bfs(adj: &HashMap<u32, Vec<u32>>, from: u32) -> HashMap<u32, u32> {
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
            if !adj.entry(a).or_default().contains(&b) {
                adj.get_mut(&a).unwrap().push(b);
                adj.entry(b).or_default().push(a);
            }
        }
    }
    // A square grid of side s: corners have degree 2. From one corner A,
    // its neighbouring corners are at distance s - 1; the middle is the
    // one light at distance s - 1 from both A and a neighbouring corner B.
    let corners: Vec<u32> = adj.iter().filter(|(_, n)| n.len() == 2).map(|(&v, _)| v).collect();
    assert_eq!(corners.len(), 4);
    let da = bfs(&adj, corners[0]);
    let side = (adj.len() as f64).sqrt() as u32;
    assert_eq!(side * side, adj.len() as u32);
    let b = *corners.iter().find(|c| da[c] == side - 1).unwrap();
    let db = bfs(&adj, b);
    let middle: Vec<u32> = adj.keys().copied().filter(|v| da[v] == side - 1 && db[v] == side - 1).collect();
    assert_eq!(middle.len(), 1);
    println!("{}", middle[0]);
}
