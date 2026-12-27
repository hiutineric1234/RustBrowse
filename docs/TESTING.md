# Testing Sable 0.1

These results are from one Windows x64 machine with the installed WebView2 runtime and bundled Servo 0.9.0. The test pages and profiles are separate from ordinary browsing.

## Memory and lazy restore

The release test starts a fresh profile for each row, waits five seconds, then reads the private working set for Sable and its descendant processes. Each renderer gets the same small HTML page from a loopback server. The server records the distinct numbered pages requested.

| Launch | Saved open pages | Pages requested | Host and child processes | Private working set |
| --- | ---: | ---: | ---: | ---: |
| Blank native start | 0 | 0 | 1 | 1.9 MiB |
| Chromium | 12 | 1 | 7 | 80.5 MiB |
| Servo with Chromium off | 12 | 1 | 2 | 119.6 MiB |
| Sable Play in Focus | 1 | 1 | 7 | 79.8 MiB |

Both 12-tab launches requested only page six, the previously selected page. The Servo run had no WebView2 child processes. Play started from its separate executable and created only the Play profile. In this test Chromium used less private memory than a separate Servo shell. Auto therefore favors reusing Chromium for most URLs.

The four launches ran separately. Keeping both windows open requires additional memory. Private working set excludes shared pages, GPU allocations and Windows Desktop Window Manager (DWM). Runtime version, display size, page content and cache state can change the numbers.

## Play profiles

The desktop test uses [a local canvas animation](../tests/motion.html). It counts animation callbacks reported by the page title and samples CPU time in the debug host and processes listed by its own WebView2 environment. Each sample included six processes. The first 1.1 seconds after each switch are excluded.

| Mode | Sample time | Reported animation callbacks | Aggregate CPU time | CPU time per second |
| --- | ---: | ---: | ---: | ---: |
| Focus, run 1 | 5.501 s | 1,972 | 2,234.4 ms | 406 ms |
| AFK, run 1 | 5.654 s | 0 | 234.4 ms | 41 ms |
| Focus, run 2 | 5.626 s | 2,028 | 2,046.9 ms | 364 ms |
| AFK, run 2 | 5.623 s | 0 | 171.9 ms | 31 ms |

The host checks the live WebView2 visibility, mute, memory target and suspension state. AFK was hidden with a low memory target and remained unsuspended. Pause reported suspension. Returning to Focus restored the visible page and animation. The test also checks optional sound in AFK and automatic transitions on minimize and restore.

This workload measures a page driven by `requestAnimationFrame`. Callback counts come from periodic title updates. They cannot measure displayed frames, GPU load, DWM activity, input latency or server-side game progress. Background games can still do other work or disconnect.

## Reproduce on Windows

Run the two initial builds from the [README](../README.md). Close your regular Sable and Play windows before measuring. Use a separate PowerShell 7 session for each script. Tests write local fixtures, logs and screenshots to ignored folders.

```powershell
pwsh -NoProfile -File ./scripts/Test.ps1
node --test tests/transfer.cjs
pwsh -NoProfile -File ./scripts/TransferTest.ps1
pwsh -NoProfile -File ./scripts/DesktopTest.ps1
pwsh -NoProfile -File ./scripts/Measure.ps1
pwsh -NoProfile -File ./scripts/Android.ps1 -TestBuild
pwsh -NoProfile -File ./scripts/AndroidTest.ps1
```

- The Rust suite passed 14 tests. The separate Android bridge test runs during the emulator test. The four Node tests cover permissions, filtering, categories, duplicates and history pagination.
- The transfer smoke test uses an isolated headless Brave profile. Set `-Browser` to a compatible Chromium executable if needed. A test manifest grants the collector its optional permissions up front. The test inserts synthetic records and verifies real bookmark, group and history APIs. The shipping extension requests the selected categories interactively.
- The desktop test opens visible debug windows. It checks toolbar and F11 full screen, the monitor and WebView bounds, Escape, the clickable exit control, maximized restoration, persisted Play preferences and switching to AFK from full screen. It also exercises saved groups, restart, lazy restore, inactive suspension and resume, a local extension content script, disabling and removing that extension, switching off Chromium, Servo address tracking, OLED settings and a six-category import.
- The emulator test needs Android SDK tools, the emulator and the API 36.1 x86_64 Google Play system image. It creates a dedicated emulator in `target/emu` and uses ports 5582, 5583 and 5057. The test version checks QR decoding, rejection of the wrong TLS fingerprint, bidirectional sync, deletion propagation, saved groups and rollback of a changed import file. It then installs the signed release APK and checks page navigation, full screen, Back, Library, imports, groups and cold restart. The test-only activity is excluded from the release manifest.
- The Android tests use a rendered QR matrix and the emulator's host gateway. Physical camera scanning and real phone-to-PC Wi-Fi connectivity still need hardware validation. Firewall rules and private network settings can affect pairing.

The Windows archive is built from an allowlist. All 137 entries were compared with the built files. The Android APK passed signature verification for v2 and v3. It is signed with a local development key. The Windows executables are unsigned.
