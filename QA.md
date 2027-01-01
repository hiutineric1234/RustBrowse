# Canvas 7 verification

Target build `0.6.5+canvas.7` for Windows x64. The tests use temporary profiles, inactive desktops, local HTTP pages and silent generated media. They preserve the current user's desktop, Windows associations, input method and browser data.

## Release checks

| Area | What is checked |
| --- | --- |
| Rust | Formatting, Clippy with warnings denied, and workspace tests for layout, history, input routing, persistence and navigation |
| JavaScript | Audio routing, volume and selective transfer, including URL filtering |
| Native desktop | Six-pane layout and restore, tab moves, motion, Canvas, address entry, Play, docking, split panes, private browsing, browser engines, finder and media controls |
| Staged and extracted release | Payload checksums, input on real WebView2 controls, focus-only activation, per-pane history, dock ordering, address completion, synthetic IME composition and windowed Play startup |
| Local updater | Modified payload rejection, failure on a locked executable, rollback, backup hashes, continued use of the old process, normal relaunch at the same path, retained synthetic session and repeated installation |

## Input regression cases

- Open a temporary extension with no permissions above the first pane’s preview while the fourth pane is selected. Verify that two trusted button clicks reach the extension and keep the fourth pane active. Close it and check that a press at the same spot selects the first pane.
- In the staged and extracted builds, send the synchronous Windows child notification over a floating volume panel. Also deliver a click to the child that was visible before the panel opened. Neither input should change the selected pane. Dismiss the panel with its own button and repeat the notification over the uncovered preview. Reopen the panel and check that the visible part of the preview below it is still selectable.
- Press a control in a modal dialog and drag across another pane. Verify that the original document receives the move and release. Repeat using the child under each point as the native event target.
- Cancel a captured drag and check that the page receives no invented click. The next press must work. Check unheld movement and a new press after a missing dock release.
- Interrupt a dock drag, then press inside an inactive page directly. Check that the newly selected document receives only the second click.
- Move and resize the window. Type a draft, reselect the highlighted title, and verify that the same form still contains the draft.
- Hold a local document in a synchronous loopback request. Check that the neighboring pane can be selected and clicked before releasing the request. The original page must resume without a reload.
- Use a real silent HTML video. Check automatic detection, manual hiding, play, pause, mute, volume, full screen and continued playback through resize and reorder.

## Limits

A controlled stall covers a delayed document that can resume. A crashed process or a script that never yields may still need a reload. The fixtures do not establish how every third-party site, embedded player or extension will behave. No authenticated service or production user session is part of the test. The Windows checks leave the optional Android bridge, live keyboard provider, personal profile reader and timing benchmark disabled.

See [BUILD.md](BUILD.md) for reproduction steps. Each run records local logs in `Windows/test-results` and `Windows/target`. Those directories stay outside the source archive.
