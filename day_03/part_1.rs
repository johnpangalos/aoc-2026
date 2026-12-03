#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
edition = "2024"
[dependencies]
itertools = "0.14"
---

use itertools::Itertools;

fn solve(input: &str) -> usize {
    let map: Vec<Vec<usize>> = input
        .lines()
        .map(|l| l.match_indices('#').map(|(i, _)| i).collect())
        .collect();

    map.iter()
        .enumerate()
        .flat_map(|(y, row)| {
            row.iter()
                .tuple_combinations()
                .map(move |(&x, &next)| (x, next, y + next - x))
        })
        .filter(|&(x, next, r)| {
            map.get(r)
                .is_some_and(|n| n.contains(&x) && n.contains(&next))
        })
        .count()
}

fn main() {
    let input = std::io::read_to_string(std::io::stdin()).unwrap();
    println!("{}", solve(&input));
}

#[cfg(test)]
mod tests {
    use super::*;

    // Answer: 1
    #[test]
    fn example_1() {
        assert_eq!(solve(include_str!("example-1.txt")), 1);
    }

    #[test]
    fn example_2() {
        assert_eq!(solve(include_str!("example-2.txt")), 1);
    }

    #[test]
    fn example_3() {
        assert_eq!(solve(include_str!("example-3.txt")), 1);
    }

    #[test]
    fn example_4() {
        assert_eq!(solve(include_str!("example-4.txt")), 1);
    }

    // Answer: 1
    #[test]
    fn example_5() {
        assert_eq!(solve(include_str!("example-5.txt")), 2);
    }

    #[test]
    fn example_6() {
        assert_eq!(solve(include_str!("example-6.txt")), 2);
    }

    #[test]
    fn example_7() {
        assert_eq!(solve(include_str!("example-7.txt")), 2);
    }

    #[test]
    fn example_8() {
        assert_eq!(solve(include_str!("example-8.txt")), 2);
    }

    #[test]
    fn example_9() {
        assert_eq!(solve(include_str!("example-9.txt")), 5);
    }

    #[test]
    fn example_10() {
        assert_eq!(solve(include_str!("example-10.txt")), 30);
    }
}
