#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
edition = "2024"
[dependencies]
itertools = "0.14"
rustc-hash = "2.1.1"
---

use itertools::Itertools;
use rustc_hash::FxHashSet;

fn solve(input: &str) -> usize {
    let points: Vec<_> = input
        .lines()
        .enumerate()
        .flat_map(|(y, line)| {
            line.match_indices('#')
                .map(move |(x, _)| (x as isize, y as isize))
        })
        .collect();

    let set: FxHashSet<_> = points.iter().copied().collect();

    points
        .iter()
        .tuple_combinations()
        .map(|(&(x1, y1), &(x2, y2))| {
            let delta_x = x1 - x2;
            let delta_y = y1 - y2;
            let mut sq = [
                (x1, y1),
                (x2, y2),
                (x2 + delta_y, y2 - delta_x),
                (x1 + delta_y, y1 - delta_x),
            ];
            sq.sort();
            sq
        })
        .filter(|sq| sq.iter().all(|p| set.contains(p)))
        .unique()
        .count()
}

fn main() {
    let input = std::io::read_to_string(std::io::stdin()).unwrap();
    println!("{}", solve(&input));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_1() {
        assert_eq!(solve(include_str!("example-p2-1.txt")), 1);
    }

    #[test]
    fn example_2() {
        assert_eq!(solve(include_str!("example-p2-2.txt")), 1);
    }

    #[test]
    fn example_3() {
        assert_eq!(solve(include_str!("example-p2-3.txt")), 1);
    }

    #[test]
    fn example_4() {
        assert_eq!(solve(include_str!("example-p2-4.txt")), 1);
    }

    #[test]
    fn example_5() {
        assert_eq!(solve(include_str!("example-p2-5.txt")), 6);
    }

    #[test]
    fn example_6() {
        assert_eq!(solve(include_str!("example-p2-6.txt")), 6);
    }

    #[test]
    fn example_7() {
        assert_eq!(solve(include_str!("example-p2-7.txt")), 5);
    }

    #[test]
    fn example_8() {
        assert_eq!(solve(include_str!("example-p2-8.txt")), 196);
    }
}
