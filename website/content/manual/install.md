+++
title = "Install"
description = "Get md-editor on your computer, update it and remove it."
weight = 10
[extra]
group = "Start"
+++

md-editor runs on 64-bit Intel and AMD computers with Linux.

## Fedora, RHEL, AlmaLinux, Rocky Linux

You need Fedora, or version 9 or later of the others (CentOS Stream too).

1. Download the `.rpm` from the [releases page](https://github.com/navama-xyz/md-editor/releases/latest).
2. In the folder you downloaded it to, run:

```sh
sudo dnf install ./md-editor-*-linux-x86_64.rpm
```

md-editor is then in your applications menu.

## Check the download

Each release has a `SHA256SUMS` file. Download it to the same folder and run:

```sh
sha256sum -c SHA256SUMS
```

It should say `OK`.

## Update

Download the newer `.rpm` and install it the same way. Your settings and notes stay as they are. To see which version you have, look at the right end of the status bar, or run:

```sh
md-editor --version
```

## Remove

```sh
sudo dnf remove md-editor
```

Your notes are never touched. Your settings stay too; see [Files it keeps](@/manual/files-it-keeps.md) to delete them.
