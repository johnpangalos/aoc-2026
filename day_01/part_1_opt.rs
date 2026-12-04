#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_01_part_1"
edition = "2024"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

#[path = "../aoc.rs"]
mod aoc;

// Product of the three most frequent numbers (one 3-digit number per line).
fn main() {
    // On the stack: a zeroed static measured slower under node (fresh pages).
    let mut counts = [0u32; 1000];
    let input = aoc::input();
    // Fast path: lines of exactly three digits and '\n', four lines per
    // SIMD step on wasm, then one line per u32 load.
    #[cfg(target_arch = "wasm32")]
    let mut i = simd::count(input, &mut counts);
    #[cfg(not(target_arch = "wasm32"))]
    let mut i = 0;
    while i + 4 <= input.len() {
        // SAFETY: i + 4 <= input.len(), and read_unaligned has no alignment need.
        let w = u32::from_le(unsafe { input.as_ptr().add(i).cast::<u32>().read_unaligned() });
        // Bytes 0x30..=0x3f with a '\n' on top, and each low nibble <= 9.
        if (w & 0xfff0_f0f0) != 0x0a30_3030
            || (w.wrapping_add(0x0006_0606) & 0x00f0_f0f0) != 0x0030_3030
        {
            break;
        }
        let d = w & 0x000f_0f0f;
        let n = (d & 0xf) * 100 + (d >> 8 & 0xf) * 10 + (d >> 16);
        counts[n as usize] += 1;
        i += 4;
    }
    // Anything else from there on: other widths, CRLF, no final '\n'.
    let mut n = 0;
    let mut digits = false;
    for &b in &input[i..] {
        match b {
            b'0'..=b'9' => {
                n = n * 10 + (b - b'0') as usize;
                digits = true;
            }
            b'\n' | b'\r' => {
                if digits {
                    counts[n] += 1;
                }
                n = 0;
                digits = false;
            }
            _ => panic!("not a digit: {b}"),
        }
    }
    if digits {
        counts[n] += 1;
    }

    // Keys pack (count, number) so one compare ranks by count, ties going to
    // the larger number; numbers that never appear have count 0.
    #[cfg(target_arch = "wasm32")]
    let cand = simd::top3_lanes(&counts);
    #[cfg(not(target_arch = "wasm32"))]
    let cand: [u32; 1000] = core::array::from_fn(|n| counts[n] << 10 | n as u32);

    // Keep the three highest candidates, highest first.
    let mut top = [0u32; 3];
    for &key in cand.iter() {
        let mut x = key;
        for t in top.iter_mut() {
            (*t, x) = ((*t).max(x), (*t).min(x));
        }
    }
    let seen = top.iter().filter(|&&key| key >> 10 != 0);
    aoc::answer(seen.map(|&key| (key & 1023) as u64).product());
}

#[cfg(target_arch = "wasm32")]
mod simd {
    use core::arch::wasm32::*;

    // Counts 16-byte blocks of four "ddd\n" lines; returns where it stopped.
    #[target_feature(enable = "simd128")]
    pub fn count(input: &[u8], counts: &mut [u32; 1000]) -> usize {
        let nl = u8x16(0, 0, 0, 0xda, 0, 0, 0, 0xda, 0, 0, 0, 0xda, 0, 0, 0, 0xda);
        let mut i = 0;
        while i + 16 <= input.len() {
            // SAFETY: i + 16 <= input.len(); v128_load has no alignment need.
            let v = unsafe { v128_load(input.as_ptr().add(i).cast()) };
            // Digits become 0..=9, each '\n' becomes 0xda and then 0.
            let e = v128_xor(u8x16_sub(v, u8x16_splat(b'0')), nl);
            if !u8x16_all_true(u8x16_lt(e, u8x16_splat(10))) {
                break;
            }
            // u16 lanes hold (a, b) and (c, 0) byte pairs.
            let lo = v128_and(e, u16x8_splat(0xff));
            let hi = u16x8_shr(e, 8);
            let n = i32x4_add(
                i32x4_dot_i16x8(lo, i16x8(100, 1, 100, 1, 100, 1, 100, 1)),
                i32x4_dot_i16x8(hi, i16x8(10, 0, 10, 0, 10, 0, 10, 0)),
            );
            // SAFETY: each n is 100a + 10b + c with digits <= 9, so below 1000.
            unsafe {
                *counts.get_unchecked_mut(u32x4_extract_lane::<0>(n) as usize) += 1;
                *counts.get_unchecked_mut(u32x4_extract_lane::<1>(n) as usize) += 1;
                *counts.get_unchecked_mut(u32x4_extract_lane::<2>(n) as usize) += 1;
                *counts.get_unchecked_mut(u32x4_extract_lane::<3>(n) as usize) += 1;
            }
            i += 16;
        }
        i
    }

    // Returns each lane's three highest keys: the overall top three are
    // among them. Branchless: a min/max insertion network per lane.
    #[target_feature(enable = "simd128")]
    pub fn top3_lanes(counts: &[u32; 1000]) -> [u32; 12] {
        let mut t = [u32x4_splat(0); 3];
        let mut idx = u32x4(0, 1, 2, 3);
        for c in counts.chunks_exact(4) {
            // SAFETY: c has exactly 4 u32s = 16 bytes; v128_load has no alignment need.
            let v = v128_or(u32x4_shl(unsafe { v128_load(c.as_ptr().cast()) }, 10), idx);
            idx = u32x4_add(idx, u32x4_splat(4));
            let x = u32x4_min(t[0], v);
            t[0] = u32x4_max(t[0], v);
            let y = u32x4_min(t[1], x);
            t[1] = u32x4_max(t[1], x);
            t[2] = u32x4_max(t[2], y);
        }
        // SAFETY: [v128; 3] and [u32; 12] have the same size, any bits are valid u32s.
        unsafe { core::mem::transmute(t) }
    }
}
