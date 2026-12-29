+++
title = "Files and folders"
description = "Browse, save and reload files, and pick up where you left off."
weight = 30
[params]
group = "Start"
+++

## Browse

The **Files** tab shows the folders and Markdown files (`.md` and `.markdown`) in the folder you opened. Hidden files are left out. Click a folder's name above the editor to find it in the sidebar.

![Browsing files and folders](/gifs/01-files-and-folders.gif)

- <kbd>Ctrl+O</kbd> opens a folder, and <kbd>Ctrl+Shift+O</kbd> opens a single file.
- **☰ menu → Recent** has the last ones you opened.
- From a terminal, `md-editor ~/notes` opens that folder.

## Make a new note

Press <kbd>Ctrl+N</kbd>, click **+** at the top of the sidebar, or choose **☰ menu → New File…**. Type a name and press <kbd>Enter</kbd>, or press <kbd>Escape</kbd> to change your mind.

- The note goes in the same folder as the open one. To put it in another folder, point at that folder in the sidebar and click its own **+**.
- If the name is taken, md-editor says so and leaves the existing file alone.
- With no folder open, it asks where to save the note.

## Save

md-editor saves two seconds after your last change. A yellow dot next to a file's name means it has changes that aren't saved yet. Press <kbd>Ctrl+S</kbd> to save at once.

![Saving with Ctrl+S](/gifs/20-save.gif)

## When another program changes the file

If you have no unsaved changes, md-editor loads the new text by itself. If you do, it asks: **Reload from disk** drops your changes, and **Keep my version** keeps them.

![Autosave, and reloading a changed file](/gifs/14-autosave-and-reload.gif)

## Pick up where you left off

When you open md-editor again, it brings back your folder, the open file, your place in it and the layout.

![The last session comes back](/gifs/17-session-restore.gif)
