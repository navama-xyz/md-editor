+++
title = "Formatting and lists"
description = "Bold, headings, lists, tables and the rest of Markdown."
weight = 40
[params]
group = "Write"
+++

Select some text, then use the toolbar or a shortcut. Use it again to take the formatting off.

![Formatting the selected text](/gifs/03-formatting.gif)

| Format | Shortcut | In Markdown |
|---|---|---|
| Bold | <kbd>Ctrl+B</kbd> | `**text**` |
| Italic | <kbd>Ctrl+I</kbd> | `*text*` |
| Strikethrough | <kbd>Ctrl+Shift+X</kbd> | `~~text~~` |
| Code | <kbd>Ctrl+E</kbd> | `` `text` `` |
| Link | <kbd>Ctrl+K</kbd> | `[text](address)` |
| Heading 1 to 6 | <kbd>Ctrl+1</kbd> to <kbd>Ctrl+6</kbd> | `# text` |
| No heading | <kbd>Ctrl+0</kbd> | `text` |

## Lists

Press <kbd>Enter</kbd> at the end of an item and the next one starts by itself. <kbd>Tab</kbd> moves an item one level in, and <kbd>Shift+Tab</kbd> moves it back out.

![Writing lists](/gifs/04-lists.gif)

To turn lines into a list, select them and press <kbd>Ctrl+Shift+7</kbd> for numbers, <kbd>Ctrl+Shift+8</kbd> for bullets or <kbd>Ctrl+Shift+9</kbd> for tasks.

## Tables, code and footnotes

md-editor shows GitHub Flavored Markdown, so what works on GitHub works here:

```md
| Leg   | Distance |
|-------|---------:|
| Ridge |     4 km |

- [x] Book the bus

Leave early.[^1]

[^1]: Check the forecast first.
```

![Tables, tasks, code and footnotes](/gifs/26-github-flavored-markdown.gif)
