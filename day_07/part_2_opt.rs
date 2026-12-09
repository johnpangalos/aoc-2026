#!/usr/bin/env -S cargo -Zscript
---cargo
[package]
name = "day_07_part_2"
edition = "2024"
---
#![cfg_attr(target_os = "wasi", no_std, no_main)]
#![allow(unexpected_cfgs)]

// The location to print; the solver is shared with the other part.
const TARGET: &[u8] = b"X";

include!("solve.rs");
