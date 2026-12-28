---
id: T31
title: Six hours of heavy use don't leak memory
area: performance
run: on request
---

Takes 6 hours, so run it only when asked to, for example before a release.

No agent can click for 6 hours. `scripts/ai-soak-test.py` does it: it connects to its own md-editor through MCP and uses every function, round after round, a bit over a minute each. After every round md-editor is back in the same state, and the script measures its memory there. The agent starts the script, checks on it now and then, and judges the result.

## Setup

- `cargo build --release`, then `scripts/ai-test-env.sh up`, freshly.
- Disconnect from the `md-editor-test` MCP server, if you are connected: the script starts md-editor itself.
- The computer stays on and plugged in. The script keeps it from going to sleep.

## Steps

1. Start the script outside your terminal, so closing the terminal doesn't end it:
   ```sh
   systemd-run --user --unit=md-editor-soak --collect --working-directory="$PWD" \
     --setenv=PATH="$PATH" -p StandardOutput=file:/tmp/md-editor-soak.log \
     -p StandardError=file:/tmp/md-editor-soak.log python3 scripts/ai-soak-test.py --hours 6
   ```
2. After 5 minutes, read `/tmp/md-editor-soak.log`: it has a line for each round and no line with "problem:".
3. Look again about once an hour, and at the end. `systemctl --user is-active md-editor-soak` tells if it still runs; `systemctl --user stop md-editor-soak` ends it early.
4. Read the report the log names, `tests/ai/reports/<date>-soak.md`, and look at the screenshots `…-start.png` and `…-end.png` next to it.

## Expected

- The report says **Result: pass**. That means:
  - md-editor ran for 6 hours, answered every time within 90 seconds and closed normally;
  - every step did what it should (no "Problems" in the report);
  - from hour 2 to hour 6, its memory grew by at most 20 MB, its threads by at most 5 and its open files by at most 10. Hour 1 is warm-up, while caches and undo steps fill up.
- In "Memory over time" the memory levels off. If it still rises steadily, say so in the notes, also when the result is pass.
- The two screenshots show the same window: `README.md` in Split view, everything drawn correctly.

If memory grew, "Where memory changed" in the report shows which functions it came with. Run those alone, for an hour each, and add the results to the report: `scripts/ai-soak-test.py --hours 1 --only files,export`.

md-editor is stopped when it uses more than 1 GB, so a leak can't take the desktop down. That is a fail.

Afterwards: `scripts/ai-test-env.sh down`.
