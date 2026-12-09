#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_08_part_2_ref"
edition = "2024"
[dependencies]
---

// Part 2 (rule reconstructed, not official): the same string and input, but
// the password starts 10^14 letters further on, at letter start + 10^14.
// Far too long to build, so each letter is traced back to the seed.
//
// With a seed of L letters, step n appends letters L + T(n-1) + 1 ..=
// L + T(n), where T(n) = n(n+1)/2, and its kth letter (k = 1..=n) is
// letter 2n - k: the block is letters n..=2n-1, reversed. That letter is
// before the block, so a letter past the seed equals an earlier one, until
// it is in the seed. The step holding letter L + q is the least n with
// T(n) >= q; T(n) <= q iff (2n + 1)^2 <= 8q + 1, an exact integer root.
//
// Step n can only run if letters n..=2n-1 exist, 2n - 1 <= L + T(n-1).
// The string is only defined as far as every step up to there can run.
// For n >= 5 that holds for any L (2n - 1 <= T(n-1) once n^2 - 5n + 2 >=
// 0), so only steps 1 to 4 need checking: they fail for L = 0 (all four)
// and L = 1 (steps 2 and 3).

const SHIFT: u64 = 100_000_000_000_000;

fn parse(input: &str) -> (Vec<u8>, u64, u64) {
    let mut lines = input.lines().map(str::trim_ascii).filter(|l| !l.is_empty());
    let mut field = |name: &str| lines.next().unwrap().strip_prefix(name).unwrap().trim_ascii();
    let seed = field("Seed:").as_bytes().to_vec();
    let start: u64 = field("Password start:").parse().unwrap();
    let length: u64 = field("Password length:").parse().unwrap();
    assert!(lines.next().is_none(), "trailing lines");
    assert!(seed.iter().all(u8::is_ascii_lowercase), "seed not lowercase");
    assert!(start >= 1, "letters count from 1");
    (seed, start, length)
}

fn tri(n: u128) -> u128 {
    n * (n + 1) / 2
}

// The step that appends letter L + q (q >= 1): the least n with T(n) >= q.
fn step(q: u128) -> u128 {
    let n = ((8 * q + 1).isqrt() - 1) / 2;
    if tri(n) >= q { n } else { n + 1 }
}

// Whether letters 1..=last of the string grown from an L-letter seed exist.
fn defined(l: u128, last: u128) -> bool {
    if last <= l {
        return true;
    }
    (1..=step(last - l).min(4)).all(|n| 2 * n - 1 <= l + tri(n - 1))
}

// Letter p (1-based) of the string grown from `seed`; letters 1..=p must
// be defined.
fn letter(seed: &[u8], p: u128) -> u8 {
    let l = seed.len() as u128;
    let mut p = p;
    while p > l {
        let q = p - l;
        let n = step(q);
        let k = q - tri(n - 1);
        p = 2 * n - k;
    }
    seed[p as usize - 1]
}

// The `length` letters from letter `first`, or None where the string isn't
// defined that far. (As in part 1, the string must reach the password's
// end, letter first - 1 + length, even for an empty one.)
fn password(seed: &[u8], first: u128, length: u128) -> Option<Vec<u8>> {
    if !defined(seed.len() as u128, first - 1 + length) {
        return None;
    }
    Some((first..first + length).map(|p| letter(seed, p)).collect())
}

fn main() {
    let input = std::io::read_to_string(std::io::stdin()).unwrap();
    let (seed, start, length) = parse(&input);
    let first = start as u128 + SHIFT as u128;
    // Letter numbers stay within a u64 (part 1's `to` is a usize).
    assert!(first - 1 + length as u128 <= u64::MAX as u128, "past u64");
    let pw = password(&seed, first, length as u128).expect("past the string's end");
    println!("{}", String::from_utf8(pw).unwrap());
}

#[cfg(test)]
mod tests {
    use super::*;

    // The string built step by step to at least `len` letters, or as far
    // as it goes when a step can't run.
    fn build(seed: &[u8], len: usize) -> Vec<u8> {
        let mut s = seed.to_vec();
        let mut n = 1;
        while s.len() < len {
            if s.len() < 2 * n - 1 {
                break;
            }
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
        assert_eq!(password(b"abcde", 60, 8).unwrap(), b"dceacbed");
    }

    // Every letter of the first 400000 (and whether it exists), on random
    // seeds of 0 to 40 letters.
    #[test]
    fn matches_the_built_string() {
        let mut x = 0x2545_f491_4f6c_dd1d_u64;
        let mut rnd = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        const LEN: usize = 400_000;
        for len in (0..=12).chain([17, 26, 33, 40]) {
            for _ in 0..4 {
                let seed: Vec<u8> = (0..len).map(|_| b'a' + (rnd() % 26) as u8).collect();
                let s = build(&seed, LEN);
                for p in 1..=LEN {
                    let ok = defined(len as u128, p as u128);
                    assert_eq!(ok, p <= s.len(), "seed {seed:?}, letter {p}");
                    if ok {
                        assert_eq!(letter(&seed, p as u128), s[p - 1], "seed {seed:?}, letter {p}");
                    }
                }
            }
        }
    }

    // `step` at and around every T(n) boundary, small and huge.
    #[test]
    fn step_boundaries() {
        for n in (1..3000u128).chain([14_142_135, 14_142_136, 3_037_000_499, 3_037_000_500, 6_074_000_999, 6_074_001_000]) {
            for q in [tri(n - 1) + 1, tri(n - 1) + 2, tri(n) - 1, tri(n)] {
                if q > tri(n - 1) && q <= tri(n) {
                    assert_eq!(step(q), n, "q {q}");
                }
            }
        }
    }
}
