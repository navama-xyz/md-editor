+++
title = "First steps"
description = "Open a folder of notes and write your first one."
weight = 20
[params]
group = "Start"
+++

## Open a folder

Press <kbd>Ctrl+O</kbd> and choose a folder. Its Markdown files appear in the sidebar on the left. Click one to open it.

![Opening a folder and a file](/gifs/29-open-folder-and-file.gif)

## Make a new note

md-editor opens files that already exist. To start a new note, make an empty file whose name ends in `.md` in your folder, with your file manager or in a terminal:

```sh
touch ~/notes/my-note.md
```

It shows up in the sidebar by itself.

## Write

Type on the left, and see the result on the right. A few things to try:

| You type | You get |
|---|---|
| `# Title` | A big heading |
| `**bold**` | **bold** |
| `*italic*` | *italic* |
| `- item` | A list |
| `- [ ] task` | A task with a checkbox |

![The preview follows as you type](/gifs/02-live-preview.gif)

You don't need to save: md-editor does it two seconds after you stop typing.
