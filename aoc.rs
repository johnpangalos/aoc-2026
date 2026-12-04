// Minimal I/O for solutions: `input()` returns all of stdin as bytes,
// `answer(n)` prints n and a newline.
//
// On wasm32-wasip1 this calls WASI directly, with no std, allocator or
// formatting, so the module stays tiny and starts fast. Elsewhere it uses
// std, so `just run`, `just example` and `just test` work natively.
//
// A solution opts in with (and gives its package a unique `name` in the
// frontmatter: same-named scripts build to the same output file and can
// pick up each other's binary):
//
//     #![cfg_attr(target_os = "wasi", no_std, no_main)]
//     #[path = "../aoc.rs"]
//     mod aoc;
//
// and then calls `aoc::input()` / `aoc::answer(n)` from `fn main()`.
// Under no_std anything that panics (unwrap, indexing out of bounds, ...)
// traps. build-wasm.sh sees the `no_std` and links without libc's crt1,
// whose `_start` would otherwise pull in exports and startup code; this
// file supplies `_start` instead (so a plain `cargo build --target
// wasm32-wasip1` of an opted-in solution fails with "duplicate symbol:
// _start"; use build-wasm.sh / `just wasm`). Solutions that don't opt in
// still build with std as before.

#[cfg(target_os = "wasi")]
mod imp {
    use core::arch::wasm32::unreachable;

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

    // The leaderboard caps input at 1 MiB (the run-my-wasm homepage says
    // input is "up to 1.00 MiB"). The spare byte detects anything longer,
    // which traps instead of being answered from a truncated read.
    const CAP: usize = 1 << 20;
    static mut BUF: [u8; CAP + 1] = [0; CAP + 1];
    static mut LEN: usize = 0;

    // Fills BUF from stdin. Runs once, before `main`, so nothing borrows BUF
    // while it is written and `input()` only ever hands out shared slices.
    // Every read is checked at the top of the loop, so LEN ends up <= CAP
    // even if the runtime reports more bytes than it was asked for.
    fn read_stdin() {
        let buf = (&raw mut BUF).cast::<u8>();
        let mut len = 0;
        loop {
            if len > CAP {
                unreachable();
            }
            let iov = Iovec { buf: unsafe { buf.add(len) }, len: CAP + 1 - len };
            let mut n = 0;
            if unsafe { fd_read(0, &iov, 1, &mut n) } != 0 {
                unreachable();
            }
            if n == 0 {
                break;
            }
            len += n;
        }
        unsafe { LEN = len };
    }

    pub fn input() -> &'static [u8] {
        // SAFETY: BUF is no longer written once `main` runs, and LEN <= CAP.
        unsafe { core::slice::from_raw_parts((&raw const BUF).cast::<u8>(), LEN) }
    }

    pub fn write(mut bytes: &[u8]) {
        while !bytes.is_empty() {
            let iov = Iovec { buf: bytes.as_ptr(), len: bytes.len() };
            let mut n = 0;
            // Writing nothing to a nonempty buffer would loop forever: trap.
            if unsafe { fd_write(1, &iov, 1, &mut n) } != 0 || n == 0 {
                unreachable();
            }
            // A runtime claiming more than it was given is broken: trap
            // rather than index past the end.
            let Some(rest) = bytes.get(n..) else { unreachable() };
            bytes = rest;
        }
    }

    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo) -> ! {
        unreachable()
    }

    // The module's entry point. build-wasm.sh links no_std solutions without
    // crt1 (libc's startup code), so this is `_start` itself; returning from
    // it exits with status 0, a trap exits nonzero.
    #[unsafe(no_mangle)]
    extern "C" fn _start() {
        read_stdin();
        crate::main();
    }
}

#[cfg(not(target_os = "wasi"))]
mod imp {
    use std::io::{Read, Write};
    use std::sync::OnceLock;

    pub fn input() -> &'static [u8] {
        static INPUT: OnceLock<Vec<u8>> = OnceLock::new();
        INPUT.get_or_init(|| {
            let mut buf = Vec::new();
            std::io::stdin().read_to_end(&mut buf).unwrap();
            buf
        })
    }

    pub fn write(bytes: &[u8]) {
        std::io::stdout().write_all(bytes).unwrap();
    }
}

pub use imp::input;

pub fn answer(mut n: u64) {
    // u64::MAX has 20 digits, plus the newline.
    let mut out = [0u8; 21];
    out[20] = b'\n';
    let mut i = 20;
    loop {
        i -= 1;
        // SAFETY: at most 20 digits are written, so i stays within 0..20.
        unsafe { *out.get_unchecked_mut(i) = b'0' + (n % 10) as u8 };
        n /= 10;
        if n == 0 {
            break;
        }
    }
    imp::write(unsafe { out.get_unchecked(i..) });
}
