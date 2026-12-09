// Day 7's solver, shared by part_1_opt.rs and part_2_opt.rs (included
// after each defines TARGET, the location to print).
//
// Every statement is a linear equation; x and y have the same coefficients.
// The fast path keeps them as a weighted union-find: each location has a
// parent and its offset from it, and an "origin" node (id 0, at 0,0)
// stands for absolute positions. "at" and "from" join two groups. Each
// "between" (2Z = A + B) is a record over the current roots of its three
// groups, kept current as groups merge (each root lists the record slots
// that point at it; the smaller list moves on a merge), and evaluated
// again whenever one of its roots changes:
// - two of its roots the same: it joins the other two groups (A ~ B:
//   Z - A = (B - A) / 2; Z ~ A: B - Z = Z - A) and is done;
// - two records sharing two roots in the same roles give a relation between
//   their third ones (same Z and A: B' - B; same A and B: Z' - Z, halved),
//   which joins those.
// When the input is read, every record has met every other: if the
// target is in the origin's group, its offset is the answer. That holds for
// the real input. Offsets are fixed point (units of 1/2), i32.
//
// Anything else goes to the general path, which is exact: a line the fast
// parser doesn't take (a name over 6 letters, a big number, anything
// malformed), a full table, an offset out of range or finer than 1/2, or a
// target still floating at the end. It turns the union-find and the
// records into equations, adds the rest of the input parsed by the
// reference's rules, and solves them like the reference (echelon form over
// i128 rationals). It traps where the reference does: a bad line, a target
// that is missing, not determined or not at integer coordinates. An
// inconsistent system traps where the fast path sees it (otherwise the
// fast path may answer: the reference rejects such inputs anyway).

extern crate alloc;
use alloc::vec::Vec;

// ---- Fast tables (statics: zero memory, no data segment).

// Named locations (the origin is node 0).
const NCAP: usize = 1536;
// Name hash slots (u16 node ids, 0 empty).
const SLOTS: usize = 2048;
// "between" records.
const ECAP: usize = 2048;
// Stored offsets stay below this (units of 1/2); the fast parser takes up
// to 7 digits.
const LIM: i64 = 1 << 30;

// A name of 1 to 6 capitals as a key: 5 bits a letter (A = 1), the first
// letter lowest. The target's is a constant (TARGET itself never reaches
// the module's data).
const fn key_of(s: &[u8]) -> u32 {
    let mut k = 0;
    let mut i = s.len();
    while i > 0 {
        i -= 1;
        k = k << 5 | (s[i] & 31) as u32;
    }
    k
}
const TKEY: u32 = key_of(TARGET);
const _: () = assert!(!TARGET.is_empty() && TARGET.len() <= 6);

// The name with key k (and its length).
fn decode(mut k: u32) -> ([u8; 8], usize) {
    let mut s = [0u8; 8];
    let mut l = 0;
    while k != 0 {
        s[l] = b'A' - 1 + (k & 31) as u8;
        k >>= 5;
        l += 1;
    }
    (s, l)
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Node {
    key: u32,
    parent: u16,
    // A root's list of record slots: an element (record * 4 + slot) + 1,
    // 0 if empty. The list is a cycle through Rec::nx.
    head: u16,
    // Offset from the parent, in halves; a root keeps its list's length in x.
    x: i32,
    y: i32,
}

// A "between" record: 2 r[0] - r[1] - r[2] = k (halves), r[] the current
// roots of Z, A and B while it is live.
#[repr(C)]
#[derive(Clone, Copy)]
struct Rec {
    r: [u16; 3],
    dead: u16,
    // The next element in each slot's root list.
    nx: [u16; 3],
    // Worklist link: 0 if not queued, else the next queued record + 1
    // (0 + 1 at the bottom).
    q: u16,
    kx: i32,
    ky: i32,
}

#[repr(C, align(4096))]
struct Ids([u16; SLOTS]);
// The counters share the node table's first page: named nodes so far (ids
// 1..=n), records, the worklist's top + 1 (0: empty).
#[repr(C, align(4096))]
struct Nodes {
    n: usize,
    ne: usize,
    wl: usize,
    _pad: usize,
    nodes: [Node; NCAP],
}
#[repr(C, align(4096))]
struct Recs([Rec; ECAP]);

static mut IDS: Ids = Ids([0; SLOTS]);
static mut NODES: Nodes =
    Nodes { n: 0, ne: 0, wl: 0, _pad: 0, nodes: [Node { key: 0, parent: 0, head: 0, x: 0, y: 0 }; NCAP] };
static mut RECS: Recs = Recs([Rec { r: [0; 3], dead: 0, nx: [0; 3], q: 0, kx: 0, ky: 0 }; ECAP]);

// SAFETY (all three, callers): i in bounds.
#[inline(always)]
fn node(i: usize) -> *mut Node {
    unsafe { (&raw mut NODES.nodes).cast::<Node>().add(i) }
}

#[inline(always)]
fn slot(i: usize) -> *mut u16 {
    unsafe { (&raw mut IDS).cast::<u16>().add(i) }
}

#[inline(always)]
fn rec(i: usize) -> *mut Rec {
    unsafe { (&raw mut RECS).cast::<Rec>().add(i) }
}

#[inline(always)]
fn hash(k: u32) -> usize {
    (k.wrapping_mul(0x9e37_79b1) >> 21) as usize
}

#[inline(always)]
fn fits(x: i64, y: i64) -> bool {
    x.unsigned_abs() < LIM as u64 && y.unsigned_abs() < LIM as u64
}

#[inline(always)]
fn fits32(x: i64, y: i64) -> bool {
    x as i32 as i64 == x && y as i32 as i64 == y
}

// The general path's reason to take over; carries nothing.
struct Promote;

// The node named k (a key from `name`), 0 if none.
fn lookup(k: u32) -> usize {
    let mut h = hash(k);
    loop {
        let s = unsafe { *slot(h) } as usize;
        if s == 0 || unsafe { (*node(s)).key } == k {
            return s;
        }
        h = (h + 1) & (SLOTS - 1);
    }
}

// The node named k, created (as a root of its own) if new.
#[inline(always)]
fn intern(k: u32) -> Result<usize, Promote> {
    let mut h = hash(k);
    loop {
        let s = unsafe { *slot(h) } as usize;
        if s == 0 {
            let n = unsafe { NODES.n } + 1;
            if n == NCAP {
                return Err(Promote);
            }
            unsafe {
                NODES.n = n;
                *slot(h) = n as u16;
                *node(n) = Node { key: k, parent: n as u16, head: 0, x: 0, y: 0 };
            }
            return Ok(n);
        }
        if unsafe { (*node(s)).key } == k {
            return Ok(s);
        }
        h = (h + 1) & (SLOTS - 1);
    }
}

// v's root and v's offset from it (halves), compressing the path where the
// new offsets fit.
#[inline(always)]
fn find(v: usize) -> (usize, i64, i64) {
    let (mut r, mut x, mut y) = (v, 0i64, 0i64);
    loop {
        let nd = unsafe { *node(r) };
        if nd.parent as usize == r {
            break;
        }
        x += nd.x as i64;
        y += nd.y as i64;
        r = nd.parent as usize;
    }
    let (mut u, mut ux, mut uy) = (v, x, y);
    while u != r {
        let p = node(u);
        let nd = unsafe { *p };
        if fits(ux, uy) {
            unsafe {
                (*p).parent = r as u16;
                (*p).x = ux as i32;
                (*p).y = uy as i32;
            }
        }
        ux -= nd.x as i64;
        uy -= nd.y as i64;
        u = nd.parent as usize;
    }
    (r, x, y)
}

fn inconsistent() -> ! {
    panic!("inconsistent")
}

#[inline(always)]
fn push(e: usize) {
    unsafe {
        let r = rec(e);
        if (*r).q == 0 {
            (*r).q = NODES.wl as u16 + 1;
            NODES.wl = e + 1;
        }
    }
}

// Joins roots ru and rv, given ru - rv = (dx, dy) (or checks it if they are
// one root). The root with the shorter list goes under the other; its
// records are moved to the new root (dead ones dropped from the list) and
// queued.
fn join(ru: usize, rv: usize, dx: i64, dy: i64) -> Result<(), Promote> {
    if ru == rv {
        if dx != 0 || dy != 0 {
            inconsistent();
        }
        return Ok(());
    }
    let (cu, cv) = unsafe { ((*node(ru)).x, (*node(rv)).x) };
    let (ru, rv, dx, dy) = if cu > cv { (rv, ru, -dx, -dy) } else { (ru, rv, dx, dy) };
    if !fits(dx, dy) {
        return Err(Promote);
    }
    unsafe {
        let (u, v) = (node(ru), node(rv));
        let h = (*u).head as usize;
        (*u).parent = rv as u16;
        (*u).x = dx as i32;
        (*u).y = dy as i32;
        // Walk ru's cycle: live elements are relinked into a new cycle.
        if h != 0 {
            let start = h - 1;
            let (mut x, mut first, mut last, mut cnt) = (start, usize::MAX, usize::MAX, 0);
            loop {
                let (e, s) = (x >> 2, x & 3);
                let r = rec(e);
                let nxt = (*r).nx[s] as usize;
                if (*r).dead == 0 {
                    // The slot's coefficient: 2 Z - A - B.
                    let c = if s == 0 { 2 } else { -1 };
                    let kx = (*r).kx as i64 - c * dx;
                    let ky = (*r).ky as i64 - c * dy;
                    if !fits32(kx, ky) {
                        return Err(Promote);
                    }
                    (*r).r[s] = rv as u16;
                    (*r).kx = kx as i32;
                    (*r).ky = ky as i32;
                    if last == usize::MAX {
                        first = x;
                    } else {
                        (*rec(last >> 2)).nx[last & 3] = x as u16;
                    }
                    last = x;
                    cnt += 1;
                    push(e);
                }
                x = nxt;
                if x == start {
                    break;
                }
            }
            if cnt != 0 {
                let hv = (*v).head as usize;
                if hv == 0 {
                    (*rec(last >> 2)).nx[last & 3] = first as u16;
                    (*v).head = first as u16 + 1;
                } else {
                    // Splice the new cycle in after rv's head.
                    let hr = rec((hv - 1) >> 2);
                    (*rec(last >> 2)).nx[last & 3] = (*hr).nx[(hv - 1) & 3];
                    (*hr).nx[(hv - 1) & 3] = first as u16;
                }
            }
            (*v).x = cv.max(cu) + cnt;
        }
    }
    Ok(())
}

// Records u - v = (dx, dy).
#[inline(always)]
fn union(u: usize, v: usize, dx: i64, dy: i64) -> Result<(), Promote> {
    let (ru, ux, uy) = find(u);
    let (rv, vx, vy) = find(v);
    // ru - rv = d - (u - ru) + (v - rv)
    join(ru, rv, dx - ux + vx, dy - uy + vy)
}

// Adds element x (record * 4 + slot) to root r's list.
#[inline(always)]
unsafe fn enlist(r: usize, x: usize) {
    unsafe {
        let nd = node(r);
        let h = (*nd).head as usize;
        let re = rec(x >> 2);
        if h == 0 {
            (*re).nx[x & 3] = x as u16;
            (*nd).head = x as u16 + 1;
        } else {
            let hr = rec((h - 1) >> 2);
            (*re).nx[x & 3] = (*hr).nx[(h - 1) & 3];
            (*hr).nx[(h - 1) & 3] = x as u16;
        }
        (*nd).x += 1;
    }
}

// Record e (2Z = A + B, its nodes in r[]) over its roots, listed and
// queued.
#[inline(always)]
fn record(e: usize) -> Result<(), Promote> {
    let [z, a, b] = unsafe { (*rec(e)).r };
    let (rz, zx, zy) = find(z as usize);
    let (ra, ax, ay) = find(a as usize);
    let (rb, bx, by) = find(b as usize);
    let (kx, ky) = (ax + bx - 2 * zx, ay + by - 2 * zy);
    if !fits32(kx, ky) {
        return Err(Promote);
    }
    unsafe {
        *rec(e) = Rec { r: [rz as u16, ra as u16, rb as u16], dead: 0, nx: [0; 3], q: 0, kx: kx as i32, ky: ky as i32 };
        enlist(rz, 4 * e);
        enlist(ra, 4 * e + 1);
        enlist(rb, 4 * e + 2);
    }
    push(e);
    Ok(())
}

// Record e again: joins what it implies, alone or with a record that shares
// two of its roots in the same roles.
fn evaluate(e: usize) -> Result<(), Promote> {
    let r = rec(e);
    let Rec { r: [z, a, b], dead, kx, ky, .. } = unsafe { *r };
    if dead != 0 {
        return Ok(());
    }
    let (z, a, b) = (z as usize, a as usize, b as usize);
    let (kx, ky) = (kx as i64, ky as i64);
    // 2z - a - b = k
    if a == b || z == a || z == b {
        if a == b {
            if z == a {
                if kx != 0 || ky != 0 {
                    inconsistent();
                }
            } else {
                // 2z - 2a = k
                if (kx | ky) & 1 != 0 {
                    return Err(Promote);
                }
                join(z, a, kx >> 1, ky >> 1)?;
            }
        } else {
            // z - o = k, o the other one.
            join(if z == a { b } else { a }, z, -kx, -ky)?;
        }
        unsafe { (*r).dead = 1 };
        return Ok(());
    }
    // Keys: (z, a) and (z, b), "M", other b or a; (a, b), "P", other z.
    for j in 0..3 {
        let (u, v) = if j == 0 {
            (z, a)
        } else if j == 1 {
            (z, b)
        } else {
            (a, b)
        };
        let (cu, cv) = unsafe { ((*node(u)).x, (*node(v)).x) };
        let h = unsafe { (*node(if cu <= cv { u } else { v })).head } as usize;
        if h == 0 {
            continue;
        }
        let start = h - 1;
        let mut x = start;
        loop {
            let f = x >> 2;
            let rf = rec(f);
            let g = unsafe { *rf };
            x = g.nx[x & 3] as usize;
            if f != e && g.dead == 0 {
                let [fz, fa, fb] = g.r.map(|c| c as usize);
                let (dx, dy) = (kx - g.kx as i64, ky - g.ky as i64);
                if j < 2 {
                    if fz == z && (fa == v || fb == v) {
                        // z, v shared: -o + s = k, -o2 + s = k_f, so o2 - o = k - k_f.
                        let o = if j == 0 { b } else { a };
                        let o2 = if fa == v { fb } else { fa };
                        if o2 == o {
                            if dx != 0 || dy != 0 {
                                inconsistent();
                            }
                            unsafe { (*rf).dead = 1 };
                        } else {
                            join(o2, o, dx, dy)?;
                            push(e);
                            return Ok(());
                        }
                    }
                } else if (fa == a && fb == b) || (fa == b && fb == a) {
                    // a, b shared: 2z + s = k, 2fz + s = k_f, so z - fz = (k - k_f) / 2.
                    if fz == z {
                        if dx != 0 || dy != 0 {
                            inconsistent();
                        }
                        unsafe { (*rf).dead = 1 };
                    } else {
                        if (dx | dy) & 1 != 0 {
                            return Err(Promote);
                        }
                        join(z, fz, dx >> 1, dy >> 1)?;
                        push(e);
                        return Ok(());
                    }
                }
            }
            if x == start {
                break;
            }
        }
    }
    Ok(())
}

#[inline(always)]
fn determined(t: usize) -> bool {
    find(t).0 == find(0).0
}

// Evaluates queued records until none is left or t is placed.
#[inline(always)]
fn drain(t: usize) -> Result<(), Promote> {
    loop {
        let top = unsafe { NODES.wl };
        if top == 0 || determined(t) {
            return Ok(());
        }
        let e = top - 1;
        unsafe {
            let r = rec(e);
            NODES.wl = (*r).q as usize - 1;
            (*r).q = 0;
        }
        evaluate(e)?;
    }
}

// The records, once the input is read: built over the final roots, then
// evaluated until the target is placed or nothing changes.
fn records(t: usize) -> Result<(), Promote> {
    for e in 0..unsafe { NODES.ne } {
        record(e)?;
    }
    drain(t)
}

// ---- The fast parser. Every line handed to it ends in '\n', and at least
// 8 readable bytes follow `p` wherever it reads: word compares may run past
// the line's end, but none of the words holds a '\n', so they can't match
// there.

#[inline(always)]
unsafe fn rd4(p: *const u8) -> u32 {
    unsafe { p.cast::<u32>().read_unaligned() }
}

#[inline(always)]
unsafe fn rd8(p: *const u8) -> u64 {
    unsafe { p.cast::<u64>().read_unaligned() }
}

const ONES: u64 = 0x0101_0101_0101_0101;
const HIGH: u64 = ONES * 0x80;

// How many bytes of a word, in memory order, have the high bit set in m
// before the first that hasn't.
#[inline(always)]
fn run(m: u64) -> usize {
    (!m & HIGH).trailing_zeros() as usize / 8
}

// The name at p, 1 to 6 capitals: its key and the byte after it. Eight
// bytes at once: a byte is a capital iff b + 0x3f reaches 0x80, b + 0x25
// doesn't, and b itself is below 0x80. (A carry out of a byte that is no
// capital only reaches bytes after the run.)
#[inline(always)]
unsafe fn name(p: *const u8) -> Option<(u32, *const u8)> {
    let v = unsafe { rd8(p) };
    let n = run(v.wrapping_add(ONES * 0x3f) & !v.wrapping_add(ONES * 0x25) & !v & HIGH);
    if n == 0 || n > 6 {
        return None;
    }
    // The letters' low 5 bits, packed: 8-bit lanes to 5, pairwise.
    let w = v & ((1u64 << (8 * n)) - 1) & (ONES * 0x1f);
    let w = (w & 0x00ff_00ff_00ff_00ff) | (w >> 8 & 0x00ff_00ff_00ff_00ff) << 5;
    let w = (w & 0x0000_ffff_0000_ffff) | (w >> 16 & 0x0000_ffff_0000_ffff) << 10;
    let k = (w & 0xffff_ffff) | (w >> 32) << 20;
    Some((k as u32, unsafe { p.add(n) }))
}

// 1 to 7 digits at p: the value and the byte after them. Eight bytes at
// once: xor '0' leaves digits as 0..=9, and d < 10 iff neither d nor d +
// 0x76 has the high bit. The digits are moved to the top (the zeros below
// act as leading zeros) and combined pairwise.
#[inline(always)]
unsafe fn digits(p: *const u8) -> Option<(i64, *const u8)> {
    let d = unsafe { rd8(p) } ^ (ONES * 0x30);
    let n = run(!(d.wrapping_add(ONES * 0x76) | d) & HIGH);
    if n == 0 || n > 7 {
        return None;
    }
    let x = d << (64 - 8 * n);
    let x = (x & 0x0f0f_0f0f_0f0f_0f0f).wrapping_mul(2561) >> 8;
    let x = (x & 0x00ff_00ff_00ff_00ff).wrapping_mul(6_553_601) >> 16;
    let x = (x & 0x0000_ffff_0000_ffff).wrapping_mul(42_949_672_960_001) >> 32;
    Some((x as i64, unsafe { p.add(n) }))
}

// '-'? digits (with `signed`: '+' or '-' then digits), in halves.
#[inline(always)]
unsafe fn number(p: *const u8, signed: bool) -> Option<(i64, *const u8)> {
    let c = unsafe { *p };
    let neg = c == b'-';
    let skip = neg || (signed && c == b'+');
    if signed && !skip {
        return None;
    }
    let (v, q) = unsafe { digits(p.add(skip as usize)) }?;
    Some((if neg { -2 * v } else { 2 * v }, q))
}

// The end of a line: '\n' or "\r\n"; the next line's start.
#[inline(always)]
unsafe fn eol(p: *const u8) -> Option<*const u8> {
    match unsafe { *p } {
        b'\n' => Some(unsafe { p.add(1) }),
        b'\r' if unsafe { *p.add(1) } == b'\n' => Some(unsafe { p.add(2) }),
        _ => None,
    }
}

enum Stmt {
    At(u32, i64, i64),
    From(u32, i64, i64, u32),
    Between(u32, u32, u32),
    Empty,
}

#[inline(always)]
unsafe fn parse(p: *const u8) -> Option<(Stmt, *const u8)> {
    unsafe {
        if let Some(q) = eol(p) {
            return Some((Stmt::Empty, q));
        }
        let (n, p) = name(p)?;
        if rd4(p) != u32::from_le_bytes(*b" is ") {
            return None;
        }
        let p = p.add(4);
        match *p {
            b'a' => {
                if rd4(p) & 0xff_ffff != u32::from_le_bytes(*b"at \0") {
                    return None;
                }
                let (x, p) = number(p.add(3), false)?;
                if *p != b',' {
                    return None;
                }
                let (y, p) = number(p.add(1), false)?;
                Some((Stmt::At(n, x, y), eol(p)?))
            }
            b'b' => {
                if rd8(p) != u64::from_le_bytes(*b"between ") {
                    return None;
                }
                let (a, p) = name(p.add(8))?;
                if rd4(p) != u32::from_le_bytes(*b" and") || *p.add(4) != b' ' {
                    return None;
                }
                let (b, p) = name(p.add(5))?;
                Some((Stmt::Between(n, a, b), eol(p)?))
            }
            _ => {
                let (x, p) = number(p, true)?;
                if *p != b',' {
                    return None;
                }
                let (y, p) = number(p.add(1), true)?;
                if rd4(p) != u32::from_le_bytes(*b" fro") || p.add(4).cast::<u16>().read_unaligned() != u16::from_le_bytes(*b"m ") {
                    return None;
                }
                let (m, p) = name(p.add(6))?;
                Some((Stmt::From(n, x, y, m), eol(p)?))
            }
        }
    }
}

// Applies one parsed statement to the fast tables. A "between" is only
// stored (its nodes in r[]) until the input is read.
#[inline(always)]
fn apply(s: Stmt) -> Result<(), Promote> {
    match s {
        Stmt::At(n, x, y) => union(intern(n)?, 0, x, y),
        Stmt::From(n, x, y, m) => {
            let n = intern(n)?;
            union(n, intern(m)?, x, y)
        }
        Stmt::Between(z, a, b) => {
            let (z, a, b) = (intern(z)?, intern(a)?, intern(b)?);
            let e = unsafe { NODES.ne };
            if e == ECAP {
                return Err(Promote);
            }
            unsafe {
                NODES.ne = e + 1;
                (*rec(e)).r = [z as u16, a as u16, b as u16];
            }
            Ok(())
        }
        Stmt::Empty => Ok(()),
    }
}

// ---- The whole solve. `read` fills up to len bytes at p and returns how
// many (0 at the end). buf has room for cap + 16 bytes.

unsafe fn solve(buf: *mut u8, cap: usize, mut read: impl FnMut(*mut u8, usize) -> usize) -> (i128, i128) {
    let mut len = 0;
    loop {
        let n = read(unsafe { buf.add(len) }, cap - len);
        if n > cap - len {
            panic!("read overrun");
        }
        len += n;
        if n == 0 {
            if len == 0 {
                break;
            }
            // The last line, without its '\n'.
            unsafe { *buf.add(len) = b'\n' };
            len += 1;
        }
        let mut end = len;
        while end > 0 && unsafe { *buf.add(end - 1) } != b'\n' {
            end -= 1;
        }
        if end == 0 && len == cap {
            return general(unsafe { core::slice::from_raw_parts(buf, len) }, read);
        }
        let mut p = buf.cast_const();
        let stop = unsafe { buf.add(end) }.cast_const();
        while p < stop {
            match unsafe { parse(p) }.ok_or(Promote).and_then(|(s, q)| apply(s).map(|_| q)) {
                Ok(q) => p = q,
                Err(Promote) => {
                    let from = unsafe { p.offset_from(buf) } as usize;
                    return general(unsafe { core::slice::from_raw_parts(p, len - from) }, read);
                }
            }
        }
        unsafe { core::ptr::copy(buf.add(end), buf, len - end) };
        len -= end;
        if n == 0 {
            break;
        }
    }
    let t = lookup(TKEY);
    if t == 0 {
        panic!("no target");
    }
    if !determined(t) && (records(t).is_err() || !determined(t)) {
        return general(&[], read);
    }
    let (_, tx, ty) = find(t);
    let (_, ox, oy) = find(0);
    let (x, y) = (tx - ox, ty - oy);
    if (x | y) & 1 != 0 {
        panic!("target not at integer coordinates");
    }
    ((x >> 1) as i128, (y >> 1) as i128)
}

// ---- The general path.

fn gcd(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.abs()
}

// A rational in lowest terms, den > 0; overflow panics (traps).
#[derive(Clone, Copy, PartialEq, Eq)]
struct Q {
    num: i128,
    den: i128,
}

const ZERO: Q = Q { num: 0, den: 1 };

impl Q {
    fn new(num: i128, den: i128) -> Q {
        assert!(den != 0);
        let g = gcd(num, den);
        let (num, den) = (num / g, den / g);
        if den < 0 { Q { num: num.checked_neg().unwrap(), den: -den } } else { Q { num, den } }
    }
    fn int(n: i128) -> Q {
        Q { num: n, den: 1 }
    }
    fn add(self, o: Q) -> Q {
        let g = gcd(self.den, o.den);
        let (a, b) = (self.den / g, o.den / g);
        let n = self.num.checked_mul(b).unwrap().checked_add(o.num.checked_mul(a).unwrap()).unwrap();
        Q::new(n, self.den.checked_mul(b).unwrap())
    }
    fn mul(self, o: Q) -> Q {
        let g1 = gcd(self.num, o.den).max(1);
        let g2 = gcd(o.num, self.den).max(1);
        Q::new((self.num / g1).checked_mul(o.num / g2).unwrap(), (self.den / g2).checked_mul(o.den / g1).unwrap())
    }
    fn sub(self, o: Q) -> Q {
        self.add(Q { num: o.num.checked_neg().unwrap(), den: o.den })
    }
    fn div(self, o: Q) -> Q {
        assert!(o.num != 0);
        self.mul(Q::new(o.den, o.num))
    }
}

// Sparse coefficients sorted by variable (no zeros), right-hand sides.
#[derive(Clone)]
struct Row {
    coef: Vec<(usize, Q)>,
    rhs: [Q; 2],
}

impl Row {
    fn new(terms: &[(usize, i128)], rhs: [Q; 2]) -> Row {
        let mut coef: Vec<(usize, Q)> = Vec::new();
        for &(v, c) in terms {
            match coef.iter_mut().find(|e| e.0 == v) {
                Some(e) => e.1 = e.1.add(Q::int(c)),
                None => coef.push((v, Q::int(c))),
            }
        }
        coef.retain(|e| e.1 != ZERO);
        coef.sort_unstable_by_key(|e| e.0);
        Row { coef, rhs }
    }

    // self - c * other
    fn sub_scaled(&self, c: Q, other: &Row) -> Row {
        let (a, b) = (&self.coef, &other.coef);
        let mut coef = Vec::with_capacity(a.len() + b.len());
        let (mut i, mut j) = (0, 0);
        while i < a.len() || j < b.len() {
            let x = if j == b.len() || (i < a.len() && a[i].0 < b[j].0) {
                i += 1;
                a[i - 1]
            } else if i == a.len() || b[j].0 < a[i].0 {
                j += 1;
                (b[j - 1].0, ZERO.sub(c.mul(b[j - 1].1)))
            } else {
                i += 1;
                j += 1;
                (a[i - 1].0, a[i - 1].1.sub(c.mul(b[j - 1].1)))
            };
            if x.1 != ZERO {
                coef.push(x);
            }
        }
        Row { coef, rhs: [0, 1].map(|k| self.rhs[k].sub(c.mul(other.rhs[k]))) }
    }
}

// Names to ids (in order of first sight), any length.
struct Names {
    text: Vec<u8>,
    spans: Vec<(usize, usize)>,
    // id + 1 per slot, 0 empty; at most half full.
    table: Vec<usize>,
}

fn fnv(s: &[u8]) -> usize {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &c in s {
        h = (h ^ c as u64).wrapping_mul(0x100_0000_01b3);
    }
    (h ^ h >> 29) as usize
}

impl Names {
    fn slot(&self, s: &[u8]) -> usize {
        let mask = self.table.len() - 1;
        let mut h = fnv(s) & mask;
        loop {
            let id = self.table[h];
            if id == 0 || {
                let (a, b) = self.spans[id - 1];
                &self.text[a..b] == s
            } {
                return h;
            }
            h = (h + 1) & mask;
        }
    }
    fn get(&self, s: &[u8]) -> Option<usize> {
        let id = self.table[self.slot(s)];
        if id == 0 { None } else { Some(id - 1) }
    }
    fn id(&mut self, s: &[u8]) -> usize {
        let h = self.slot(s);
        if self.table[h] != 0 {
            return self.table[h] - 1;
        }
        self.text.extend_from_slice(s);
        self.spans.push((self.text.len() - s.len(), self.text.len()));
        let id = self.spans.len();
        self.table[h] = id;
        if 2 * id > self.table.len() {
            let mut t = Vec::new();
            t.resize(self.table.len() * 2, 0);
            self.table = t;
            for i in 0..id {
                let (a, b) = self.spans[i];
                let h = self.slot(&self.text[a..b]);
                self.table[h] = i + 1;
            }
        }
        id - 1
    }
}

// Byte-string helpers for the general parser. Words are passed as
// little-endian integers (n bytes), so they compile to immediates, not data.
fn has(s: &[u8], i: usize, w: u64, n: usize) -> bool {
    s.len() >= i + n && (0..n).all(|k| s[i + k] == (w >> (8 * k)) as u8)
}

// s split around the first occurrence of the word.
fn split(s: &[u8], w: u64, n: usize) -> Option<(&[u8], &[u8])> {
    let i = (0..s.len()).find(|&i| has(s, i, w, n))?;
    Some((&s[..i], &s[i + n..]))
}

fn strip(s: &[u8], w: u64, n: usize) -> Option<&[u8]> {
    if has(s, 0, w, n) { Some(&s[n..]) } else { None }
}

const fn word(s: &[u8]) -> u64 {
    let mut w = 0;
    let mut k = s.len();
    while k > 0 {
        k -= 1;
        w = w << 8 | s[k] as u64;
    }
    w
}

fn gname(s: &[u8]) -> &[u8] {
    assert!(!s.is_empty() && s.iter().all(|b| b.is_ascii_uppercase()), "bad name");
    s
}

// "-"? digits, or with `signed` "+" or "-" then digits; must fit an i64.
fn gnum(s: &[u8], signed: bool) -> i128 {
    let neg = s.first() == Some(&b'-');
    let skip = neg || (signed && s.first() == Some(&b'+'));
    assert!(skip || !signed, "no sign");
    let digits = &s[skip as usize..];
    assert!(!digits.is_empty() && digits.iter().all(|b| b.is_ascii_digit()), "bad number");
    let mut v: i128 = 0;
    for &d in digits {
        v = v * 10 + (d - b'0') as i128;
        assert!(v <= i64::MAX as i128 + 1, "number out of range");
    }
    let v = if neg { -v } else { v };
    assert!(v <= i64::MAX as i128, "number out of range");
    v
}

// The fast tables as equations, then `text` and the rest of the input as
// the reference reads them; solved like the reference.
#[inline(never)]
fn general(text: &[u8], mut read: impl FnMut(*mut u8, usize) -> usize) -> (i128, i128) {
    let mut names = Names { text: Vec::new(), spans: Vec::new(), table: Vec::new() };
    names.table.resize(16, 0);
    // The origin: a name no line can give.
    names.id(&[]);
    let n = unsafe { NODES.n };
    for i in 1..=n {
        let (s, l) = decode(unsafe { (*node(i)).key });
        names.id(&s[..l]);
    }
    let mut rows: Vec<Row> = Vec::new();
    rows.push(Row::new(&[(0, 1)], [ZERO; 2]));
    // Every node's edge to its parent (the origin's too: it needn't be a root).
    for i in 0..=n {
        let nd = unsafe { *node(i) };
        let p = nd.parent as usize;
        if p != i {
            rows.push(Row::new(&[(i, 1), (p, -1)], [Q::new(nd.x as i128, 2), Q::new(nd.y as i128, 2)]));
        }
    }
    for e in 0..unsafe { NODES.ne } {
        let Rec { r: [z, a, b], dead, kx, ky, .. } = unsafe { *rec(e) };
        if dead == 0 {
            let rhs = [Q::new(kx as i128, 2), Q::new(ky as i128, 2)];
            rows.push(Row::new(&[(z as usize, 2), (a as usize, -1), (b as usize, -1)], rhs));
        }
    }

    let mut all: Vec<u8> = text.to_vec();
    loop {
        all.reserve(1 << 16);
        let room = all.capacity() - all.len();
        // SAFETY: the spare capacity is writable; read reports what it filled.
        let got = read(unsafe { all.as_mut_ptr().add(all.len()) }, room);
        assert!(got <= room);
        if got == 0 {
            break;
        }
        unsafe { all.set_len(all.len() + got) };
    }
    // As the reference: lines split at '\n', one '\r' stripped, empty ones
    // skipped. (It also rejects input that isn't UTF-8; no line with a
    // non-ASCII byte parses anyway.)
    for line in all.split(|&c| c == b'\n') {
        let line = if line.last() == Some(&b'\r') { &line[..line.len() - 1] } else { line };
        if line.is_empty() {
            continue;
        }
        let (nm, rest) = split(line, word(b" is "), 4).expect("bad line");
        let (terms, rhs): ([(&[u8], i128); 3], [i128; 2]);
        if let Some(r) = strip(rest, word(b"at "), 3) {
            let (x, y) = split(r, b',' as u64, 1).expect("bad line");
            terms = [(gname(nm), 1), (&[], 0), (&[], 0)];
            rhs = [gnum(x, false), gnum(y, false)];
        } else if let Some(r) = strip(rest, word(b"between "), 8) {
            let (a, b) = split(r, word(b" and "), 5).expect("bad line");
            terms = [(gname(nm), 2), (gname(a), -1), (gname(b), -1)];
            rhs = [0, 0];
        } else {
            let (d, m) = split(rest, word(b" from "), 6).expect("bad line");
            let (dx, dy) = split(d, b',' as u64, 1).expect("bad line");
            terms = [(gname(nm), 1), (gname(m), -1), (&[], 0)];
            rhs = [gnum(dx, true), gnum(dy, true)];
        }
        // Padding terms name the origin with coefficient 0 (dropped).
        let ts = terms.map(|(s, c)| (names.id(s), c));
        rows.push(Row::new(&ts, rhs.map(Q::int)));
    }

    // Echelon form, keyed by each row's lowest variable (as the reference).
    let nv = names.spans.len();
    let mut piv: Vec<Option<Row>> = Vec::new();
    piv.resize(nv, None);
    for mut row in rows {
        loop {
            let Some(&(v, c)) = row.coef.first() else {
                assert!(row.rhs == [ZERO, ZERO], "inconsistent");
                break;
            };
            match &piv[v] {
                Some(p) => row = row.sub_scaled(c, p),
                None => {
                    let inv = Q::int(1).div(c);
                    row.coef.iter_mut().for_each(|e| e.1 = e.1.mul(inv));
                    row.rhs = row.rhs.map(|x| x.mul(inv));
                    piv[v] = Some(row);
                    break;
                }
            }
        }
    }
    let (tn, tl) = decode(TKEY);
    let t = names.get(&tn[..tl]).expect("no target");
    assert!(piv[t].is_some(), "target not determined");
    let mut done = Vec::new();
    done.resize(nv, false);
    let mut stack = Vec::new();
    stack.push(t);
    while let Some(&v) = stack.last() {
        let row = piv[v].as_ref().unwrap();
        let len = stack.len();
        stack.extend(row.coef[1..].iter().map(|e| e.0).filter(|&q| piv[q].is_some() && !done[q]));
        if stack.len() > len {
            continue;
        }
        stack.pop();
        if done[v] {
            continue;
        }
        let mut row = row.clone();
        let deps: Vec<(usize, Q)> = row.coef[1..].iter().copied().filter(|e| piv[e.0].is_some()).collect();
        for (q, c) in deps {
            row = row.sub_scaled(c, piv[q].as_ref().unwrap());
        }
        piv[v] = Some(row);
        done[v] = true;
    }
    let row = piv[t].as_ref().unwrap();
    assert!(row.coef.len() == 1, "target not determined");
    let [x, y] = row.rhs;
    assert!(x.den == 1 && y.den == 1, "target not at integer coordinates");
    (x.num, y.num)
}

// ---- I/O.

#[cfg(not(target_os = "wasi"))]
fn main() {
    use std::io::Read;
    let mut input = Vec::new();
    std::io::stdin().read_to_end(&mut input).unwrap();
    // Reads of uneven sizes, so lines get split between them.
    const SIZES: [usize; 8] = [4000, 1, 7, 100, 64, 63, 65, 3000];
    const CAP: usize = 4096 - 64;
    let mut buf = vec![0u8; CAP + 16];
    let (mut pos, mut k) = (0, 0);
    let (x, y) = unsafe {
        solve(buf.as_mut_ptr(), CAP, |p, len| {
            let n = len.min(SIZES[k % SIZES.len()]).min(input.len() - pos);
            k += 1;
            core::ptr::copy_nonoverlapping(input[pos..].as_ptr(), p, n);
            pos += n;
            n
        })
    };
    println!("{x},{y}");
}

#[cfg(target_os = "wasi")]
mod wasi {
    use super::solve;
    use core::arch::wasm32::*;
    use core::ffi::c_void;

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

    unsafe extern "C" {
        // Set by wasm-ld: the end of the statics (and the stack below them).
        static __heap_base: u8;
    }

    const OUT: usize = 96;
    const BUF: usize = 4096 - 16 - OUT;

    // The I/O state in one page: iovec, the answer's text, the read buffer
    // (16 bytes of it slack past what fd_read fills).
    #[repr(C, align(4096))]
    struct State {
        iov: Iovec,
        nio: usize,
        _pad: usize,
        out: [u8; OUT],
        buf: [u8; BUF],
    }
    const _: () = assert!(core::mem::size_of::<State>() == 4096);
    static mut ST: State =
        State { iov: Iovec { buf: core::ptr::null(), len: 0 }, nio: 0, _pad: 0, out: [0; OUT], buf: [0; BUF] };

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

    // The general path's heap: a bump allocator from __heap_base, growing
    // memory as needed. Nothing is freed (the last block grows in place).
    struct Bump;
    static mut NEXT: usize = 0;

    unsafe impl core::alloc::GlobalAlloc for Bump {
        unsafe fn alloc(&self, l: core::alloc::Layout) -> *mut u8 {
            unsafe {
                if NEXT == 0 {
                    NEXT = (&raw const __heap_base).expose_provenance();
                }
                let p = (NEXT + l.align() - 1) & !(l.align() - 1);
                let end = p + l.size();
                let have = memory_size(0) << 16;
                if end > have && memory_grow(0, (end - have).div_ceil(1 << 16).max(have >> 17)) == usize::MAX {
                    return core::ptr::null_mut();
                }
                NEXT = end;
                core::ptr::with_exposed_provenance_mut(p)
            }
        }
        unsafe fn dealloc(&self, _: *mut u8, _: core::alloc::Layout) {}
        unsafe fn realloc(&self, p: *mut u8, l: core::alloc::Layout, size: usize) -> *mut u8 {
            unsafe {
                if p.expose_provenance() + l.size() == NEXT && size >= l.size() {
                    let end = p.expose_provenance() + size;
                    let have = memory_size(0) << 16;
                    if end > have && memory_grow(0, (end - have).div_ceil(1 << 16).max(have >> 17)) == usize::MAX {
                        return core::ptr::null_mut();
                    }
                    NEXT = end;
                    return p;
                }
                let q = self.alloc(core::alloc::Layout::from_size_align_unchecked(size, l.align()));
                if !q.is_null() {
                    core::ptr::copy_nonoverlapping(p, q, l.size().min(size));
                }
                q
            }
        }
    }

    #[global_allocator]
    static A: Bump = Bump;

    // The general path's string compares call these; there is no libc.
    #[unsafe(no_mangle)]
    unsafe extern "C" fn memcmp(a: *const c_void, b: *const c_void, n: usize) -> i32 {
        let (a, b) = (a.cast::<u8>(), b.cast::<u8>());
        let mut i = 0;
        while i < n {
            // Volatile, so LLVM can't turn the loop back into a memcmp call.
            let (x, y) = unsafe { (core::ptr::read_volatile(a.add(i)), core::ptr::read_volatile(b.add(i))) };
            if x != y {
                return x as i32 - y as i32;
            }
            i += 1;
        }
        0
    }

    #[unsafe(no_mangle)]
    unsafe extern "C" fn bcmp(a: *const c_void, b: *const c_void, n: usize) -> i32 {
        unsafe { memcmp(a, b, n) }
    }

    // "x,y\n", one write.
    fn answer(x: i128, y: i128) {
        let out = unsafe { &raw mut ST.out }.cast::<u8>();
        let mut i = OUT;
        let mut put = |c: u8| {
            i -= 1;
            unsafe { out.add(i).write(c) };
        };
        put(b'\n');
        for (k, v) in [y, x].into_iter().enumerate() {
            if k == 1 {
                put(b',');
            }
            // u64 digits when they fit (always on the fast path): u128
            // division returns through the shadow stack, a fresh page.
            let mut m = v.unsigned_abs();
            while m > u64::MAX as u128 {
                put(b'0' + (m % 10) as u8);
                m /= 10;
            }
            let mut m = m as u64;
            loop {
                put(b'0' + (m % 10) as u8);
                m /= 10;
                if m == 0 {
                    break;
                }
            }
            if v < 0 {
                put(b'-');
            }
        }
        let mut p = unsafe { out.add(i) }.cast_const();
        let mut left = OUT - i;
        while left != 0 {
            let n = syscall(fd_write, 1, p, left);
            if n == 0 || n > left {
                unreachable();
            }
            p = unsafe { p.add(n) };
            left -= n;
        }
    }

    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo) -> ! {
        unreachable()
    }

    #[unsafe(no_mangle)]
    extern "C" fn _start() {
        let buf = unsafe { &raw mut ST.buf }.cast::<u8>();
        let (x, y) = unsafe { solve(buf, BUF - 16, |p, len| syscall(fd_read, 0, p, len)) };
        answer(x, y);
    }
}
