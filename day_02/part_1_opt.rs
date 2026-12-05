#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_02_part_1"
edition = "2024"
[profile.release]
opt-level = "z"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

// Natively this uses aoc.rs's std I/O; on wasm it has its own, below, so the
// whole run touches one 4 KiB page of memory and stops reading at the end of
// the first line.
#[cfg(not(target_os = "wasi"))]
#[path = "../aoc.rs"]
mod aoc;

// Position of each colour on the "roygbv" wheel, packed as 3-bit fields at
// bit (byte & 31): r at 18, o at 15, y at 25, g at 7, b at 2, v at 22.
// The fields don't overlap, so `rank` is one shift and one mask (wasm's
// i32.shr_u already takes the shift amount mod 32).
const RANKS: u32 = 0 << 18 | 1 << 15 | 2 << 25 | 3 << 7 | 4 << 2 | 5 << 22;

fn rank(b: u8) -> u32 {
    RANKS.wrapping_shr(b as u32) & 7
}

// Each step goes forward to the next colour, a full lap if already there,
// so the steps telescope: the total is the last position (counted from
// r at 0) plus 6 for every step whose colour is not after the previous
// one on the wheel.
struct Wheel {
    pos: u32,
    laps: u64,
}

impl Wheel {
    // Takes the next piece of the program; true once the program has ended.
    // The program is the first line: it stops at its '\n' (or the '\r' of a
    // "\r\n"); both sort below every colour letter.
    #[inline(always)]
    fn feed(&mut self, chunk: &[u8]) -> bool {
        // A chunk is under 4 KiB on wasm and the whole input (at most
        // 1 MiB) natively: its laps fit a u32.
        let mut pos = self.pos;
        let mut laps = 0;
        let mut done = false;
        for &b in chunk {
            if b < b'a' {
                done = true;
                break;
            }
            let next = rank(b);
            laps += (next <= pos) as u32;
            pos = next;
        }
        self.pos = pos;
        self.laps += laps as u64;
        done
    }

    fn total(&self) -> u64 {
        self.pos as u64 + 6 * self.laps
    }
}

#[cfg(not(target_os = "wasi"))]
fn main() {
    let mut w = Wheel { pos: 0, laps: 0 };
    w.feed(aoc::input());
    aoc::answer(w.total());
}

#[cfg(target_os = "wasi")]
mod wasi {
    use super::{Wheel, rank};
    use core::arch::wasm32::*;

    #[repr(C)]
    struct Iovec {
        buf: *const u8,
        len: usize,
    }

    #[link(wasm_import_module = "wasi_snapshot_preview1")]
    unsafe extern "C" {
        fn fd_read(fd: u32, iovs: *const Iovec, iovs_len: usize, nread: *mut usize) -> u16;
        fn fd_write(fd: u32, iovs: *const Iovec, iovs_len: usize, nwritten: *mut usize) -> u16;
    }

    // Bytes per read: the rest of State's page.
    const BUF: usize = 4096 - 36;

    // All mutable state, exactly one 4 KiB page (aligned to one, so it never
    // straddles two): on the board's runner each fresh page touched costs
    // about as much as two extra fd_reads. Nothing uses the shadow stack.
    #[repr(C, align(4096))]
    struct State {
        iov: Iovec,
        nio: usize,
        // The answer's digits: u64::MAX has 20, plus the newline.
        out: [u8; 23],
        // The colour before buf[0], right before it in memory, so `count`
        // can load every byte's predecessor from one address down.
        prev: u8,
        buf: [u8; BUF],
    }
    const _: () = assert!(size_of::<State>() == 4096);
    const _: () = assert!(core::mem::offset_of!(State, prev) + 1 == core::mem::offset_of!(State, buf));
    static mut ST: State =
        State { iov: Iovec { buf: core::ptr::null(), len: 0 }, nio: 0, out: [0; 23], prev: 0, buf: [0; BUF] };

    // One fd_read/fd_write of `len` bytes at `buf` on `fd`; returns how many
    // bytes it moved. Any error traps.
    #[inline(always)]
    fn syscall(
        f: unsafe extern "C" fn(u32, *const Iovec, usize, *mut usize) -> u16,
        fd: u32,
        buf: *const u8,
        len: usize,
    ) -> usize {
        // SAFETY: iov and nio are only used here, single-threaded, through
        // raw pointers; WASI writes nio on success, and an error traps.
        unsafe {
            let iov = &raw mut ST.iov;
            let nio = &raw mut ST.nio;
            iov.write(Iovec { buf, len });
            if f(fd, iov, 1, nio) != 0 {
                unreachable();
            }
            *nio
        }
    }

    fn answer(mut n: u64) {
        // SAFETY: out is only used here, through raw pointers, i in 0..=20.
        let out = unsafe { &raw mut ST.out }.cast::<u8>();
        let mut i = 20;
        unsafe {
            out.add(20).write(b'\n');
            loop {
                i -= 1;
                out.add(i).write(b'0' + (n % 10) as u8);
                n /= 10;
                if n == 0 {
                    break;
                }
            }
        }
        let mut p = unsafe { out.add(i) }.cast_const();
        let mut left = 21 - i;
        while left != 0 {
            let n = syscall(fd_write, 1, p, left);
            if n == 0 || n > left {
                unreachable();
            }
            // SAFETY: n <= left.
            p = unsafe { p.add(n) };
            left -= n;
        }
    }

    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo) -> ! {
        unreachable()
    }

    // Wheel positions of sixteen colours. (b + 1) / 2 has a different low
    // nibble for each colour (r 9, o 8, y 13, g 4, b 1, v 11): that nibble
    // picks the position from a 16-entry table.
    #[inline(always)]
    fn ranks(v: v128) -> v128 {
        let table = u8x16(0, 4, 0, 0, 3, 0, 0, 0, 1, 0, 0, 5, 0, 2, 0, 0);
        u8x16_swizzle(table, v128_and(u8x16_avgr(v, u8x16_splat(0)), u8x16_splat(15)))
    }

    // Feeds w the 32-byte blocks at the start of buf[..n] that hold only
    // colours (bytes from 'a' up), sixteen colours per compare; returns how
    // many bytes that was. ST.prev must hold a colour at w.pos.
    // SAFETY: buf is ST.buf and n <= BUF.
    #[target_feature(enable = "simd128")]
    unsafe fn count(w: &mut Wheel, buf: *const u8, n: usize) -> usize {
        // Per lane, the steps that went up the wheel (no lap): at most
        // BUF / 16 of them, which fits a u8.
        const _: () = assert!(BUF / 16 <= 255);
        let mut ups = u8x16_splat(0);
        let mut i = 0;
        while i + 32 <= n {
            // SAFETY: i + 32 <= n, and buf[i - 1] is ST.prev when i is 0.
            let load = |k: usize| unsafe { v128_load(buf.add(i + k).sub(1).cast()) };
            let (a, b) = (load(1), load(17));
            // Signed: bytes from 128 up end the fast path as well.
            if v128_any_true(i8x16_lt(i8x16_min(a, b), i8x16_splat(b'a' as i8))) {
                break;
            }
            ups = i8x16_sub(ups, i8x16_gt(ranks(a), ranks(load(0))));
            ups = i8x16_sub(ups, i8x16_gt(ranks(b), ranks(load(16))));
            i += 32;
        }
        if i != 0 {
            let s = u32x4_extadd_pairwise_u16x8(u16x8_extadd_pairwise_u8x16(ups));
            let s = u32x4_add(s, i32x4_shuffle::<2, 3, 0, 1>(s, s));
            let ups = u32x4_extract_lane::<0>(s) + u32x4_extract_lane::<1>(s);
            w.laps += (i as u32 - ups) as u64;
            // SAFETY: 0 < i <= n.
            w.pos = rank(unsafe { *buf.add(i - 1) });
        }
        i
    }

    // "roygbv": the colour at wheel position p is byte p.
    const COLOURS: u64 = u64::from_le_bytes(*b"roygbv\0\0");

    // simd128 is on here too, so `count` inlines and the wheel stays in
    // registers: handing it to a function built with other features would
    // put it on the shadow stack, a second page of memory.
    #[unsafe(no_mangle)]
    #[target_feature(enable = "simd128")]
    extern "C" fn _start() {
        let buf = unsafe { &raw mut ST.buf }.cast::<u8>();
        let mut w = Wheel { pos: 0, laps: 0 };
        // Only the first line counts, so reading stops at its end: an input
        // whose first read holds the whole line takes one fd_read, with no
        // second one to see the end of the input. A line with no '\n' ends
        // at the end of the input (a read of 0 bytes).
        loop {
            let n = syscall(fd_read, 0, buf, BUF);
            if n > BUF {
                unreachable();
            }
            if n == 0 {
                break;
            }
            // SAFETY: prev is only written here; buf[..n] was just written
            // by fd_read, and the slice dies before the next read.
            let rest = unsafe {
                (&raw mut ST.prev).write((COLOURS >> (8 * w.pos)) as u8);
                let i = count(&mut w, buf, n);
                core::slice::from_raw_parts(buf.add(i), n - i)
            };
            if w.feed(rest) {
                break;
            }
        }
        answer(w.total());
    }
}
