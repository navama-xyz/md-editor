+++
title = "Benchmarks"
description = "How fast md-editor starts and types, and how much memory it uses, also after six hours."
layout = "benchmarks"
+++

## How it was measured

- **Every number is a median**: of 20 starts, 5 rounds of opening and editing, or 100 typed letters.
- **Memory** is what md-editor uses for itself. A system monitor shows more, because it also counts libraries and fonts that are read from disk.
- **Start** is the time until the window is drawn with the note in it. The first start after switching the computer on takes longer.
- **A typed letter** is the time from key press to answer. Each step waits for the next picture on the screen, so even a letter that takes no time shows as about 25 ms.
- **The six-hour curve is higher than the table**, because by then md-editor has also shown pictures, exported files and recorded videos. From the second hour to the last it grew by about half a MB an hour. That test ran on a hidden display, drawn with Vulkan; the table was measured on a normal desktop with OpenGL.
- **The big notes** have many short headings, paragraphs and lists: 66,000 lines in the 1 MB note, and 324,000 in the 5 MB note.
