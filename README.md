# Sable

Sable is a native Rust browser for Windows. The start page, vertical tabs and menus need no web renderer. Open a website to start Chromium or the experimental Servo shell. Play a game in the current tab or use a separate sign-in profile. The Android browser shares bookmarks and selected links over a local network.

Windows 版用 Rust 原生介面。左邊直排分頁可以分組同儲存，重開時只載入揀中嘅分頁。首頁可以加網站，工具列可以釘選常用功能。按 **••• → Keyboard shortcuts**，再撳功能同按新組合鍵就可以改快捷鍵。[搬移指南](Transfer%20guide.html) 亦隨 Windows 版附送。

![Sable with vertical tabs, search and editable home shortcuts](docs/windows.png)

## Start on Windows

Extract the complete Windows ZIP and run `Sable.exe`. Keep the DLL, the `servo` directory, the transfer guide and the optional `Sable Transfer` folder together. Chromium uses the installed [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). Close older builds normally before opening this version. The regular profile and the separate Play profile keep their existing data.

- **Home** defaults to Google. Choose the search label to switch to DuckDuckGo, Bing or Brave Search. Use **Add site** to make a shortcut. **Edit sites** changes its name, address and order. These choices stay on the device.
- **•••** lists tools. Select the pin beside a tool to show it on the top bar, or select it again to remove it. The puzzle icon opens the extensions folder.
- **Keyboard shortcuts** lets you click a command and press a new combination. Esc cancels, Delete clears and Reset restores one binding. Conflicts are reported before saving. The keys in this guide are defaults.
- **OLED** dims inactive controls, uses black backgrounds and requests dark pages. Sites can choose their own colors. The glass effect uses static gradients and highlights. Android uses a fixed dark theme.

<p align="center">
  <img src="docs/tools.png" alt="Scrollable tools list with individual pins" width="268">
  <img src="docs/shortcuts.png" alt="Keyboard shortcut editor waiting for a new shortcut" width="550">
</p>

## Tabs and engines

- The left sidebar shows tabs in the current group. Collapse or expand it with the sidebar icon or **Ctrl+Shift+E**. It also compacts automatically on narrow windows.
- Select the group name in the top left or press **Ctrl+G**. Create a group, move the current tab, or save a copy. **Ctrl+S** saves the current group's web links. Reopening a saved group creates a new copy.
- **Ctrl+T**, **Ctrl+W** and **Ctrl+Tab** operate on the current group. Middle-click closes a tab. Open tabs, their URLs and the selected tab survive a restart. Unsaved forms, page history and video positions may be lost.
- **Ctrl+Shift+M** opens engine settings. **On** uses Chromium for all pages. **Off** closes Sable's ordinary Chromium views and uses the bundled experimental Servo shell. A separate Play window remains independent.
- **Auto** uses Chromium unless you explicitly choose Servo for that exact host. Subdomains have their own choices. Failed Servo starts in Auto fall back to Chromium until you choose Servo again or restart. **Reset site** returns to the default. Imported history and available RAM never decide where a link opens.
- Routing happens when Sable opens a page. Following a link inside a live page keeps its engine. The app does not switch an active game, video or form in response to memory pressure.
- Website popups triggered by a user gesture can open a tab in the same group. Sable hands WebView2 the original request so forms and sign-in pages can communicate with the opening tab. Play stays on a single page. Blank popups, common authentication callbacks in popup tabs and links over 4 KiB reopen as empty tabs. Sable never saves or replays a submitted form body in its session file.
- Memory saver hides inactive Chromium views and requests suspension after 45 seconds, skipping audible pages and the opener of the current popup. **••• → Unload other tabs** keeps their URLs and releases inactive pages. Save work first.
- Servo is a preview. Use Chromium for accounts and complex websites. Use the outer Sable tab strip for saved sessions. Each Servo shell has its own controls. Sable reads its active address through the Windows accessibility interface and restores the last valid address it observed. Separate inner tabs and uncommitted edits are not a saved session.

## Full screen and borderless windows

- **F10** or **••• → Borderless window** hides the frame while keeping a resizable window. Move to the top center and drag the address area to reposition it. Drag an edge to resize. Press F10 or Esc to leave.

- On a loaded Chromium page, choose the four-corner icon beside the address or press **F11**. The page fills the current monitor. Press **Esc** or **F11** to return. Move the pointer to the top center to reveal **Exit full screen**. This button also works when an embedded renderer owns the keyboard.
- In Play, open the profile menu and turn on **Start games in full screen** to enter automatically after opening or restoring a game. This is off by default. Switching manually to AFK or Pause leaves full screen. The game stays loaded.
- Sable restores the previous window size or maximized state. Changing the site's origin brings the browser controls back. Choosing the normal browser full screen command in Servo hides the Sable frame while the embedded shell keeps its own controls.
- On Android choose **••• → Full screen**. Use the Back button or gesture to return to the same page. A full-screen video inside a full-screen page exits first.

## Sable Play

![Play performance profiles](docs/play.png)

Select **Play** or press **Ctrl+Shift+P** on a Chromium tab to keep the same live page, sign-in and game state. Other tabs stay in the browser. Select **Browser** to return. A Servo page needs to reload in Chromium first.

**••• → Isolated Play** or `Sable.exe --play` uses a second window and a dedicated profile. Moving a URL to this window can require signing in again. Only the address transfers. This window blocks extra windows and does not load regular extensions.

| Profile | Behavior |
| --- | --- |
| Focus | Visible page, normal memory target and audio |
| AFK | Hidden page, low memory target and optional mute. Sable does not explicitly suspend the page. |
| Pause | Hidden and muted. Requests WebView2 suspension of scripts and animation. |

Use **Ctrl+Shift+A** to toggle AFK. Auto AFK defaults to off. Choose minimization or one or five minutes away from the window. Only automatic AFK switches return to Focus automatically. A game can pause or disconnect when hidden. Running the isolated window alongside the browser costs extra memory because the isolated profile has its own Chromium processes. No system-wide priority or graphics settings are changed.

## Private browsing

Use **Ctrl+Shift+N** for an Incognito window. A new private tab in the same window shares that private session. Sable creates a disposable directory, requires a WebView2 InPrivate controller, and keeps the tabs and site data separate from regular browsing. Import, sync, extensions, saved groups and Servo are unavailable there. Close the complete window to end the session. Downloads, activity visible to websites and networks, and files left by an abnormal shutdown can outlive the window.

## Music and video

![The floating music player, with optional volume boost](docs/music.png)

Choose **••• → Music player** to open local audio files. The queue lasts for this window. **Video volume** adjusts compatible media on the active Chromium page. Both controls start at 100%. Enable **Boost** to raise the limit to 500%. Start low, especially with headphones. Loud audio can distort. Reset returns to 100%. Neither control changes the system mixer.

Start media playback first. Encrypted, cross-origin, site-managed or embedded players may be unavailable. Some pages need a click to unlock Web Audio. Navigation resets the page control. Adjust the level again when a site replaces the player.

## Bring data from another browser

Press **Ctrl+Shift+B** and select **Setup guide** to open the bilingual offline guide. You can also open `Transfer guide.html` beside the executable.

**On the same PC** — Select **Find browsers**, choose a regular Chrome, Edge, Brave, Vivaldi or Chromium profile, and review the available bookmark, history and top-site counts. Source files are opened read-only. Close the source browser and retry if files are busy. Import one profile at a time.

**Bookmarks only** — Export bookmarks as HTML in your other browser. Sable for Windows also accepts a selected Chromium `Bookmarks` JSON file and Google history JSON containing a `Browser History` array.

**More categories** — In your other Chromium browser, open the extensions manager, enable developer mode and select **Load unpacked**. Choose `Sable Transfer` from the Windows ZIP or `transfer` in this repository. Open the extension, choose categories and select **Review transfer**. Grant only the permissions you want. Save the local JSON file. Remove the extension when finished.

The exporter supports bookmarks and folder paths, open windows and tab groups, recently closed pages, history, reading list and top sites, subject to the source browser's APIs. It excludes private windows and non-web URLs. Passwords, cookies, payment data, active sign-in sessions and extension settings are outside this transfer.

On Windows press **Ctrl+Shift+B** and **Choose file**. Review the counts and toggle categories. Open and recently closed tabs are copied to saved groups without opening pages. **Ctrl+H** searches local imports. A folder path, pinned flag or group color is metadata where the destination has no equivalent control. Library bookmarks can sync if selected. Other imported data stays local. Clear removes the local index and leaves site engine settings intact. Separate copies in Library or saved groups must be removed separately.

## Extensions and Bitwarden

The key icon opens Bitwarden setup. Review the permissions and select **Download and install** to install the [official Bitwarden Edge package](https://github.com/bitwarden/clients/releases/tag/browser-v2026.11.2) into the regular Sable profile. Sable verifies the pinned size and SHA-256 before extraction. Sign in inside the extension popup. Skip the optional default password manager prompt if needed. External destinations appear in the popup header for confirmation.

For other extensions, choose the puzzle icon, **Load unpacked** and a trusted directory containing `manifest.json`. Keep it in place. Reload pages after changing extensions. Pin compatible popup actions from the extensions folder, or open **Manage extensions** to disable or remove one.

Extensions can access browsing data according to their permissions. Updates are manual. Sable hosts supported manifest popup documents in a dedicated WebView2 control. Chrome Web Store installation, full Chrome toolbar APIs, autofill, browser integration and passkeys may be unavailable. Use a supported full browser for features that need them.

## Android and Wi-Fi sync

<p align="center">
  <img src="docs/phone-start.png" alt="Android browser start page" width="255">
  <img src="docs/phone-imports.png" alt="Local imported links on Android" width="255">
</p>

Install the locally signed APK on Android 8 or later. Web content uses the Android system WebView with cleartext traffic disabled. Tap the tab count to switch groups and reopen saved sets. Inactive tabs retain addresses and scroll offsets while their WebViews are released. Some dynamic pages may reposition themselves when reloaded.

Use **Add site** on the start page or **••• → Add to home** on an open page. Hold a shortcut to edit, move or remove it. The search selector is local to the device. **•••** also offers full screen, music playback and video volume. Boost for local audio depends on the device's audio effects.

On Android 9 or later, **••• → Incognito** starts a dedicated process with a fresh WebView directory. Use **End** to discard its tabs and return to your regular page. An interrupted cleanup is retried the next time a private window opens. Older Android releases only offer regular browsing.

1. Connect the PC and phone to the same private network. Select **••• → Sync phone** on Windows.
2. On Android choose **Library → Scan to sync**, scan the QR code and confirm the PC address. The camera is used only for scanning.
3. The code expires in two minutes or after a successful connection. Generate a new code for each sync. A firewall, VPN or client isolation can block a connection.

Sync merges bookmarks and links deliberately added to **Shared tabs** in both directions, including deletions. Keep device clocks accurate. It does not send the full session or history. The library allows 2,000 records including deletion markers and 2 MiB per transfer. Each exchange uses a short-lived TLS server with a pinned certificate fingerprint and single-use random token. Keep the QR code private.

On Android, **Library → Import** reads a Sable Transfer JSON file directly into a local searchable index. The row menu can add a link to Library or save a folder as a group of up to 500 pages. Both platforms accept up to 100,000 imported records and 64 MiB. URLs and titles may contain private information. Keep transfer files private and delete them when finished.

See the [development guide](docs/DEVELOPMENT.md) for the command catalog, storage boundaries and browser event handling. The [test notes](docs/TESTING.md) describe the checks and their limits.

## Build from source

Use Windows x64, PowerShell 7.4 or newer and Git. From the repository root, run the following in PowerShell.

```powershell
pwsh -NoProfile -File ./scripts/Build.ps1 -Fetch
pwsh -NoProfile -File ./scripts/Android.ps1 -Fetch
```

The initial Windows build fetches a project-local Rust GNU toolchain, LLVM-MinGW, locked crate dependencies and Servo. Scripts check the pinned downloads. Omit `-Fetch` for subsequent offline builds. The Android script uses JDK 17 or newer and the Android SDK platform and build tools 36.x. It can use Android Studio's bundled JDK, or set `JAVA_HOME` and `ANDROID_HOME` explicitly.

Outputs are under `dist`. Keep the generated `.tools/signing` directory private and back it up securely if you need to update the same Android installation. The Windows executable is unsigned. Runtime data lives under `%LOCALAPPDATA%\Sable` with an independent `Play` subfolder. Local records and transfers contain plain-text URLs.

See [testing and measured limits](docs/TESTING.md), the [bilingual quick guide](Getting%20Started.txt) and [component notices](THIRD-PARTY.md).
