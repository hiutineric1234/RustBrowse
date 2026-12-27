# Extending Sable

The Windows host owns the tab model and native controls. WebView2 and Servo render pages. The Android browser owns a separate session and uses Android WebView. Only the two entry kinds in the shared library cross devices.

## Add a Windows tool

A command has a stable ID for shortcut preferences and a serialized `Tool` name for pins. The menu, toolbar and shortcut editor use the catalog in [commands.rs](../src/commands.rs). For example, the volume tool has this entry.

```rust
Volume, Playback, "volume", "Video volume", "sound", A::Show(P::Volume), Some(with_shift(0x59));
```

1. Reuse a typed `Action` where possible. For a new action, add it to [state.rs](../src/state.rs) and handle it in `App::do_action`. Put the actual work in a module under `src/state` or in a platform-independent Rust type.
2. Add a catalog row. Use `Main` for the root or choose `Tabs`, `Playback`, `Library`, `View` or `Extensions`. `Settings` keeps tools available for pins and key bindings without crowding the popup. `Shortcut` is for actions with no menu item. Use `None` for a tool without a default key. Keep the ID and serialized name stable across releases. Check for existing labels and icons before adding new drawing code.
3. Use [tools.rs](../src/tools.rs) for state-dependent labels and pin availability. Use `Tool::defaults` only to change first-run pins. Existing users keep their own order. Keyboard assignment and conflict handling live in [keys.rs](../src/keys.rs).
4. Decide which contexts can use the feature. Private windows accept the actions in `Action::in_private`. Review inline Play, Isolated Play and Chromium Off separately. Hiding a button alone does not block a keyboard command.
5. Place persistent preferences in the owned window in [settings.rs](../src/settings.rs) and [ui/preferences.rs](../src/ui/preferences.rs). It has its own input, scrolling and hit targets. For a new page, connect its `Panel` to [ui.rs](../src/ui.rs) or an existing submodule. Use the native popup host for a floating control. Register clickable areas with the same action used by the shortcut.
6. Exercise the action through the public command path. Include an old preferences file, a disabled context and at least one failure path. Run the [test matrix](TESTING.md).

### Keep controls recognizable at different widths

- [Toolbar layout](../src/ui/toolbar.rs) reserves hit areas first. Measure optional labels with the same canvas font used to paint them. A label should have a short useful name even when the menu has room for a longer description. Keep text settings separate from website zoom.
- [Hints](../src/hints.rs) uses a single owned Windows tooltip. The [mouse relay](https://learn.microsoft.com/en-us/windows/win32/controls/ttm-relayevent) sends messages only for browser controls. Keep the UTF-16 buffer alive until the tool is removed. Read the active shortcut from the command table and use `adjacent_space` for both the hover destination and the click.
- Keep space arrows outside the compact rail's hover trigger. A move onto the arrow must leave the click target in place. Use the same row constants for tab placement, scroll limits, drag previews and drop positions.
- Chromium icons come from the current [WebView2 favicon API](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_15). A navigation invalidates the old request. Keep the first usable small icon for that navigation. The GDI+ bitmap owns a live stream until it is disposed. Older runtimes, sleeping pages and Servo can use the letter badge. Avoid issuing separate network requests for icons.

## Follow a navigation

| Responsibility | Where to start |
| --- | --- |
| Decide a renderer for a new address | [router.rs](../src/router.rs) |
| Create a tab, select it or change its renderer | [state/navigation.rs](../src/state/navigation.rs) |
| Handle WebView2 events | [chromium.rs](../src/chromium.rs) and `App::event` |
| Open a website-requested child tab | [state/child.rs](../src/state/child.rs) |
| Install and display extension actions | [state/extensions.rs](../src/state/extensions.rs) |
| Edit groups and Spaces | [state/groups.rs](../src/state/groups.rs), [state/organize.rs](../src/state/organize.rs) and [ui/organizer.rs](../src/ui/organizer.rs) |
| Order tabs, recognize a drag and paint its destination | [state/rail.rs](../src/state/rail.rs), [state/drag.rs](../src/state/drag.rs) and [ui/rail.rs](../src/ui/rail.rs) |
| Request the display during a visible Focus session | [player/display.rs](../src/player/display.rs) and [state/playback.rs](../src/state/playback.rs) |
| Lay out and resize live panes | [split.rs](../src/split.rs) and [state/panes.rs](../src/state/panes.rs) |
| Transition between Play, AFK and browsing | [state/playback.rs](../src/state/playback.rs) |
| Start and dock a separate Play process | [state/game.rs](../src/state/game.rs) and [ui/dock.rs](../src/ui/dock.rs) |
| Apply a CPU limit to the Play process family | [player/budget.rs](../src/player/budget.rs) |
| Handle default browser registration and web links | [default_browser.rs](../src/default_browser.rs) |
| Apply user-confirmed changes | [state/confirmation.rs](../src/state/confirmation.rs) |
| Submit the shared address and search field | [edit.rs](../src/edit.rs) |
| Store or recover open tabs and snapshots | [state/persistence.rs](../src/state/persistence.rs) and [session.rs](../src/session.rs) |

The global Chromium Off switch overrides all ordinary tab choices. Otherwise, a tab override takes priority over a website rule. Auto applies exact host rules and starts Chromium for an unconfigured site. A failed Servo startup in Auto may fall back before the new page is attached. A live navigation stays in its current renderer. Avoid replaying requests across renderers. A URL alone cannot reproduce a form submission or the JavaScript context.

WebView2 callbacks enqueue events on the UI thread. The window dispatcher handles one event at a time. Native dialogs can run a nested message loop. Avoid holding the event queue borrow or a library lock while running a dialog or a COM callback.

- An environment epoch rejects startup callbacks after Chromium is turned off.
- A view ticket follows one controller. Closing or replacing the view invalidates its ticket. A tab index can change when another tab closes.
- Each WebView2 navigation has an ID. Accept completion only for the active ID. Keep redirects in that navigation together. Audio callbacks have a separate request number.
- Website child windows use the original request, a fresh controller in the same profile and a deferral completed on success, failure or cancellation. Never navigate that controller before handing it to WebView2. See [Microsoft's new-window contract](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2newwindowrequestedeventargs).
- Extension inventory requests, popup controls and ordinary web tabs have separate identities. Only the current inventory can remove missing pins. The action document must belong to an installed extension. Opening an outside destination from the extension panel requires a native click.
- The address bar uses a single plain-text Rich Edit control with TSF. Let the IME finish composing before reading the submission. Check focus and pending edits before replacing address text. Test middle insertion, selected text and Unicode input. Avoid host-specific spelling rules and timers for key ordering.

## Keep visible pages independent

- Share the visual order between painting, Ctrl+Tab and drop resolution. Use tab IDs for queued user actions, view tickets for renderer callbacks and ordinals only in the persisted layout. Captured pointer motion updates a preview. A drop resolves both endpoints against the current Space before moving any controller.
- A new tab may belong to a different group than the page that opened it. Retain the source tab ID in memory across engine changes. Closing the active tab prefers a visible split sibling, then a live opener or its source tab within the same Space. Background closes preserve the address edit and selected controller.
- The legacy group name `Main` represents loose tabs. A named group has one header per Space. Keep style metadata optional for older profiles. Opening a saved copy resolves naming collisions and starts expanded.
- The session store owns one saved library. Pass live tabs and layout separately to `Store::flush`. Return the saved vector to the store before propagating any I/O error. Complete pending imports only after an atomic session write succeeds.
- A Space owns a layout tree with up to four leaves. Use stable tab IDs while the window is open. Convert them to session indices only when saving. Prune Play leaves and collapse empty branches. Loading a session must never launch another process for Play.
- Divide one logical rectangle for layout, painting and hit testing. Convert shared edges into physical pixels at the window DPI. Dragging changes one branch. A visible sibling stays eligible for input and is excluded from unloading. Test a tall window, a compact sidebar, mixed engines and repeated F10 transitions.
- Launch Play with its own profile and attempt to create its Windows Job Object before initializing WebView2. The ordinary browser stays outside the job. Verify the runtime process belongs to the job before reporting support. A failed limit must never apply to a regular browser process.
- The Play process changes its own parent. Check the other window, executable, process, DPI context and final parent. Post asynchronous notifications. Revalidate the source when a launch succeeds. Reject a stale acknowledgement after a navigation. Detach before the browser closes. If a game is busy, keep the browser open and report why.
- A visible Focus game owns a single pair of [Windows power requests](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-powersetrequest). The owner releases both when the page hides or the option is disabled. Wait for interactive resume after manual sleep.
- The Play settings in the browser edit the same file as the separate game. Hold the per-profile lock, reread the latest values, update the requested field, then atomically replace the file. Notify the other window to reload from disk. The inline player keeps its own preferences.

### Search and recover tabs

[Search](../src/state/finder.rs) ranks existing tab IDs across the window. Reading titles and filtered addresses must never start a renderer. Recheck the ID when activating a result, expand its group and use the normal tab selection path. The popup reads the committed field again on Enter so a pending text-change event cannot submit the previous search.

[Undo](../src/state/closed.rs) records user closes as single batches. Each batch has neighboring IDs, group metadata and an optional regular split. Restore with fresh IDs and remap anchors in older batches. Avoid replacing a changed layout or an edited replacement tab. Keep the stack out of session JSON, private windows and dedicated Play. Drop the oldest complete batches above 32 actions or 512 links, retaining the latest group intact.

### Report game usage

[The usage popup](../src/state/usage.rs) uses the existing scheduling loop. Start sampling when visible and clear pending results and the sampling baseline on hide. The separate Play process enumerates its own environment and returns only counters, flags and mode to a verified Sable window. The browser skips its parked source tab.

For in-tab games, map [WebView2 extended process information](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2environment13) to [main frame IDs](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_20) by following [frame parents](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2frameinfo2). Mark overlapping renderers as shared. Give an unavailable reading if attribution fails.

[The Windows sampler](../src/player/usage.rs) checks creation times before comparing CPU counters. It deduplicates PIDs per row. Use [private working set](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex2) when available. Label the older private commit fallback separately. Keep partial results distinct from a measured zero.

## Respect the data boundary

| Store | Ownership and recovery |
| --- | --- |
| `Preferences.json` and `Play.json` | Missing files get defaults. An unreadable original is preserved. Add optional fields with compatible defaults. |
| `Session.json` | Active index, tab choices, spaces, regular split layouts and named snapshots. Keep hidden renderers unloaded during restore. The browser never stores a form body here. |
| `Imported.json` | Local transfer archive. Read the source in a worker and review categories before committing. Ordinary profile discovery uses a small file allowlist. |
| `PendingGroups.json` | Import journal for the saved snapshots. The digest ties new journal records to the corresponding published archive. Recovery is idempotent and preserves the current open tabs. |
| `Library.json` | Bookmarks and shared tab entries only. Confirm removals against the exact selected version. A separate import option can copy bookmarks into this store. |
| `WebView2` | Runtime-owned browsing profile. The regular and isolated Play roots are distinct. A disposable private window needs a confirmed InPrivate controller. |

Windows file updates stage unique files on the destination volume, flush and replace the destination. Archive publication and the optional library copy are separate operations. Report a partial success if the library write fails after local import. A consumed import preview cannot be applied a second time.

Android's `Tabs` merges edits to open pages and saved groups under the same lock. Browser callbacks may still run while the import activity edits saved groups. `WindowStack` retains only the chain of live openers needed to return from a site-created child. The child must display its own address. See [Android's new-window guidance](https://developer.android.com/reference/android/webkit/WebChromeClient#onCreateWindow(android.webkit.WebView,%20boolean,%20boolean,%20android.os.Message)). Keep private session state memory-only. Changes to the address format should be tested against [WebLinks.java](../android/app/src/main/java/app/sable/companion/WebLinks.java) and [model.rs](../src/model.rs) together.

## Sync invariants

A new pairing starts a short-lived listener. The phone verifies the advertised address and certificate fingerprint before sending the single-use token. Frames have a four-byte big-endian length and a 2 MiB cap. Validate version, item count and contents before writing. A queued exchange checks cancellation after acquiring the library lock.

Merge by `(kind, url)`. Compare timestamp, deletion marker and UTF-8 title in that order. A deletion wins a timestamp tie. Keep tombstones so an older phone cannot restore a deleted entry. The desktop commits before sending its reply. The phone acknowledges after saving its own merged data. If the acknowledgement is lost, a fresh pairing can retry the exchange without duplicating entries.

## Test profiles and packaging

Use the debug probe or the dedicated Android test emulator for synthetic sites and accounts. Never place real profiles, QR payloads, signing material, personal exports or credentials in the repository. The Windows ZIP is built from an allowlist. The Android build stages classes and assets in a fresh directory for each run. Only the disposable test APK contains the probe activities.
