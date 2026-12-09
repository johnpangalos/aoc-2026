#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_08_part_2_ref"
edition = "2024"
[dependencies]
---

// Part 2 (reconstructed rule): the same string, the password now starting
// 10^14 letters further on. Far too long to build, so each letter is traced
// back to the seed.
//
// With a seed of L letters, step N appends letters L + T(N-1) + 1 ..=
// L + T(N), T(n) = n(n+1)/2: the kth of them (k = 1..=N) is letter
// 2N - k, as the block is letters N..=2N-1 reversed. So a letter past the
// seed is the same as an earlier one, until it is in the seed.

const SHIFT: u64 = 100_000_000_000_000;

fn parse(input: &str) -> (Vec<u8>, u64, u64) {
    let mut lines = input.lines().map(str::trim_ascii).filter(|l| !l.is_empty());
    let mut field = |name: &str| lines.next().unwrap().strip_prefix(name).unwrap().trim_ascii();
    let seed = field("Seed:").as_bytes().to_vec();
    let start = field("Password start:").parse().unwrap();
    let length = field("Password length:").parse().unwrap();
    assert!(lines.next().is_none());
    assert!(seed.iter().all(u8::is_ascii_lowercase));
    (seed, start, length)
}

fn tri(n: u128) -> u128 {
    n * (n + 1) / 2
}

// Letter p (1-based) of the string grown from `seed`.
fn letter(seed: &[u8], p: u64) -> u8 {
    let l = seed.len() as u128;
    let mut p = p as u128;
    assert!(p >= 1);
    while p > l {
        let q = p - l;
        // The step that appended letter p: the least n with T(n) >= q.
        // T(n) <= q iff (2n + 1)^2 <= 8q + 1.
        let n = ((8 * q + 1).isqrt() - 1) / 2;
        let n = if tri(n) == q { n } else { n + 1 };
        // Step n reads letters n..=2n-1 of the string before it.
        assert!(2 * n - 1 <= l + tri(n - 1));
        p = 2 * n - (q - tri(n - 1));
    }
    seed[p as usize - 1]
}

fn main() {
    let input = std::io::read_to_string(std::io::stdin()).unwrap();
    let (seed, start, length) = parse(&input);
    let first = start.checked_add(SHIFT).unwrap();
    let password: Vec<u8> = (0..length).map(|i| letter(&seed, first.checked_add(i).unwrap())).collect();
    println!("{}", String::from_utf8(password).unwrap());
}

#[cfg(test)]
mod tests {
    use super::*;

    // The string itself, built step by step to at least `len` letters.
    fn build(seed: &[u8], len: usize) -> Vec<u8> {
        let mut s = seed.to_vec();
        let mut n = 1;
        while s.len() < len {
            let block: Vec<u8> = s[n - 1..2 * n - 1].iter().rev().copied().collect();
            s.extend(block);
            n += 1;
        }
        s
    }

    #[test]
    fn example() {
        let s = build(b"abcde", 67);
        assert_eq!(&s[59..67], b"dceacbed");
        let got: Vec<u8> = (60..68).map(|p| letter(b"abcde", p)).collect();
        assert_eq!(got, b"dceacbed");
    }

    // Every letter of the first 300000, on random seeds of 2 to 40 letters.
    #[test]
    fn matches_the_built_string() {
        let mut x = 0x9e37_79b9_7f4a_7c15_u64;
        let mut rnd = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        for len in (2..=12).chain([17, 26, 40]) {
            for _ in 0..3 {
                let seed: Vec<u8> = (0..len).map(|_| b'a' + (rnd() % 26) as u8).collect();
                let s = build(&seed, 300_000);
                for (i, &c) in s.iter().enumerate() {
                    assert_eq!(letter(&seed, i as u64 + 1), c, "seed {seed:?}, letter {}", i + 1);
                }
            }
        }
    }

    // The triangular-number inversion at and around every T(n), up to
    // where 8q + 1 needs more than 64 bits.
    #[test]
    fn step_boundaries() {
        for n in [1u128, 2, 3, 1000, 14_142_135, 14_142_136, 3_037_000_499, 3_037_000_500, 6_074_000_999] {
            for q in [tri(n - 1) + 1, tri(n) - 1, tri(n)] {
                if q == 0 {
                    continue;
                }
                let m = ((8 * q + 1).isqrt() - 1) / 2;
                let m = if tri(m) == q { m } else { m + 1 };
                assert_eq!(m, n, "q {q}");
            }
        }
    }
}
