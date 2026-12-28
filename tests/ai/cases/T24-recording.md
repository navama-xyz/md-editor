---
id: T24
title: Recording a short video
area: mcp
---

## Setup

`README.md` open in Split view. ffmpeg installed.

## Steps

1. `start_recording` with `{ "path": "$ENV/out/test.mp4" }`.
2. `click_part` `view_preview`, `wait` 600 ms, `click_part` `view_split`.
3. Take a screenshot.
4. `stop_recording`.

## Expected

- `start_recording` answers with the path and `fps` 30.
- In step 3's screenshot the MCP badge is hidden and a white arrow pointer is drawn where the pointer is (FR-45, design 20f).
- `stop_recording` answers with the path, `seconds` above 0.5 and `bytes` above 0.
- After stopping, the MCP badge shows again.
