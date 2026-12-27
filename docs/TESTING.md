# Testing Sable 0.6.0 on Windows

The Windows checks below used Windows x64, the installed WebView2 runtime and Servo 0.9.0. The debug browser tests use new profile directories and a loopback HTTP server. The optional profile check only reads files. The media fixtures play silence. The timer probe sends the bundled alerts to an in-memory stereo mixer. It checks every sample without sending audio to the speakers.

## Windows regression matrix

| Area | What passed |
| --- | --- |
| Routing | Auto uses Chromium for unconfigured hosts. Exact host overrides, Servo startup fallback and resetting the choice have Rust coverage. A real controller switch verified that the Chromium process group exited, Servo followed a redirect, and the tab returned to Chromium. |
| Address field | Typing, punctuation, mid-string insertion, selected text, Unicode and a single Enter on a loopback URL passed in the home field and top bar. The packaged executable exposed RichEdit50W with SES_USECTF and the expected caret after each character of `google.com`. |
| Request ownership | The [local window fixture](../tests/windows.html) opened a blank child from a click, redirected it, exchanged messages in both directions, closed and returned to the original tab. The server received the original POST method and body in a new tab. Both regular and private runs passed. A redirect over 4 KiB was visible in full and omitted from the stored session. |
| Session integrity | Saved groups, restart, lazy load, delayed suspension and resume passed. Tests cover failed file replacement, missing and damaged settings, an invalid session update, interrupted imports, name collisions and replay of a recovery journal. |
| Import and sync | The real Chromium extension test read synthetic bookmarks, history and a tab group. The Windows host imported and searched six categories without opening a page. Local browser sources stayed unchanged. TLS tests covered wrong credentials, incomplete frames, cancellation, a missing final acknowledgement and a duplicate-free retry. |
| Extensions | A local manifest action opened, a content script ran, and disabling it stopped the script. A stale empty inventory could not remove the newer action. Removing the extension succeeded. An optional separate run installed the verified Bitwarden build, reached its empty sign-in form and reopened the popup without replacing the active tab. |
| Window bounds | A resized F10 window kept the same DWM-visible rectangle after restoring the frame. At 150% display scaling, the latest sample measured 1571 × 1075 physical pixels at (1134, 522) before and after. F11, Esc, repeated transitions, maximize and resize from maximized passed. |
| Default browser | An isolated application hive accepted and removed both URL associations, preserved a different installation and never changed the user's defaults. A shell message with a local link opened a new tab without replacing the previous page. |
| Tab dragging | Two existing WebView2 pages joined a group by dropping on its header. Reordering live split participants preserved the controllers. Dragging out, moving a whole group, scrolling at both edges, compact hover, Esc, lost capture and release outside the sidebar passed. A second process restored order, color, collapsed state, active tab and split. |
| Tabs and Spaces | Right-click grouping, Unicode names, pinning, saved copies, color, tab moves and removing a Space retained existing pages. The hover rail expanded and closed without changing controller bounds. Two tabs on one host used Chromium and Servo independently. They stayed live during a mixed-engine divider drag. |
| Space switcher | Tested three spaces, both wrap directions, last active tabs and the name picker. With one space the arrows had no click targets. Hovering over a compact arrow registered the correct destination without expanding the rail. The short, narrow browser retained both arrows, the tab button and menu access. |
| Search and recovery | Searched across spaces by mixed English and Chinese title, group and space. Checked focus, arrow selection, Enter, no matches and Esc. Reopened one tab and a whole group. In a four-pane restart, search selected an existing controller, then undo restored the closed pane with its original bounds. |
| Legibility | Four local Chromium pages returned their own favicon images. Verified the two independent appearance settings through native clicks and read the saved preferences back. Checked control widths and borderless hit regions with and without labels. |
| Game usage | Two in-tab profiles produced renderer readings while a normal tab stayed out of the list. Tested AFK, minimizing, reopening, a dedicated Play window, the game on the left and reporting to the other window. Unit tests cover shared renderers, lost processes, counter scaling, PID reuse and message bounds. |
| Splits | Four visible controllers passed bounds and preview checks. Resizing one column preserved the other. Grid, rotation, swap, balancing, fifth-pane rejection, focus, unloading, F10, removal and closing were exercised. A fresh process restored all four URLs, their chosen tab and divider positions. |
| Settings | The grouped menu opened an owned settings window. Search, hover behavior, scrolling, pins, conflict detection, reassignment, clearing and resetting a shortcut passed. The separate Play settings survived a cold start and refreshed both ways during a game. |
| Play and browser | Started a separate borderless game from the toolbar, docked it on the left, resized, changed profiles and CPU limits, popped out and reattached the same game. Verified that the paused source resumed. A second direct docking run also verified that closing the main browser detached Play before destroying the parent. |
| Keep screen on | The isolated game, docked game and in-tab player acquired Windows display and system requests in visible Focus. AFK, Pause, minimization, hiding a pane with F10 and hiding an HWND without resizing all released the requests. Showing the window without activation restored them. Browser Settings changed the policy on a live docked game without reloading it. The Off setting persisted. Suspend and interactive resume notifications were simulated. Physical display timeout and sleep were not tested. |
| AFK timer | Started a timed AFK session with native controls, checked the low memory target and mute, then verified the same page animated again after a single alert event. Covered cancellation, F10, F11, silent mode, minimizing with Auto AFK, in-tab parking, narrow split controls and input focus in the adjacent browser. |
| Media | The silent local track exercised play, pause, seek and the 100–500% control. A synthetic Chromium player exercised gain and navigation reset. Node tests include protected and cross-origin media. |
| Incognito | The runtime confirmed an InPrivate controller before navigation. Private actions did not save a library, preferences, import archive or tab session. The test verified removal of the disposable directory on normal exit. |

The default Rust run passed 84 tests. The separate read-only profile check also passed. The emulator bridge is an opt-in companion check and was outside this Windows run. All eight Node tests passed. Clippy completed with warnings treated as errors. The browser checks use synthetic pages. They establish the behaviors above without testing every site, third-party sign-in provider or extension API.

A separate local integration run used the Flow 0.2.2 TSF service with a private instance of Sable's Rich Edit field. Eight English samples in three insertion contexts passed. The test checked the caret, text at the first Enter and queued submission. A Cangjie selection also committed correctly. The external IME test harness and dictionaries are outside this repository.

### Reproduce the new controls

- Run `target/debug/sable.exe --sable-probe --finder-only` for the local search, undo, compact hover and Space button sequence. Inspect `test-results/finder.log` and the screenshots for `spaces-arrows`, `spaces-switcher`, `search-tabs` and `workspace-narrow`. The synthetic pointer test checks the native tooltip registration during dispatch. It does not reposition the desktop cursor.
- Run `target/debug/sable.exe --sable-probe --usage-only` to check the two in-tab games. Inspect `test-results/usage.log`. The first sample establishes a baseline. A missing frame mapping must never turn into the entire browser's CPU figure.
- `DesktopTest.ps1` also exercises the isolated Play window, restore after exit, settings, private-window boundaries and the four-pane layout. All fixtures use temporary profiles. Keep hardware benchmarks separate from these functional checks.

## Tab groups and saved sessions

Run `scripts/DesktopTest.ps1` to exercise dragging and restart. The first run records `test-results/groups-actions.log`. The restart records `test-results/groups.log`. [The split preview](tab-groups.png) combines Sable's actual sidebar and two local WebView2 surfaces at their measured positions.

- Opening a loose tab from a grouped page and closing it returns to the grouped page. The test then switches engines and verifies the active tab on disk.
- Moving a background tab does not navigate or select it. The tests compare controller tickets and loopback URLs before and after moves, including a split and a compact sidebar.
- Unit tests cover interleaved groups from older sessions, pin order, stale source and destination IDs, same-name groups in different Spaces, and the final member leaving its own group.
- A failed session write preserves the pending edit. Saving a selection or layout reuses the saved library's allocation. A no-change flush skips the write. These checks cover data ownership and do not measure total renderer memory.
- The transfer fixture imports a group with a selected page, a pinned page and an exported color. The test reads the recovered saved copy back from disk.

### Saved library memory

The release comparison used one blank tab, no renderer and separate temporary profiles. Each sample was taken 1.5 seconds after input became idle. The two builds alternated order across three runs. Values are the median private working set of the Sable host process, with the range in parentheses.

| Saved links | 0.4.1 | 0.5.0 |
| --- | ---: | ---: |
| None | 4.18 MiB (4.15–4.19) | 4.16 MiB (4.14–4.20) |
| 100 groups of 250 | 15.16 MiB (14.83–15.46) | 9.48 MiB (9.46–9.49) |

The difference was 5.68 MiB with 25,000 saved links. A second three-run comparison after extracting both ZIPs gave 14.84 MiB and 9.49 MiB. That amounts to a 36–37% reduction in this saved-library case. The empty case was effectively unchanged. This fixture excludes Chromium, Servo, GPU and DWM costs. It does not predict memory use on a specific website.

Run `pwsh -NoProfile -File ./scripts/MeasureGroups.ps1 -CompareStage` with the baseline in `dist` and the candidate in `target/packaging`. Omit `-CompareStage` to measure only `dist`. The script records executable hashes and counter values in `test-results/group-memory.csv` and checks the saved link count after each run.

## AFK timer checks

Run `scripts/DesktopTest.ps1` for the complete Windows checks. For a focused run with the debug executable and WebView2 loader ready, use `target/debug/sable.exe --sable-probe --play --timer-only`. It opens an isolated profile and a loopback animation. The run writes `test-results/timer.log`.

- The four-second timer lowered the isolated process group's CPU cap to 10%. The normal foreground cap returned to 75% at the deadline. In a separate run the window stayed minimized at expiry and the background cap returned to 25%. The automatic minimize rule stayed disarmed until the next return.
- The split test narrowed Play to 276 logical pixels, adjusted seconds there, widened it again, started the timer and moved input to the browser address field. Play returned to Focus without moving the caret or replacing either page. The in-tab test switched away twice, checked the parked game's memory and audio policy and then returned to the original WebView.
- Unit tests compare both embedded WAVs with their original file hashes. They check integer gain, the 160 ms silent gaps, duration, repeat count and disabled output. For each clip, the stereo mixer's 48 kHz output at 80% with three plays matches the PCM16 payload produced by the original `HardwareBar.TimerSound.Cue` method byte for byte. The test stops before the physical audio device. Speaker volume and any device processing depend on Windows.

## Earlier release memory and lazy restore

Each row is a single launch of the published Windows 0.5.0 executable. The checks made the test window visible on an isolated desktop and used separate temporary profiles. Five seconds after the window was ready, the script sampled the private working set of Sable and its child processes. The same loopback page was used in the three web tests. No split was saved in this fixture. Each visible split pane can load another document.

| Launch | Open URLs on disk | Pages requested | Total processes | Private working set |
| --- | ---: | ---: | ---: | ---: |
| Native blank page | 0 | 0 | 1 | 4.5 MiB |
| Chromium | 12 | 1 | 7 | 83.6 MiB |
| Servo with Chromium off | 12 | 1 | 2 | 132.7 MiB |
| Isolated Play in Focus | 1 | 1 | 7 | 86.0 MiB |

Both 12-tab launches requested only the previously selected page. The Servo process tree contained no WebView2 child. Isolated Play used its own browser data directory. Private working set excludes shared pages, GPU allocations and Windows Desktop Window Manager (DWM). These measurements do not establish a memory or DWM improvement over another browser. Results depend on runtime version, cache state and page content.

## Play profiles

The Windows checks queried the actual CPU hard cap and membership of each Play process, including the host. In the mixed run all six belonged to the job and none belonged to the normal browser process set. The hard cap changed from 75% to 25% and back to 75% when focus moved from Play to the address field and back. AFK and Pause produced a 10% cap. Manual settings and Off were verified while a normal page stayed live.

The 0.6.0 and 0.5.0 probes ran on separate isolated desktops. Compare Focus and AFK within the same run. Timing and display refresh vary across machines. The debug probe samples six processes while [a local canvas page](../tests/motion.html) reports animation callbacks through its title. The first 1.1 seconds after each change are excluded. CPU times are aggregated across those processes.

| Mode | Sample | Reported callbacks | CPU time |
| --- | ---: | ---: | ---: |
| Focus, 0.6.0 | 5.625 s | 319 | 359.4 ms |
| AFK, 0.6.0 | 5.618 s | 0 | 62.5 ms |
| Focus, 0.5.0 | 5.564 s | 311 | 609.4 ms |
| AFK, 0.5.0 | 5.630 s | 0 | 15.6 ms |

A zero CPU reading means the process counters did not advance during the sample. The probe verified that AFK hid the view, selected the low memory target and left it unsuspended. Pause reported actual suspension. Focus restored the running page. Manual AFK and automatic minimize behavior were checked separately. A page driven by `requestAnimationFrame` cannot establish network activity, server-side progress, rendered frame rate or responsiveness of a particular game. Some games pause or disconnect when hidden.

## Run the Windows checks

Use PowerShell 7 from the repository root. Follow the [build instructions](../README.md) first. Tests create fixtures in ignored folders. The desktop script runs the real browser in visible test windows. Leave those windows alone while the probe is running.

```powershell
pwsh -NoProfile -File ./scripts/Test.ps1
node --test tests/transfer.cjs tests/volume.cjs
pwsh -NoProfile -File ./scripts/TransferTest.ps1
pwsh -NoProfile -File ./scripts/DesktopTest.ps1
pwsh -NoProfile -File ./scripts/Build.ps1 -Stage
pwsh -NoProfile -File ./scripts/PortableTest.ps1 -Stage
pwsh -NoProfile -File ./scripts/Verify.ps1 -Stage -WindowsOnly
```

- `DesktopTest.ps1` includes a cold restart with four local pages and a two-process mixed Play test. The standalone debug flags `--sable-probe --windows-only`, `--sable-probe --groups-only`, `--sable-probe --panes-only`, `--sable-probe --game-only` and `--sable-probe --features-only` isolate the corresponding cases. Screenshots of the split combine the native frame and WebView2 previews at the measured controller bounds. These are synthetic local pages.
- `TransferTest.ps1` uses an isolated headless Brave profile. Its fixture grants the optional permissions needed to test the APIs. The shipping extension asks for the selected categories interactively. Pass `-Browser` to choose another compatible executable.
- `-Stage` writes the package under `target/packaging`. Omit that flag on the build and packaging tests to use `dist`. `PortableTest.ps1` checks the newly launched process and will stop if an existing Incognito window owns the instance lock.
- `Verify.ps1 -WindowsOnly` compares every ZIP member with the portable directory and writes a SHA-256 file. The verified archive contained 137 files, one Sable executable and the bundled Servo runtime. The Windows executable is unsigned.
- `pwsh -NoProfile -File ./scripts/Test.ps1 -ProfilePath 'D:\path\to\profile'` reads a specified Sable profile and reports counts. It cannot launch a renderer, replay the journal or change the session. Avoid sharing private exports in bug reports.
- `pwsh -NoProfile -File ./scripts/Measure.ps1 -ShowWindow` samples the release under `dist` with visible test windows. Without `-ShowWindow` they start hidden. Close Sable first. Both measurement scripts use temporary profiles and check the window class and process ID before closing each test instance.

## Optional companion checks

The Android 0.2.0 build used the existing local signing key. The Android SDK verified its v2, v3 and detached v4 signatures. The separate emulator suite exercised QR decoding, rejection of a wrong certificate fingerprint, a two-way transfer, deletion propagation and import rollback. It also verified interleaved group updates, internationalized domains, a user-initiated popup returning to its live parent, private process cleanup, full screen, audio controls, shortcuts and a cold restart of the locally signed APK. Physical camera scanning, real Wi-Fi and device-specific audio effects still need hardware testing.

To reproduce, build both APK variants with `scripts/Android.ps1` and `scripts/Android.ps1 -TestBuild`. Run `scripts/AndroidTest.ps1 -PlayFixture` using the API 36.1 x86_64 Google Play system image. The dedicated emulator uses ports 5582, 5583 and 5057. Run `scripts/Verify.ps1` to check the published APK and ZIP. It checks APK v2/v3 and the v4 sidecar when present, then excludes test activities and fixtures. For an isolated build, run both build scripts with `-Stage` before `scripts/Verify.ps1 -Stage`. The Android stage requires a matching sidecar. Mismatching two locally signed builds failed verification before any checksum file was created. The build tests also exercised repeated publication and restoration of a previous pair on failure.
