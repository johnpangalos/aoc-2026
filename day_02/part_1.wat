;; Day 2 part 1, hand-written WebAssembly (build: tools/node_modules/.bin/
;; wasm-as --enable-simd day_02/part_1.wat -o wasm/day_02_part_1_wat.wasm).
;;
;; The answer is the reference's `total` for the first line: each colour of
;; "roygbv" moves the wheel forward to that colour, 1 to 6 steps (a repeat
;; is a full turn, 6). With r the colour's rank and q the previous one (0 to
;; start), a step is r - q, plus 6 when that is 0 or less.
;;
;; Memory: iovec at 0, nread at 8, the answer's digits at 16..40, stdin from
;; 64 on (memory grows as it fills, up to the board's 1 MiB cap; longer
;; input traps). Everything is read, to the EOF read, before any work.
;;
;; The line is worked through 16 bytes at a time: a byte's rank and its
;; check both come from a swizzle on (byte >> 1) & 15, which takes a
;; distinct value for each of the six colours (r 9, o 7, y 12, g 3, b 1,
;; v 11). A byte that isn't a colour traps, as the reference panics.
(module
  (import "wasi_snapshot_preview1" "fd_read" (func $read (param i32 i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "fd_write" (func $write (param i32 i32 i32 i32) (result i32)))
  (memory (export "memory") 1)
  (func (export "_start")
    (local $len i32) (local $n i32) (local $room i32) (local $cap i32)
    (local $end i32) (local $p i32) (local $lend i32) (local $m i32)
    (local $k i32) (local $total i32) (local $i i32)
    (local $v v128) (local $idx v128) (local $r v128) (local $prev v128)
    (local $d v128) (local $step v128) (local $lanes v128) (local $acc v128)

    ;; Read all of stdin to 64.., until a read returns 0.
    (block $eof
      (loop $more
        (local.set $room
          (i32.sub (i32.shl (memory.size) (i32.const 16))
                   (i32.add (i32.const 64) (local.get $len))))
        (if (i32.eqz (local.get $room))
          (then
            (if (i32.eq (memory.grow (i32.add (i32.shr_u (local.get $len) (i32.const 16)) (i32.const 1)))
                        (i32.const -1))
              (then unreachable))
            (local.set $room
              (i32.sub (i32.shl (memory.size) (i32.const 16))
                       (i32.add (i32.const 64) (local.get $len))))))
        ;; At most 1 MiB + 1 in all: one byte more than the cap traps below.
        (local.set $cap (i32.sub (i32.const 1048577) (local.get $len)))
        (if (i32.lt_u (local.get $cap) (local.get $room))
          (then (local.set $room (local.get $cap))))
        (i32.store (i32.const 0) (i32.add (i32.const 64) (local.get $len)))
        (i32.store (i32.const 4) (local.get $room))
        (if (call $read (i32.const 0) (i32.const 0) (i32.const 1) (i32.const 8))
          (then unreachable))
        (local.set $n (i32.load (i32.const 8)))
        (br_if $eof (i32.eqz (local.get $n)))
        (if (i32.gt_u (local.get $n) (local.get $room)) (then unreachable))
        (local.set $len (i32.add (local.get $len) (local.get $n)))
        (if (i32.gt_u (local.get $len) (i32.const 1048576)) (then unreachable))
        (br $more)))
    ;; No first line at all: the reference's unwrap panics.
    (if (i32.eqz (local.get $len)) (then unreachable))
    (local.set $end (i32.add (i32.const 64) (local.get $len)))
    ;; 16 zero bytes past the input, so whole-block loads stay in memory.
    (if (i32.gt_u (i32.add (local.get $end) (i32.const 16))
                  (i32.shl (memory.size) (i32.const 16)))
      (then
        (if (i32.eq (memory.grow (i32.const 1)) (i32.const -1)) (then unreachable))))

    ;; The first line ends at the first '\n' (dropping a '\r' before it),
    ;; or at the end of the input.
    (local.set $lend (local.get $end))
    (local.set $p (i32.const 64))
    (block $found
      (loop $scan
        (br_if $found (i32.ge_u (local.get $p) (local.get $end)))
        (local.set $m
          (i8x16.bitmask (i8x16.eq (v128.load (local.get $p)) (i8x16.splat (i32.const 10)))))
        (if (local.get $m)
          (then
            ;; The bytes past the input are 0, so this '\n' is in it.
            (local.set $lend (i32.add (local.get $p) (i32.ctz (local.get $m))))
            (if (i32.gt_u (local.get $lend) (i32.const 64))
              (then
                (if (i32.eq (i32.load8_u (i32.sub (local.get $lend) (i32.const 1))) (i32.const 13))
                  (then (local.set $lend (i32.sub (local.get $lend) (i32.const 1)))))))
            (br $found)))
        (local.set $p (i32.add (local.get $p) (i32.const 16)))
        (br $scan)))

    ;; Steps, 16 bytes at a time; the last block keeps only its first k.
    (local.set $p (i32.const 64))
    (block $last
      (loop $block
        (br_if $last (i32.ge_u (local.get $p) (local.get $lend)))
        (local.set $k (i32.sub (local.get $lend) (local.get $p)))
        (local.set $lanes
          (i8x16.lt_u
            (v128.const i8x16 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15)
            (i8x16.splat (local.get $k))))
        (if (i32.ge_u (local.get $k) (i32.const 16))
          (then (local.set $lanes (v128.const i8x16 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1 -1))))
        (local.set $v (v128.load (local.get $p)))
        (local.set $idx (v128.and (i8x16.shr_u (local.get $v) (i32.const 1)) (i8x16.splat (i32.const 15))))
        ;; The colour at each index ('r' where there is none: 'r' sits at 9,
        ;; so no byte matches there).
        (if (i32.eqz
              (i8x16.all_true
                (v128.or
                  (i8x16.eq
                    (i8x16.swizzle
                      (v128.const i8x16 114 98 114 103 114 114 114 111 114 114 114 118 121 114 114 114)
                      (local.get $idx))
                    (local.get $v))
                  (v128.not (local.get $lanes)))))
          (then unreachable))
        ;; Ranks: r 0, o 1, y 2, g 3, b 4, v 5.
        (local.set $r
          (i8x16.swizzle
            (v128.const i8x16 0 4 0 3 0 0 0 1 0 0 0 5 2 0 0 0)
            (local.get $idx)))
        ;; Each byte's step from the rank before it.
        (local.set $d
          (i8x16.sub (local.get $r)
            (i8x16.shuffle 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30
              (local.get $prev) (local.get $r))))
        (local.set $step
          (v128.and
            (i8x16.add (local.get $d)
              (v128.and (i8x16.lt_s (local.get $d) (i8x16.splat (i32.const 1)))
                        (i8x16.splat (i32.const 6))))
            (local.get $lanes)))
        (local.set $acc
          (i32x4.add (local.get $acc)
            (i32x4.extadd_pairwise_i16x8_u (i16x8.extadd_pairwise_i8x16_u (local.get $step)))))
        (local.set $prev (local.get $r))
        (local.set $p (i32.add (local.get $p) (i32.const 16)))
        (br $block)))
    (local.set $total
      (i32.add
        (i32.add (i32x4.extract_lane 0 (local.get $acc)) (i32x4.extract_lane 1 (local.get $acc)))
        (i32.add (i32x4.extract_lane 2 (local.get $acc)) (i32x4.extract_lane 3 (local.get $acc)))))

    ;; The digits and a '\n', right-aligned at 16..40.
    (i32.store8 (i32.const 39) (i32.const 10))
    (local.set $i (i32.const 39))
    (loop $digit
      (local.set $i (i32.sub (local.get $i) (i32.const 1)))
      (i32.store8 (local.get $i)
        (i32.add (i32.const 48) (i32.rem_u (local.get $total) (i32.const 10))))
      (local.set $total (i32.div_u (local.get $total) (i32.const 10)))
      (br_if $digit (local.get $total)))
    ;; Write them all, however many writes that takes.
    (local.set $p (local.get $i))
    (local.set $k (i32.sub (i32.const 40) (local.get $i)))
    (loop $out
      (i32.store (i32.const 0) (local.get $p))
      (i32.store (i32.const 4) (local.get $k))
      (if (call $write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 8))
        (then unreachable))
      (local.set $n (i32.load (i32.const 8)))
      (if (i32.or (i32.eqz (local.get $n)) (i32.gt_u (local.get $n) (local.get $k)))
        (then unreachable))
      (local.set $p (i32.add (local.get $p) (local.get $n)))
      (local.set $k (i32.sub (local.get $k) (local.get $n)))
      (br_if $out (local.get $k)))))
