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

Press <kbd>Ctrl+N</kbd> or choose **☰ menu → New File…**. Type a name and press <kbd>Enter</kbd>, or press <kbd>Escape</kbd> to change your mind.

- The note goes in the same folder as the open one.
- If the name is taken, md-editor says so and leaves the existing file alone.
- With no folder open, it asks where to save the note.

You can also right-click a folder and choose **New File** to make the note in that folder.

## Rename, move to the trash or delete

Right-click a note or a folder in the **Files** tab. Right-click the empty space below the list for the folder you opened.

- **New Folder** makes a folder inside the one you right-clicked.
- **Rename** changes the name in place. Press <kbd>Enter</kbd> to keep the new name, or <kbd>Escape</kbd> to leave it as it was. If other notes link to it, md-editor asks if it should update those links. **Update** changes them, and **Leave them** changes nothing else.
- **Trash** moves it to your system's trash. You can restore it from there with your file manager.
- **Delete** deletes it for good, so md-editor asks first.

## Save

md-editor saves two seconds after your last change. A yellow dot next to a file's name means it has changes that aren't saved yet. Press <kbd>Ctrl+S</kbd> to save at once.

![Saving with Ctrl+S](/gifs/20-save.gif)

## When another program changes the file

If you have no unsaved changes, md-editor loads the new text by itself. If you do, it asks: **Reload from disk** drops your changes, and **Keep my version** keeps them.

![Autosave, and reloading a changed file](/gifs/14-autosave-and-reload.gif)

## Pick up where you left off

When you open md-editor again, it brings back your folder, the open file, your place in it and the layout.

![The last session comes back](/gifs/17-session-restore.gif)
