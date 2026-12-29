+++
title = "Spell check"
description = "Fix spelling, teach it your words, and change the language."
weight = 80
[params]
group = "Write"
+++

Words that look wrong get a red underline. Right-click one to choose the right spelling.

![Fixing a word](/gifs/12-spell-check.gif)

- **Add to dictionary** teaches md-editor a word for good, for example a name.
- **Ignore** stops underlining the word until you close md-editor.

## Change the language

English (US) is built in. Other languages come from the Hunspell dictionaries on your system. For German on Fedora, for example:

```sh
sudo dnf install hunspell-de
```

{{% deb %}}
On Debian, Ubuntu and Linux Mint:

```sh
sudo apt install hunspell-de-de
```
{{% /deb %}}

Then open **Settings** with <kbd>Ctrl+,</kbd> and pick the language. You can turn spell check off there too.

![Changing the language, and turning spell check off](/gifs/28-spell-check-options.gif)

## Take a word out of your dictionary

Your words are in `~/.config/md-editor/dictionary.txt`. Close md-editor, then remove the word from the file with any text editor.
