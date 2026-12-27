# Sable

A Windows browser with a native Rust interface, a separate web game window and an Android companion. The browser keeps tab groups between launches and loads a restored page only when selected. A blank start page needs no web renderer.

Windows 用 Rust 原生介面，Chromium 做主力，亦可以按網站選 Servo。開過嘅分頁同群組會自動保留。獨立嘅 Sable Play 可以切換 Focus、AFK 同 Pause。Android 版可以同電腦同步書籤同指定分頁。

![Sable for Windows in OLED mode](docs/windows.png)

## Start on Windows

Extract the entire Windows ZIP. Keep the DLL and the `servo` directory beside the two executables. The app uses the installed [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) for Chromium.

| Open | What it does |
| --- | --- |
| `Sable.exe` | Regular browsing with groups, saved tabs, imports, extensions and phone sync |
| `Sable Play.exe` | One Chromium page for a game, with independent cookies, storage and resource controls |
| `Sable Transfer` | An optional unpacked extension to load in the Chromium browser you are leaving |

The glass appearance uses static gradients and edge highlights. OLED mode keeps large areas of the Windows interface black, dims inactive controls and requests dark pages. Websites can choose their own colors. Android uses a fixed dark theme.

## Tabs and engines

- Select the group name in the top left or press **Ctrl+G**. Create a group, move the current tab, or save a copy. **Ctrl+S** saves the current group's web links. Reopening a saved group creates a new copy.
- **Ctrl+T**, **Ctrl+W** and **Ctrl+Tab** operate on the current group. Middle-click closes a tab. Open tabs, their URLs and the selected tab survive a restart. Unsaved forms, page history and video positions may be lost.
- **Ctrl+Shift+M** opens engine settings. **On** uses Chromium for all pages. **Off** closes Sable's ordinary Chromium views and uses the bundled experimental Servo shell. A separate Play window remains independent.
- **Auto** favors Chromium for media, web apps, unknown URLs and active extensions. A small set of public documentation and article routes can use Servo if there is enough free memory. Sable also considers the existing renderer, failed Servo starts and previous Chromium use. Changing engines manually from Servo to Chromium marks that exact host as a compatibility preference. **Reset site** clears the hint. Explicit per-site choices take priority in Auto.
- Routing happens when Sable opens a page. Following a link inside a live page keeps its engine. The app does not switch an active game, video or form in response to memory pressure.
- Memory saver hides inactive Chromium views and requests suspension after 45 seconds, skipping audible pages. **••• → Unload other tabs** keeps their URLs and releases inactive pages. Save work first.
- Servo is a preview. Use Chromium for accounts and complex websites. Use the outer Sable tab strip for saved sessions. Each Servo shell has its own controls. Sable reads its active address through the Windows accessibility interface and restores the last valid address it observed. Separate inner tabs and uncommitted edits are not a saved session.

## Full screen

- On a loaded Chromium page, choose the four-corner icon beside the address or press **F11**. The page fills the current monitor. Press **Esc** or **F11** to return. Move the pointer to the top center to reveal **Exit full screen**. This button also works when an embedded renderer owns the keyboard.
- In Play, open the profile menu and turn on **Start games in full screen** to enter automatically after opening or restoring a game. This is off by default. Switching manually to AFK or Pause leaves full screen. The game stays loaded.
- Sable restores the previous window size or maximized state. Changing the site's origin brings the browser controls back. Choosing the normal browser full screen command in Servo hides the Sable frame while the embedded shell keeps its own controls.
- On Android choose **••• → Full screen**. Use the Back button or gesture to return to the same page. A full-screen video inside a full-screen page exits first.

## Sable Play

![Play performance profiles](docs/play.png)

Select **Play** in the main toolbar to move the current URL into a single-page window. The original tab is unloaded. Moving a URL does not transfer form data, live game state or sign-in cookies. A new login may be required. Play blocks extra windows and does not load regular browser extensions.

| Profile | Behavior |
| --- | --- |
| Focus | Visible page, normal memory target and audio |
| AFK | Hidden page, low memory target and optional mute. Sable does not explicitly suspend the page. |
| Pause | Hidden and muted. Requests WebView2 suspension of scripts and animation. |

Use **Ctrl+Shift+A** to toggle AFK. Auto AFK defaults to off. Choose minimization or one or five minutes away from the window. Only automatic AFK switches return to Focus automatically. A game can pause or disconnect when hidden. Running both windows costs additional memory since Play has its own Chromium processes. No system-wide priority or graphics settings are changed.

## Bring data from another browser

**Bookmarks only** — Export bookmarks as HTML in your other browser. Sable for Windows also accepts a selected Chromium `Bookmarks` JSON file and Google history JSON containing a `Browser History` array.

**More categories** — In your other Chromium browser, open the extensions manager, enable developer mode and select **Load unpacked**. Choose `Sable Transfer` from the Windows ZIP or `transfer` in this repository. Open the extension, choose categories and select **Review transfer**. Grant only the permissions you want. Save the local JSON file. Remove the extension when finished.

The exporter supports bookmarks and folder paths, open windows and tab groups, recently closed pages, history, reading list and top sites, subject to the source browser's APIs. It excludes private windows and non-web URLs. Passwords, cookies, payment data, active sign-in sessions and extension settings are outside this transfer.

On Windows press **Ctrl+Shift+B** and **Choose file**. Review the counts and toggle categories. Open and recently closed tabs are copied to saved groups without opening pages. **Ctrl+H** searches local imports. A folder path, pinned flag or group color is metadata where the destination has no equivalent control. Library bookmarks can sync if selected. Other imported data stays local. Clear removes the local index and imported engine hints. Separate copies in Library or saved groups must be removed separately.

To load a trusted page extension in Sable itself, open a Chromium page and choose **••• → Extensions → Load unpacked**. Select the directory containing `manifest.json` and keep that folder in place. Reload the page after changing an extension. Sable does not provide Chrome Web Store installation or Chrome toolbar popups. An extension can read or change browsing data according to its permissions.

## Android and Wi-Fi sync

<p align="center">
  <img src="docs/phone-start.png" alt="Android browser start page" width="255">
  <img src="docs/phone-imports.png" alt="Local imported links on Android" width="255">
</p>

Install the locally signed APK on Android 8 or later. Web content uses the Android system WebView with cleartext traffic disabled. Tap the tab count to switch groups and reopen saved sets. Inactive tabs retain addresses and scroll offsets while their WebViews are released. Some dynamic pages may reposition themselves when reloaded.

1. Connect the PC and phone to the same private network. Select **Sync** on Windows.
2. On Android choose **Library → Scan to sync**, scan the QR code and confirm the PC address. The camera is used only for scanning.
3. The code expires in two minutes or after a successful connection. Generate a new code for each sync. A firewall, VPN or client isolation can block a connection.

Sync merges bookmarks and links deliberately added to **Shared tabs** in both directions, including deletions. Keep device clocks accurate. It does not send the full session or history. The library allows 2,000 records including deletion markers and 2 MiB per transfer. Each exchange uses a short-lived TLS server with a pinned certificate fingerprint and single-use random token. Keep the QR code private.

On Android, **Library → Import** reads a Sable Transfer JSON file directly into a local searchable index. The row menu can add a link to Library or save a folder as a group of up to 500 pages. Both platforms accept up to 100,000 imported records and 64 MiB. URLs and titles may contain private information. Keep transfer files private and delete them when finished.

## Build from source

Use Windows x64, PowerShell 7.4 or newer and Git. From the repository root, run the following in PowerShell.

```powershell
pwsh -NoProfile -File ./scripts/Build.ps1 -Fetch
pwsh -NoProfile -File ./scripts/Android.ps1 -Fetch
```

The initial Windows build fetches a project-local Rust GNU toolchain, LLVM-MinGW, locked crate dependencies and Servo. Scripts check the pinned downloads. Omit `-Fetch` for subsequent offline builds. The Android script uses JDK 17 or newer and the Android SDK platform and build tools 36.x. It can use Android Studio's bundled JDK, or set `JAVA_HOME` and `ANDROID_HOME` explicitly.

Outputs are under `dist`. Keep the generated `.tools/signing` directory private and back it up securely if you need to update the same Android installation. The Windows executable is unsigned. Runtime data lives under `%LOCALAPPDATA%\Sable` with an independent `Play` subfolder. Local records and transfers contain plain-text URLs.

See [testing and measured limits](docs/TESTING.md), the [bilingual quick guide](Getting%20Started.txt) and [component notices](THIRD-PARTY.md).
