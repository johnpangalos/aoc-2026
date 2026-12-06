#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_04_part_1_ref"
edition = "2024"
---

fn solve(input: &str) -> usize {
    let mut total = 0;
    for line in input.lines() {
        let bytes = line.as_bytes();

        let mut min: usize = usize::MAX;
        'outer: for w in 1..=bytes.len() {
            let parts: Vec<&[u8]> = bytes.chunks(w).collect();
            let mut running: Option<Vec<u8>> = None;
            for part in parts {
                if running.is_none() {
                    running = Some(part.to_vec());
                    continue;
                }
                if let Some(r_val) = running.as_mut() {
                    for idx in 0..part.len() {
                        if part[idx] == r_val[idx] || part[idx] == b'?' && r_val[idx] != b'?' {
                            continue;
                        } else if part[idx] != b'?' && r_val[idx] == b'?' {
                            r_val[idx] = part[idx];
                        } else {
                            continue 'outer;
                        }
                    }
                }
            }
            if running.as_ref().unwrap().len() < min {
                min = running.unwrap().len();
            }
        }
        total += min;
    }

    total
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
        assert_eq!(solve(include_str!("example.txt")), 16);
    }
}
