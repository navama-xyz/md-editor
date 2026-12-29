+++
title = "Find and replace"
description = "Search the open file and replace one match or all of them."
weight = 60
[params]
group = "Write"
+++

Search the open file, step through the matches, and replace one or all of them.

![Finding a word and stepping through the matches](/gifs/10-find.gif)

## Find a word

1. Press <kbd>Ctrl+F</kbd> and type what you are looking for. Every match is marked in the text.
2. Press <kbd>Enter</kbd> for the next match, or <kbd>Shift+Enter</kbd> for the one before. <kbd>F3</kbd> and <kbd>Shift+F3</kbd> do the same while you write.
3. Press <kbd>Esc</kbd> to close the bar.

## Narrow the search

The three buttons in the search box change what counts as a match.

| Button | Name | What it does |
|---|---|---|
| `Aa` | Match case | “Lake” no longer finds “lake” |
| `W` | Whole word | “cat” no longer finds “catalog” |
| `.*` | Regular expression | Search for a pattern, not fixed text |

## Replace

Press <kbd>Ctrl+H</kbd>, type the new text, then click **Replace** for one match or **Replace all** for every one. Changed your mind? One <kbd>Ctrl+Z</kbd> undoes a whole Replace all.

## Replace with a pattern

With `.*` on, put parts of the pattern in brackets and use them again as `$1`, `$2` and so on. This turns 14/03/2026 into 2026-03-14:

| Box | Type this |
|---|---|
| Find | `(\d+)/(\d+)/(\d+)` |
| Replace | `$3-$2-$1` |

![Changing the date format in the whole file](/gifs/11-replace-with-regex.gif)

> **Nothing found?** Check that `.*` is off when your text has characters such as `(`, `.` or `?` in it.
