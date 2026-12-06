# syntax=docker/dockerfile:1
# The board's runner built for x86-64 Linux, plus qemu-user with a plugin that
# counts the x86 instructions inside the runner's timed windows. See run.sh.
# Build context "runner" holds the board's Cargo.toml, Cargo.lock and main.rs
# (../README.md says where they come from).
FROM docker.io/library/rust:1.99.1-bookworm AS build
RUN apt-get update \
 && apt-get install -y --no-install-recommends gcc-x86-64-linux-gnu libc6-dev-amd64-cross \
 && rustup target add x86_64-unknown-linux-gnu
WORKDIR /src
COPY --from=runner Cargo.toml Cargo.lock main.rs ./
ENV CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc
RUN cargo build --locked --release --jobs 4 --target x86_64-unknown-linux-gnu

# bookworm's qemu-user (7.2) is built with TCG plugins; trixie's is static and
# has none. libc6:amd64 lets the x86 runner start, under qemu and for the
# `--compile` child it spawns itself (which the host's binfmt handler runs).
FROM docker.io/library/debian:bookworm-slim
RUN dpkg --add-architecture amd64 \
 && apt-get update \
 && apt-get install -y --no-install-recommends qemu-user gcc libc6-dev \
      libc6:amd64 libgcc-s1:amd64 binutils-x86-64-linux-gnu \
 && rm -rf /var/lib/apt/lists/*
ADD --checksum=sha256:19f277b037d05a8bcb5069f2f81a465d177208e5903048a915c56627d4c3748e \
    https://raw.githubusercontent.com/qemu/qemu/v7.2.0/include/qemu/qemu-plugin.h /plugin/
COPY insn_window.c /plugin/
RUN gcc -O2 -Wall -shared -fPIC -I/plugin -o /usr/local/lib/libinsnwindow.so /plugin/insn_window.c
COPY --from=build /src/target/x86_64-unknown-linux-gnu/release/aoc-benchmark /usr/local/bin/aoc-benchmark
COPY count.sh /usr/local/bin/count.sh
USER 65534:65534
