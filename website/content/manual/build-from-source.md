+++
title = "Build from source"
description = "Compile md-editor yourself, or make the packages."
weight = 170
[params]
group = "Look up"
+++

Get the code first:

```sh
git clone https://github.com/navama-xyz/md-editor.git
cd md-editor
```

## The app

You need Rust 1.95 or later and a C compiler:

```sh
cargo build --release
```

The app is then `target/release/md-editor`.

## The .rpm and the .deb

This needs only Podman or Docker, no Rust. It uses ready-made build containers:

```sh
scripts/build-packages.sh all
```

The packages are then in `dist/`. For only one of them, write `rpm` or `deb` instead of `all`. The app and the packages take their version number from `Cargo.toml`.

## Test it with an AI agent

The folder [`tests/ai`](https://github.com/navama-xyz/md-editor/tree/main/tests/ai) has test cases that an AI agent can follow, with a guide in `RUNNER.md`.
