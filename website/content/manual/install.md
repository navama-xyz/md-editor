+++
title = "Install"
description = "Get md-editor on your computer, update it and remove it."
weight = 10
[params]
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

{{% deb %}}
## Debian, Ubuntu, Linux Mint

You need Debian 12, Ubuntu 22.04 or Linux Mint 21, or a later version.

1. Download the `.deb` from the [releases page](https://github.com/navama-xyz/md-editor/releases/latest).
2. In the folder you downloaded it to, run:

```sh
sudo apt install ./md-editor-*-linux-x86_64.deb
```

md-editor is then in your applications menu.
{{% /deb %}}

## Check the download

Each release has a `SHA256SUMS` file. Download it to the same folder and run:

```sh
sha256sum -c --ignore-missing SHA256SUMS
```

It should say `OK` after the name of your file.

## Update

Download the newer package and install it the same way. Your settings and notes stay as they are. To see which version you have, look at the right end of the status bar, or run:

```sh
md-editor --version
```

## Remove

```sh
sudo dnf remove md-editor
```

{{% deb %}}
On Debian, Ubuntu and Linux Mint:

```sh
sudo apt remove md-editor
```
{{% /deb %}}

Your notes are never touched. Your settings stay too; see [Files it keeps](files-it-keeps.md) to delete them.
