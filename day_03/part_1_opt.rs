#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_03_part_1"
edition = "2024"

# aoc::for_each_chunk instead of aoc::input (see aoc.rs).
[features]
default = ["chunked"]
chunked = []
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]

#[path = "../aoc.rs"]
mod aoc;

use core::mem::MaybeUninit;

// Bit 0 of every byte. The input holds only '.', '#' and line endings,
// and of those only '#' (0x23) has both bit 0 and bit 5 set ('.' is 0x2e,
// '\n' 0x0a, '\r' 0x0d), so `w & w >> 5 & ONES` marks exactly the '#'.
const ONES: u64 = 0x0101_0101_0101_0101;

// Input bytes the grid can hold: the leaderboard's 1 MiB cap.
const CAP: usize = 1 << 20;

// The input as one bit per byte (1 for '#'), bit i of word i / 64 for byte
// offset i, line endings included, so a cell's bit index is its byte
// offset and every row is `stride` bits after the one above. Words are
// built in a register and each is written once, in order, before anything
// reads it: a fresh page read before it is written costs an extra fault.
// Only words up to the input's length are written or read; the 1 MiB
// input then takes 2.5 KB here instead of 20 KB in a byte buffer.
//
// Page-aligned (so also a whole number of pages long), like Row: the linker
// may put these statics before aoc.rs's, whose chunk buffer must start
// on a page boundary to share a single page with its header.
#[repr(C, align(4096))]
struct Bits([MaybeUninit<u64>; CAP / 64 + 1]);

// The grid while it's built (`cur`, `len` stay in locals, not on a fresh
// page of their own), and once built (`finish`).
struct Grid<'a> {
    bits: &'a mut [MaybeUninit<u64>; CAP / 64 + 1],
    // Bits of the word being built, and the offset of the next byte.
    cur: u64,
    len: usize,
}

impl Grid<'_> {
    // Appends k <= 8 bytes' bits (bit j for byte j) at the end.
    fn push(&mut self, m: u64, k: usize) {
        let o = self.len & 63;
        self.cur |= m << o;
        self.len += k;
        if o + k >= 64 {
            // The word is full: store it, keep the bits that spill over.
            // `len - k` < CAP + 1 is checked by the caller, so the index
            // is in bounds.
            self.bits[(self.len - k) >> 6].write(self.cur);
            self.cur = if o + k > 64 { m >> (64 - o) } else { 0 };
        }
    }

    fn bytes(&mut self, chunk: &[u8]) {
        let mut rest = chunk;
        // Bytes one at a time until the offset is a multiple of 8, so the
        // 8-byte groups below never straddle a word.
        while self.len & 7 != 0 {
            let [b, tail @ ..] = rest else { return };
            self.push((*b & *b >> 5 & 1) as u64, 1);
            rest = tail;
        }
        while let [a, b, c, d, e, f, g, h, tail @ ..] = rest {
            let w = u64::from_le_bytes([*a, *b, *c, *d, *e, *f, *g, *h]);
            // Byte j's flag to bit j: the multiply gathers the eight
            // flags into the top byte without carries.
            let m = (w & w >> 5 & ONES).wrapping_mul(0x0102_0408_1020_4080) >> 56;
            self.push(m, 8);
            rest = tail;
        }
        for &b in rest {
            self.push((b & b >> 5 & 1) as u64, 1);
        }
    }

    // Stores the last, partial word; afterwards words 0..=(len - 1) / 64
    // are all written.
    fn finish(&mut self) {
        if self.len & 63 != 0 {
            self.bits[self.len >> 6].write(self.cur);
        }
    }

    // Bit i, for i < len.
    //
    // SAFETY: i < len, and finish has run.
    unsafe fn bit(&self, i: usize) -> u32 {
        // Byte i / 8 of the little-endian words holds bits i & !7.. of the
        // grid: a byte load and 32-bit shift are cheaper under wasm's
        // baseline compiler than a 64-bit word and shift.
        // SAFETY: i < len, so byte i / 8 lies in word i / 64, which is in
        // bounds and was written (MaybeUninit<u64> is 8 initialised bytes).
        unsafe { (*(self.bits.as_ptr() as *const u8).add(i >> 3) as u32) >> (i & 7) & 1 }
    }
}

// Counts the squares whose top corners are the '#' at offsets `xs` (in
// order) of one row. The grid is rectangular, so every row is `stride`
// bytes apart (line plus "\n" or "\r\n"): the corners below a pair
// (p, q), q - p apart, are q - p rows further down.
fn row_squares(g: &Grid<'_>, xs: &[usize], stride: usize) -> usize {
    let Some(&last) = xs.last() else { return 0 };
    // How far down a square may reach: the rows below, counted from the
    // row's last '#' so that every lookup below is in bounds. In a
    // rectangular grid that is exactly the rows below; for any other
    // input the answer may be wrong but nothing reads out of bounds.
    // last < len: xs holds offsets into the grid.
    let below = (g.len - 1 - last) / stride;
    let mut count = 0;
    for (a, &p) in xs.iter().enumerate() {
        let lim = p + below;
        for &q in &xs[a + 1..] {
            if q > lim {
                break;
            }
            let down = (q - p) * stride;
            // SAFETY: p < q <= last and q - p <= below, so
            // p + down < q + down <= last + below * stride <= len - 1.
            count += unsafe { g.bit(p + down) & g.bit(q + down) } as usize;
        }
    }
    count
}

// The grid's bits, and one row's '#' offsets. Statics rather than stack arrays:
// together they are bigger than the 1 MiB stack. Only the parts written
// are ever touched.
static mut BITS: Bits = Bits([MaybeUninit::uninit(); CAP / 64 + 1]);
#[repr(C, align(4096))]
struct Row([MaybeUninit<usize>; CAP + 2]);
static mut ROW: Row = Row([MaybeUninit::uninit(); CAP + 2]);

fn main() {
    // SAFETY: main runs once and these are its only uses, so these are the
    // only references to GRID and ROW.
    let (bits, row) = unsafe { (&mut (*&raw mut BITS).0, &mut (*&raw mut ROW).0) };
    let mut grid = Grid { bits, cur: 0, len: 0 };
    let g = &mut grid;
    // Byte offset just past the first '\n', once seen.
    let mut stride = 0;
    aoc::for_each_chunk(|chunk| {
        if stride == 0 {
            if let Some(i) = chunk.iter().position(|&b| b == b'\n') {
                stride = g.len + i + 1;
            }
        }
        // More than CAP bytes: trap rather than write past the grid.
        if g.len + chunk.len() > CAP {
            panic!("input too long");
        }
        g.bytes(chunk);
    });
    g.finish();
    let len = g.len;
    if stride == 0 {
        // One line, no '\n': no row below anything.
        stride = len + 1;
    }
    // Row by row: unpack its '#' into ROW, then count. A row is at most
    // stride <= len <= CAP bytes, so ROW always has room.
    let mut count = 0;
    let mut start = 0;
    while start < len {
        let end = (start + stride).min(len);
        let mut n = 0;
        let mut i = start;
        while i < end {
            // The 64 bits from i (fewer at the end), within this row.
            let k = (end - i).min(64);
            // SAFETY: i < end <= len; the word holding bit i + k - 1 is
            // also < len, so both words were written.
            let w = unsafe {
                let lo = g.bits.get_unchecked(i >> 6).assume_init() >> (i & 63);
                let hi = if i & 63 != 0 && (i & 63) + k > 64 {
                    g.bits.get_unchecked((i >> 6) + 1).assume_init() << (64 - (i & 63))
                } else {
                    0
                };
                lo | hi
            };
            let mut found = if k == 64 { w } else { w & ((1 << k) - 1) };
            // The first two '#' unconditionally (n only moves past real
            // ones; ROW has 2 spare entries for that): unpredictable loop
            // exits cost more than the stores.
            row[n].write(i + found.trailing_zeros() as usize);
            n += (found != 0) as usize;
            found &= found.wrapping_sub(1);
            row[n].write(i + found.trailing_zeros() as usize);
            n += (found != 0) as usize;
            found &= found.wrapping_sub(1);
            while found != 0 {
                row[n].write(i + found.trailing_zeros() as usize);
                n += 1;
                found &= found - 1;
            }
            i += k;
        }
        // SAFETY: row[..n] were all written just above.
        let xs = unsafe { &*(&raw const row[..n] as *const [usize]) };
        count += row_squares(g, xs, stride);
        start += stride;
    }
    aoc::answer(count as u64);
}

