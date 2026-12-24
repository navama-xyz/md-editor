---
id: T17
title: Settings: editor font size
area: settings
---

## Setup

Note `settings.editor_font_size` from `get_state`.

## Steps

1. `run_command` `settings.open`. Take a screenshot.
2. Click the **+** of "Font size".
3. Click the **−** of "Font size".
4. `press_key` `Escape`.

## Expected

- In step 1 the Settings window shows Editor (Font, Font size, Word wrap), Preview (Text size) and Spell check sections.
- After step 2, `editor_font_size` is one more than before, and the editor's text is larger.
- After step 3, it is back to the value noted in Setup.
- After step 4, `settings_open` is false.
