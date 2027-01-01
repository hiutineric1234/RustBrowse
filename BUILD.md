# Rebuild Sable Canvas 0.6.5+canvas.7

Sable Canvas is a Windows x64 desktop application. Each upgrade reuses the existing Canvas profile and instance names. Classic Sable has a separate profile. Avoid opening both old and new Canvas builds on the same profile.

## Development build

The Windows source is under `Windows`. Use a Rust toolchain targeting Windows x64 and a compatible resource compiler. The build script uses `rc.exe` with MSVC and `windres.exe` with GNU. WebView2 Runtime is required for the Chromium engine. From `Windows` run `cargo build --locked -p sable`. The development binary needs the matching x64 WebView2 loader alongside it. The release workflow supplies and verifies that loader.

## Offline release

The local packaging workflow uses PowerShell 7, Node.js for the JavaScript tests, a portable Rust GNU installation, LLVM-MinGW and a populated Cargo cache. Set `SABLE_BUILD_TOOLS` to the directory containing `rust/bin/cargo.exe` and `llvm/bin`. Populate `Windows/target/private-cargo/registry` with the locked dependencies before running offline. Set `SABLE_RUNTIME_ZIP` to the path of the original Sable 0.6.5 Windows x64 runtime archive. Its pinned SHA-256 is `9c1e5f7de34c5a17a5db20ad7355e179eb9df71db40341b9ffd97739f5595e8a`. This repository omits that binary distribution. The archive supplies Servo, its notices and the transfer extension. The script compares the extension against the six files in `Windows/transfer`. The Canvas executable comes from this build.

Use an interactive Windows session with room for the test window. From the repository root, run the following command in a fresh process.

~~~powershell
pwsh -NoProfile -File ./tools/Release.ps1 -StageOnly
~~~

The command runs formatting, Clippy, JavaScript and Rust tests, a locked optimized build and the desktop scenarios. The GUI tests use a private inactive desktop with temporary profiles. `Windows/target/candidate.txt` points to the build directory. `Sable-Canvas-Windows-x64.zip` and `Sable-Canvas-Source.zip` are created there. Keep the complete extracted Windows package together. Packaging verifies its contents and repeats the browser tests after extraction.

The desktop tests include a temporary, local Manifest V3 extension with no permissions. No account or password manager setup is required. The release tests repeat the overlapping-panel check with the built-in volume panel.

## Update an existing installation

A release folder contains `App/Sable Canvas.exe`, its engine files and `App/SHA256SUMS.txt`. To remember an existing local release, supply its absolute root and the SHA-256 of the previous trusted executable. The following command uses two environment variables set locally by the maintainer.

~~~powershell
pwsh -NoProfile -File ./tools/Release.ps1 -InstallRoot $env:SABLE_INSTALL_ROOT -CurrentHash $env:SABLE_PREVIOUS_SHA256 -Remember
~~~

After a successful update, `tools/Release.ps1` can be run without arguments. The local destination and binary digest live in the untracked `.install.local.json`. A new checkout has no binding. `-StageOnly` always skips installation.

The installer verifies product, version, both payloads and the old binary digest. The file inventory must match. A changed engine layout needs a separate migration. Existing release bundles also have an artifact index and two ZIPs. Their old hashes are checked and the installer rehearses the upgrade from the prior archive on an inactive desktop. For an app-only layout, run `Windows/qa/UseCanvas.ps1 -UpdateFrom <trusted-old-zip> -PreviousZipHash <sha256>` before installing. Hashes check integrity against trusted local inputs. The current local build is unsigned.

Updates replace only changed files, with the browser executable last. The installer saves originals in `.canvas-backups/<run>/previous` with a `.bak` suffix. The adjacent `changes.json` records the old and new digests. A failed replacement triggers reverse-order restoration. An unexpected power loss or a concurrent file modification may require manual recovery. After closing all Canvas and Play windows, verify the backup digests and restore the previous files to the relative names in that record. Keep the backup and the current files until recovery is verified.

The application continues running its loaded code until normal exit. Save web drafts and reopen the same shortcut to use the new version. The installer never restarts a running application and has no background polling or network download step.

## Running individual checks

`Windows/qa/MotionTest.ps1 All` runs the native tests plus six-window, tab, motion, Canvas and address scenarios. `DesktopTest.ps1` adds Play, game, panes, incognito, window, finder, group, extension overlay and audio cases. Run these debug scenarios sequentially because they share a marker. The window scenario needs the staged Servo runtime beside the debug executable. `tools/Release.ps1` prepares and verifies it. `tools/Stage.ps1` stages the current locked release. `tools/Kit.ps1 -StageOnly` validates the previously tested stage, then verifies the extracted build.

The default test suite skips the local timing benchmark, installed keyboard integration, phone interoperability and a personal profile reader. Keep the latter disabled for fixture tests.

## Canvas 7 verification

For faster local iteration after staging, run Windows/qa/UseCanvas.ps1 with -StackOnly or -PlayerOnly. Run the full suite before Kit. Both staging checks and extracted checks use real WebView2 pages served from loopback. They need no public service, sign-in or personal browser files.

StackTest.ps1 opens a child from a link, checks its opener and a second scripted window, and exercises Back and Forward through real document history and the opening tab. It moves a single tab into and out of a stack, swaps complete panes through the bottom bar, cancels drags, scrolls beyond visible slots and restores a saved stack. The center of a label accepts a drop from either direction. Its outer quarters pick an insertion edge. The parent relationship assists navigation only. The browser engine retains control over JavaScript opener access and window creation policy.

The test holds a read handle to the generated Session.json while a drop changes the order. Windows can reject atomic replacement while that handle remains open. A Canvas session retries once on its existing timer using the then-current tab list. Persistent failures still report a save error. The test reader normally permits replacement during polling.

The player fixture uses a silent local HTML video. It checks automatic controls, manual override, click-to-focus, double clicks, volume, full screen, resize and reorder. A pair of modal fixtures checks pointer capture, focus, cancellation, wheel, Escape and unsent text. A separate delayed loopback request blocks one document while the test selects and operates its neighbor.

## Local address suggestions

### Popular sites

The optional Popular sites source is on by default in normal windows with address suggestions enabled. Its 50 hand-picked HTTPS roots and English and Chinese aliases are in Windows/src/state/suggest/index/popular.rs. The list is compiled into the app. It is not a live ranking. The first nonempty query prepares the catalog once per process. The menu makes no requests to these sites, fetches no icons and creates no visits. The empty recent list never draws from this source.

The matcher scores the exact name, host or alias first, followed by host prefixes and then other matching prefixes. A known root can inherit a match from the catalog. For example, typing fb can offer an already open www.facebook.com tab using the original tab URL. Paths, ports, queries, credentials and lookalike domains cannot inherit the shortcut. The existing normal navigation and history filters still apply. Only an explicit choice opens a suggestion. Tab appends a literal visible suffix and leaves aliases such as fb unchanged.

Use Manage or Settings → Data and sync → Popular sites to toggle the list independently. AddressHistory.json version 1 accepts the optional hide_popular flag. With the default value the flag is omitted. No database migration, profile import or remote configuration is required. The opt-out keeps existing bookmarks, shortcuts, visits and search providers available.

The staged and extracted smoke tests use new local profiles for the home and top fields. They verify Facebook and X completions, no history or renderer creation on an empty home page, the independent opt-out, Incognito and the global switch. The address probe changes the synthetic candidate from fb to x while the actual editor remains empty. The test suite also covers 4,096 competing entries, origin deduplication and hidden suggestions.

The default unit run skips the installed Flow integration check. On a test machine already using the English mode of CangjieFlow, load Windows/Lab.ps1 and run pwsh -NoProfile -File .\qa\TestFlow.ps1 from Windows to exercise the installed text service on a separate desktop. The fixture checks that the marked field receives literal input and Tab completion for fac and x. It never submits the text to a browser.

### Composition and default browser checks

Canvas preserves uncommitted text previews in the native address bar and home field. The IME retains control of Enter, Space, Escape and the arrow keys. Only a deliberate pointer click can use a visible suggestion during composition. The existing submit path still reads committed text. The preview never changes the editor selection, calls an IME conversion function, requests a web search or writes a draft to history.

The focused address field listens for Rich Edit text changes, IMM composition and candidate updates and TSF UI notifications. A read-only snapshot combines visible text with a bounded reading and up to three tentative candidates from the active document. UTF-16 selection offsets preserve the prefix and suffix. The application returns control of candidate display to the text service and removes its temporary TSF subscription on blur. A timer checks for missed changes during active composition and backs off when the text stabilizes. The menu can show recent items or prefix matches if a provider withholds tentative text. A completely opaque IME cannot be matched by its private input.

The debug address probe publishes a short-lived synthetic Windows TSF candidate element for the Rich Edit document on a separate desktop. It checks that an empty field finds matches without a StartComposition message, an update changes the results, cancellation does not submit, and clicking a preview can switch tabs. The staged and extracted application tests simulate composition events on the unmodified executable. These checks do not install or switch a keyboard profile. No live user IME is exercised.

The General settings screenshot verifies the Windows association button without activating it. Registration round trips use a disposable registry hive. The desktop test opens a loopback URL through the same single-address command line registered for HTTP and HTTPS. The tests never change the user's default application.

### History and sources

The address probe exercises a live WebView2 page, the native search box, mixed-language title matching, deduplication, scrolling, selection, removal, settings and clearing. It simulates composition notifications without switching the computer’s active input method. The release tests type into the real RichEdit control on an inactive desktop. They check mouse and keyboard selection, plain Enter, persistence, ordinary links, sensitive redirects, session restore, private browsing, disabled suggestions and switching between live Canvas pages. The fixtures use an ephemeral loopback server and generated records. No fixture search term is submitted to a search engine.

Ordinary Canvas profiles store up to 256 recent URLs and titles in AddressHistory.json. This file also holds the local on/off preference and up to 256 SHA-256 digests of individually hidden URLs. It is separate from the paired library. A deliberate revisit makes a hidden URL eligible again. Clearing visits keeps imports, bookmarks and hidden-result preferences intact. The file is plain JSON. Sign-in filters cannot identify every private URL. Turn suggestions off in Data and sync to stop collection and display, or use an Incognito window. A corrupt or newer history file disables suggestions without overwriting the original.

The import worker runs on first demand and caches at most 4,096 eligible imported candidates with a 4 MiB estimate for their rows and strings. Loading and validating the existing archive can temporarily use more memory. Typed matching also checks saved bookmarks, shortcuts and other open tabs in the current space. The result list holds up to 32 matches and displays up to seven at a time. Native controls handle the input. Servo’s own address field is outside this feature.

## Code map

- Windows/src/runtime/startup.rs handles startup, profile isolation and the initial view.
- Windows/src/edit/preedit.rs and the imm and tsf modules isolate provisional text from submission. Windows/src/probe/ime.rs contains the debug-only TSF UI fixture.
- Windows/src/state/suggest.rs manages the menu. Its index, input and store modules rank records, dispatch validated choices and persist visits. Windows/src/ui/suggest.rs draws the native menu in the existing popup.
- Windows/src/state/events.rs, state/tab.rs and state/document.rs track host navigation requests, accepted document completions, redirects and delayed titles. Windows/src/probe/address.rs drives the debug UI tests.
- Windows/src/state/canvas.rs manages visibility, focus, pan gestures and restoration. The canvas/views.rs module converts saved tab positions to runtime identities. canvas/resize.rs handles drag, cancel and reset. canvas/target.rs maps physical pixels to the appropriate pane or divider.
- Windows/crates/sable-core/src/canvas.rs calculates card bounds, circular movement and width limits. Session files from Canvas 1 omit the optional per-space sizes and use the original widths.
- Windows/src/runtime/input.rs routes pointer events. An inactive page or preview uses the first press for focus and suppresses the matching release. The next click reaches the focused surface. Windows/src/state/canvas/guards.rs adds an input child only to inactive surfaces without host input routing.
- Windows/src/state/canvas/stack.rs manages per-pane tab membership, selection, parent links and session restoration. The strip and dock modules distinguish moving one tab from moving a whole pane. Windows/src/ui/canvas draws titles, truncation, focus and drop cues.
- Windows/src/runtime/input/pointer.rs pairs activation clicks, keeps a captured gesture with its original document and handles a lost release before testing another card.
- Windows/src/popup.rs identifies nested panel windows and the topmost child at a click. Windows/src/state/panes.rs checks that child before handling a Windows parent notification for the page underneath.
- Windows/src/state/canvas/video.rs controls the optional title buttons. Windows/assets/audio/video.js checks for a visible top-level video on selection, navigation or audio start. Only an explicit command changes playback.
- Windows/qa/UpdateTest.ps1 checks a real upgrade from a trusted local archive, tamper rejection, rollback, backup integrity and normal reopening.
- Windows/src/state/game/launch.rs and docking.rs handle Play handoff, docking and pop-out. The saved Play full-screen preference is applied by the ordinary navigation and document event path.
- Windows/src/ui/canvas.rs and Windows/src/ui/home.rs draw the native blank page, tab captions and controls.
- Windows/qa/UseCanvas.ps1 and CanvasDesktop.cs drive the release smoke tests. They do not switch input desktops or send input to the current desktop.

## Android interoperability

The Android companion and its signing material are managed separately. The optional Rust interoperability test requires the matching test-only companion and an isolated Android emulator. This Windows build makes no changes to phone pairings.
