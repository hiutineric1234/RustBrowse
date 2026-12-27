# Extending Sable

The Windows host owns the tab model and native controls. WebView2 and Servo render pages. The Android browser owns a separate session and uses Android WebView. Only the two entry kinds in the shared library cross devices.

## Add a Windows tool

A command has a stable ID for shortcut preferences and a serialized `Tool` name for pins. The menu, toolbar and shortcut editor use the catalog in [commands.rs](../src/commands.rs). For example, the volume tool has this entry.

```rust
Volume, Main, "volume", "Video volume", "sound", A::Show(P::Volume), Some(with_shift(0x59));
```

1. Reuse a typed `Action` where possible. For a new action, add it to [state.rs](../src/state.rs) and handle it in `App::do_action`. Put the actual work in a module under `src/state` or in a platform-independent Rust type.
2. Add a catalog row. Choose `Main`, `Extensions`, `Both` or `Shortcut`. Use `None` for a tool without a default key. Keep the ID and serialized name stable across releases. Check for existing labels and icons before adding new drawing code.
3. Use [tools.rs](../src/tools.rs) for state-dependent labels and pin availability. Use `Tool::defaults` only to change first-run pins. Existing users keep their own order. Keyboard assignment and conflict handling live in [keys.rs](../src/keys.rs).
4. Decide which contexts can use the feature. Private windows accept the actions in `Action::in_private`. Review inline Play, Isolated Play and Chromium Off separately. Hiding a button alone does not block a keyboard command.
5. For a new page, connect its `Panel` to [ui.rs](../src/ui.rs) or an existing submodule. Use the native popup host for a floating control. Register clickable areas with the same action used by the shortcut.
6. Exercise the action through the public command path. Include an old preferences file, a disabled context and at least one failure path. Run the [test matrix](TESTING.md).

## Follow a navigation

| Responsibility | Where to start |
| --- | --- |
| Decide a renderer for a new address | [router.rs](../src/router.rs) |
| Create a tab, select it or change its renderer | [state/navigation.rs](../src/state/navigation.rs) |
| Handle WebView2 events | [chromium.rs](../src/chromium.rs) and `App::event` |
| Open a website-requested child tab | [state/child.rs](../src/state/child.rs) |
| Install and display extension actions | [state/extensions.rs](../src/state/extensions.rs) |
| Transition between Play, AFK and browsing | [state/playback.rs](../src/state/playback.rs) |
| Apply user-confirmed changes | [state/confirmation.rs](../src/state/confirmation.rs) |
| Submit the shared address and search field | [edit.rs](../src/edit.rs) |
| Store or recover open tabs and snapshots | [session.rs](../src/session.rs) |

Auto starts Chromium for an unconfigured host. An explicit Servo choice is scoped to the exact host. A failed Servo startup in Auto may fall back before the new page is attached. A live navigation stays in its current renderer. Avoid replaying requests across renderers. A URL alone cannot reproduce a form submission or the JavaScript context.

WebView2 callbacks enqueue events on the UI thread. The window dispatcher handles one event at a time. Native dialogs can run a nested message loop. Avoid holding the event queue borrow or a library lock while running a dialog or a COM callback.

- An environment epoch rejects startup callbacks after Chromium is turned off.
- A view ticket follows one controller. Closing or replacing the view invalidates its ticket. A tab index can change when another tab closes.
- Each WebView2 navigation has an ID. Accept completion only for the active ID. Keep redirects in that navigation together. Audio callbacks have a separate request number.
- Website child windows use the original request, a fresh controller in the same profile and a deferral completed on success, failure or cancellation. Never navigate that controller before handing it to WebView2. See [Microsoft's new-window contract](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2newwindowrequestedeventargs).
- Extension inventory requests, popup controls and ordinary web tabs have separate identities. Only the current inventory can remove missing pins. The action document must belong to an installed extension. Opening an outside destination from the extension panel requires a native click.
- The address bar uses a single plain-text Rich Edit control with TSF. Let the IME finish composing before reading the submission. Check focus and pending edits before replacing address text. Test middle insertion, selected text and Unicode input. Avoid host-specific spelling rules and timers for key ordering.

## Respect the data boundary

| Store | Ownership and recovery |
| --- | --- |
| `Preferences.json` and `Play.json` | Missing files get defaults. An unreadable original is preserved. Add optional fields with compatible defaults. |
| `Session.json` | Active index, tab links and named snapshots. Keep inactive renderers unloaded during restore. The browser never stores a form body here. |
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
