#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_01_part_1"
edition = "2024"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

#[path = "../aoc.rs"]
mod aoc;

// How often each number occurs. A static rather than a stack array: fresh
// wasm memory is already zero, so there is no memory.fill to run, its address
// is a constant the SIMD loop can add in, and it lands among the statics, near
// aoc.rs's state and the input (just before them in the current build; that
// order is the linker's choice), so the run touches no shadow stack page
// (a stack array there would add one).
static mut COUNTS: [u32; 1000] = [0; 1000];

// Product of the three most frequent numbers (one 3-digit number per line).
fn main() {
    // SAFETY: main runs once, and nothing else refers to COUNTS.
    let counts = unsafe { &mut *(&raw mut COUNTS) };
    let input = aoc::input();
    // Fast path: lines of exactly three digits and '\n', sixteen lines per
    // step on wasm, then one line at a time.
    #[cfg(target_arch = "wasm32")]
    let i = simd::count(input, counts);
    #[cfg(not(target_arch = "wasm32"))]
    let i = 0;
    let mut rest = &input[i..];
    while let [a @ b'0'..=b'9', b @ b'0'..=b'9', c @ b'0'..=b'9', b'\n', tail @ ..] = rest {
        counts[(*a - b'0') as usize * 100 + (*b - b'0') as usize * 10 + (*c - b'0') as usize] += 1;
        rest = tail;
    }
    // Anything else from there on: other widths, CRLF, no final '\n'.
    let mut n = 0;
    let mut digits = false;
    for &b in rest {
        match b {
            b'0'..=b'9' => {
                n = n * 10 + (b - b'0') as usize;
                digits = true;
            }
            // '\n', or the '\r' of a CRLF ending (its '\n' then sees no digits)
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

    #[cfg(target_arch = "wasm32")]
    aoc::answer(simd::top3_product(counts));
    #[cfg(not(target_arch = "wasm32"))]
    aoc::answer(top3_product(counts));
}

// Keys pack (count, number) so one compare ranks by count, ties going to the
// larger number; numbers that never appear have count 0. `top` holds the
// three highest keys, highest first.
#[cfg(not(target_arch = "wasm32"))]
fn top3_product(counts: &[u32; 1000]) -> u64 {
    let mut top = [0u32; 3];
    for (n, &c) in counts.iter().enumerate() {
        let mut x = c << 10 | n as u32;
        for t in top.iter_mut() {
            (*t, x) = ((*t).max(x), (*t).min(x));
        }
    }
    product(top)
}

// The product of the numbers in the top three keys that were seen. Inlined
// so the SIMD version keeps the keys in registers: a [u32; 3] passed between
// functions goes through the shadow stack, a fresh memory page.
#[inline(always)]
fn product(top: [u32; 3]) -> u64 {
    let seen = top.iter().filter(|&&key| key >> 10 != 0);
    seen.map(|&key| (key & 1023) as u64).product()
}

// The board runs Wasmtime (Cranelift, ahead of time), where each loop
// iteration also pays an interrupt check and reloads its vector constants
// from the stack, so the loops here do a lot per iteration.
#[cfg(target_arch = "wasm32")]
mod simd {
    use core::arch::wasm32::*;

    // Counts 64-byte blocks of sixteen "ddd\n" lines; returns where it
    // stopped (the first block that isn't sixteen such lines, or the tail).
    #[target_feature(enable = "simd128")]
    pub fn count(input: &[u8], counts: &mut [u32; 1000]) -> usize {
        // XOR maps a digit to 0..=9 (and nothing else there) and '\n' to 0
        // (and nothing else there), so a block is good when every byte is
        // below its `lim`.
        let key = u8x16(48, 48, 48, 10, 48, 48, 48, 10, 48, 48, 48, 10, 48, 48, 48, 10);
        let lim = u8x16(10, 10, 10, 1, 10, 10, 10, 1, 10, 10, 10, 1, 10, 10, 10, 1);
        let base = u32x4_splat(counts.as_mut_ptr().expose_provenance() as u32);
        let mut i = 0;
        while i + 64 <= input.len() {
            // SAFETY: i + 64 <= input.len(); v128_load has no alignment need.
            let load = |k: usize| unsafe { v128_load(input.as_ptr().add(i + 16 * k).cast()) };
            let e0 = v128_xor(load(0), key);
            let e1 = v128_xor(load(1), key);
            let e2 = v128_xor(load(2), key);
            let e3 = v128_xor(load(3), key);
            let m = u8x16_max(u8x16_max(e0, e1), u8x16_max(e2, e3));
            if !u8x16_all_true(u8x16_lt(m, lim)) {
                break;
            }
            // SAFETY: each address is COUNTS plus 4 * (a 3-digit number), in
            // bounds, and COUNTS is only reached through `counts` meanwhile.
            unsafe {
                bump(u32x4_add(base, offsets(e0)));
                bump(u32x4_add(base, offsets(e1)));
                bump(u32x4_add(base, offsets(e2)));
                bump(u32x4_add(base, offsets(e3)));
            }
            i += 64;
        }
        i
    }

    // Byte offsets 4 * (100a + 10b + c) of four checked lines, digits a, b,
    // c and a 0 for the '\n'. As u16 lanes a line is x = a + 256b, then c:
    // 400x - (-28712) * (x >> 8), i.e. 400x + 28712b, wraps to 400a + 40b
    // (102400b + 28712b = 131112b, which is 40b mod 65536), the c lane is
    // 4x - 0 = 4c, and the pairwise add sums the two.
    #[inline(always)]
    fn offsets(e: v128) -> v128 {
        let y = i16x8_sub(
            i16x8_mul(e, i16x8(400, 4, 400, 4, 400, 4, 400, 4)),
            i16x8_mul(u16x8_shr(e, 8), i16x8(-28712, 0, -28712, 0, -28712, 0, -28712, 0)),
        );
        u32x4_extadd_pairwise_u16x8(y)
    }

    // Adds one to the count at each of four addresses.
    // SAFETY: the caller passes addresses of entries of COUNTS, which
    // nothing else is using.
    #[inline(always)]
    unsafe fn bump(a: v128) {
        unsafe {
            *core::ptr::with_exposed_provenance_mut::<u32>(u32x4_extract_lane::<0>(a) as usize) += 1;
            *core::ptr::with_exposed_provenance_mut::<u32>(u32x4_extract_lane::<1>(a) as usize) += 1;
            *core::ptr::with_exposed_provenance_mut::<u32>(u32x4_extract_lane::<2>(a) as usize) += 1;
            *core::ptr::with_exposed_provenance_mut::<u32>(u32x4_extract_lane::<3>(a) as usize) += 1;
        }
    }

    // Keeps each lane's three highest keys in t, highest first: a branchless
    // min/max insertion network.
    #[inline(always)]
    fn insert(t: &mut [v128; 3], v: v128) {
        let x = u32x4_min(t[0], v);
        t[0] = u32x4_max(t[0], v);
        let y = u32x4_min(t[1], x);
        t[1] = u32x4_max(t[1], x);
        t[2] = u32x4_max(t[2], y);
    }

    // top3_product over keys built four at a time. Two independent sets of
    // lanes halve the dependency chain; ten vectors per iteration keep the
    // per-iteration costs down. The overall top three are among the lanes'
    // top threes: merge the sets, then fold lanes 2-3 into 0-1 and lane 1
    // into lane 0 (each lane's keys are distinct from the other's).
    #[target_feature(enable = "simd128")]
    pub fn top3_product(counts: &[u32; 1000]) -> u64 {
        let mut a = [u32x4_splat(0); 3];
        let mut b = [u32x4_splat(0); 3];
        let mut n = u32x4(0, 1, 2, 3);
        for c in counts.chunks_exact(40) {
            for k in 0..10 {
                // SAFETY: c has 40 u32s, so 4k..4k + 4 is in bounds.
                let v = unsafe { v128_load(c.as_ptr().add(4 * k).cast()) };
                let key = v128_or(u32x4_shl(v, 10), n);
                n = u32x4_add(n, u32x4_splat(4));
                if k % 2 == 0 {
                    insert(&mut a, key);
                } else {
                    insert(&mut b, key);
                }
            }
        }
        for v in b {
            insert(&mut a, v);
        }
        let s = a.map(|v| i32x4_shuffle::<2, 3, 0, 1>(v, v));
        for v in s {
            insert(&mut a, v);
        }
        let s = a.map(|v| i32x4_shuffle::<1, 0, 3, 2>(v, v));
        for v in s {
            insert(&mut a, v);
        }
        super::product(a.map(|v| u32x4_extract_lane::<0>(v)))
    }
}
