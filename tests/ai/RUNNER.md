# Running md-editor's AI test cases

These are md-editor's reusable test cases for an AI agent (RD v0.12, phase
21). Each file in [`cases/`](cases/) describes one test in plain language:
what to set up, the steps, and the expected result. An agent with an MCP
client runs them against md-editor through the MCP plugin (`md-editor
--mcp`) and writes a report. Any MCP agent can do it; nothing here is tied to
one.

## 1. Prepare the environment

```sh
cargo build --release              # the md-editor to test (needs --mcp: 0.1.2 or later)
scripts/ai-test-env.sh up
```

The script makes a throwaway environment so the tests never touch your own
files, settings or screen:

- a fresh copy of the sample notes ([`fixtures/notes`](fixtures/notes/)),
  which md-editor opens on start (`README.md`, Split view, sidebar shown);
- empty settings, session and cache folders;
- the published MCP plugin, checked against its `SHA256SUMS` and installed;
- a hidden virtual display (KDE's `kwin_wayland --virtual`), so a locked
  screen doesn't pause md-editor (RD D-084). `AI_TEST_DISPLAY=desktop` uses
  your screen instead.

It prints the MCP server to give the agent (`md-editor-test`). Run `up`
again for a fresh start; `scripts/ai-test-env.sh down` removes it all.

## 2. Instructions for the agent

You are testing md-editor, a Markdown editor, through its MCP server.

1. Read [`cases/`](cases/) in file name order. Each case has a header (`id`,
   `title`, `area`) and the sections **Setup**, **Steps** and **Expected**.
   Paths written `$NOTES/...` are inside the sample notes folder the script
   printed; `$ENV` is the environment folder itself.
2. Connect to the `md-editor-test` MCP server. Call `get_state` and
   `get_layout` first: the window is 1280 × 800 points, and coordinates are
   in points. `list_commands` lists what `run_command` takes.
   Skip cases with `run: on request` in the header unless you were asked for
   them: they take hours. List them in the report as "not run".
3. Run each case on its own, in order:
   - Do its Setup, then its Steps, as a user would where a step says so
     (click, drag, type, press keys) and with `run_command` where it names
     a command.
   - Check every Expected line, with `get_state`, `get_layout` and
     `screenshot`. Look at the screenshot whenever an expectation is
     visual.
   - Mark the case **pass** only if every Expected line holds. Otherwise
     **fail**, with what you saw instead; save a screenshot of the failure
     as `tests/ai/reports/<run>-<id>.png` if you can write files.
   - If a step can't be done at all (a tool error, md-editor not
     answering), mark it **blocked** with the reason, and go on.
   - Leave md-editor as the next case expects: undo changes to settings,
     close windows and menus you opened, and go back to Split view with
     the sidebar shown unless the case says otherwise.
4. Don't change md-editor or the test cases while testing. Report what you
   find; fixes come after the owner has reviewed the report.
5. When every case has run, disconnect: md-editor saves and closes.

## 3. The report

Write it to `tests/ai/reports/<YYYY-MM-DD-HHMM>.md` (reports are not
committed):

```markdown
# md-editor AI test run, <date and time>

md-editor <version from get_state / app.info>, MCP plugin <version>, <display: virtual or desktop>

| Result | Count |
|---|---|
| Pass | 20 |
| Fail | 2 |
| Blocked | 1 |

| ID | Title | Result | Notes |
|---|---|---|---|
| T01 | Open a folder | pass | |
| T07 | … | fail | Expected …, saw … (T07.png) |

## Failures

### T07: <title>
Steps done, what was expected, what happened, screenshot.
```

## 4. Writing a new test case

Copy a case in [`cases/`](cases/), give it the next free id, and keep it:

- **independent**: it starts from md-editor as Setup describes and leaves it
  as it found it; if it edits text, it uses its own file in
  `fixtures/notes/edit/`;
- **observable**: every Expected line can be checked with `get_state`,
  `get_layout` or a screenshot;
- **plain**: written for a person to follow too, naming buttons, keys and
  commands exactly.
