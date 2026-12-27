# Sable

Sable is a native Rust browser for Windows. Its start page, vertical tabs and menus need no web renderer. Organize tabs in Spaces, resize up to four live panes and choose a renderer for each tab. Play runs a game in a separate Chromium profile and can dock beside a normal tab. The Android companion shares bookmarks and selected links over a local network.

Windows 版可以分組、儲存分頁、建立 Spaces 同自由調較最多四格分割畫面。撳 **Play** 會獨立開遊戲，想左邊打機、右邊瀏覽就揀 **Split view → Play on the left**。撳 **••• → Settings** 開獨立設定視窗，可以改搜尋器、外觀、效能、遊戲限制、工具列同快捷鍵。[搬移指南](Transfer%20guide.html) 亦隨 Windows 版附送。

**Windows 0.6.0**　左下角 Space 名兩邊嘅 **‹ ›** 可以直接切換工作區。撳名稱開清單，撳 **+** 新增。頂部放大鏡可以搜尋所有 Space 嘅分頁。按 **Ctrl+Shift+T** 可以重開啱啱關咗嘅分頁或群組。

![Sable with vertical tabs, home shortcuts and a space switcher at bottom left](docs/windows.png)

## Start on Windows

Extract the complete Windows ZIP and run `Sable.exe`. Keep the DLL, the `servo` directory, the transfer guide and the optional `Sable Transfer` folder together. Chromium uses the installed [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). Close older builds normally before opening this version. The regular profile and the separate Play profile keep their existing data.

- **Home** defaults to Google. Choose the search label to switch to DuckDuckGo, Bing or Brave Search. Use **Add site** to make a shortcut. **Edit sites** changes its name, address and order. These choices stay on the device.
- **Menu** (•••) groups tools into **Tabs and spaces**, **Play and media**, **View**, **Library and sync** and **Extensions**. Pin a tool from a category or from **Settings → Toolbar**. The puzzle icon opens the extension folder.
- **••• → Settings** opens a separate window. **General** controls search, engine defaults and home shortcuts. [**Appearance**](docs/appearance.png) controls OLED, compact tabs, **Larger browser text** and **Show tool names**. The last two start on, including after an upgrade. They leave page zoom unchanged. Narrow windows keep icons when labels no longer fit. Hover over a button for its name and assigned shortcut. **Performance** covers memory saver and unloading. **Data and sync** collects import, local history, pairing and extension management.
- **Settings → General → Default browser → Windows** registers the current executable for this user and opens Windows Default apps. Select Sable for HTTP and HTTPS there. Keep the extracted folder in a stable location. Repeat this step after moving it. To remove the registration, first choose another default browser, then run `Sable.exe --unregister-browser` from that folder.
- **Settings → Shortcuts** lets you click a command and press a new combination. Esc cancels, Delete clears and Reset restores one binding. Conflicts are reported before saving. Buttons work without shortcuts. The keys in this guide are defaults.
- **OLED** dims inactive controls, uses black backgrounds and requests dark pages. Sites can choose their own colors. The glass effect uses static gradients and highlights. Android uses a fixed dark theme.

<p align="center">
  <img src="docs/tools.png" alt="Grouped tools menu and Settings" width="268">
  <img src="docs/shortcuts.png" alt="Keyboard shortcut editor waiting for a new shortcut" width="550">
</p>

## Tabs, groups and Spaces

The sidebar shows loose tabs and every group in the current Space. Dragging a tab keeps the same page, sign-in and engine.

![Grouped tabs alongside two live pages in a split](docs/tab-groups.png)

想將分頁搬入「影片」？捉住左邊嘅分頁標題，拖到紫色組名，見到 **Add to 影片** 就放手。亦可以右擊分頁，喺 **Move tab** 直接揀「影片」。要移出就右擊揀 **Remove from group**。

1. Choose **New group**, enter a name and select a color. This adds one blank tab. To group a page you already have open, right-click its tab, enter the name and choose **Create group**.
2. Drag another tab onto the colored heading to add it. Drop above or below a tab to set its position. Drag a group heading to move all its tabs together. Pinned tabs stay first within their group.
3. Drag a tab over **Drop here to ungroup** or the empty area below the list to take it out. You can also right-click the tab and select a destination or **Remove from group**. Hold near either edge to scroll. Esc or releasing outside the sidebar cancels the drag.
4. Click a heading to collapse or expand it. **+** adds a tab inside that group. **•••** opens the name, color, save, ungroup and close controls. **Ungroup** keeps the pages open. Closing the group asks for confirmation.
5. **Ctrl+G** opens the group switcher. **Ctrl+S** saves a copy of the group's web addresses. Open **Saved groups** to bring back a copy in any Space. Blank tabs are omitted from saved copies.

<p align="center">
  <img src="docs/move-tab.png" alt="Right-click a tab and choose the destination under Move tab" width="395">
  <img src="docs/edit-group.png" alt="Open a group heading's menu to rename, recolor, save or ungroup" width="395">
</p>

**Ctrl+T** opens an ungrouped tab. **Ctrl+Tab** cycles through this Space. **Ctrl+W** closes the selected tab. Closing a new tab returns to its source when available, with visible split panes taking priority. Middle-click closes the tab under the pointer. On restart Sable restores group order, colors, collapsed headings, selected tabs and regular split positions. Visible panes load first. Form contents, navigation history and playback positions may be lost.

Use the sidebar icon or **Ctrl+Shift+E** to collapse the sidebar. Hover over the compact strip to see titles and drag tabs, then move away to hide them. The website keeps its width. **Settings → Appearance → Expand on hover** controls this behavior.

### Switch spaces and find a tab

- **‹** and **›** beside the space name at bottom left switch immediately. The last and first spaces connect. Hover to see the destination. When there is only one space, use **+** to add another. In the compact sidebar the arrows sit below the layers icon. Both directions accept custom keys under **Settings → Shortcuts**.
- Click the **space name** or **layers icon**, or press **Ctrl+Shift+J**, to open the list. Click a name to return to its last tab and split. **Move tab** sends the selected tab there instead. Regular spaces share sign-ins and extensions. Removing a space keeps its tabs and numbers conflicting group names.
- Click the **magnifying glass with the tab count** or press **Ctrl+Shift+F**. Search across spaces with any combination of title, address, group and space. For example, `Personal 影片` finds that group in Personal. Searching leaves sleeping tabs asleep and omits URL queries and fragments. Select with **↑** or **↓**, press **Enter** to jump or **Esc** to cancel. Incognito searches only its own window.

<p align="center">
  <img src="docs/spaces-switcher.png" alt="Switch by space name or move a tab with a separate button" width="357">
  <img src="docs/search-tabs.png" alt="Search tabs by title, address, group and space" width="450">
</p>

### Recover a closed tab or group

**Ctrl+Shift+T** or **Menu → Tabs and spaces → Reopen closed tab / group** restores the most recent close. Repeat for older entries. Closing a group counts as one action. Sable returns it to its space with group color, pin order and per-tab engine choices. An unchanged regular split can regain its missing pane.

The undo list lives only in the current regular window and clears on exit. Incognito and the dedicated Play window keep no undo list. Temporary or recognized sign-in links can reopen as blank tabs. A restored address loads a fresh page, so forms and playback may reset. Use **Save group** to keep a copy across restarts.

<p align="center">
  <img src="docs/spaces.png" alt="Moving an existing tab between two spaces" width="387">
  <img src="docs/tab-engine.png" alt="Choosing an engine just for the current tab" width="340">
</p>

## Split view

![Four real web views with independently resized dividers](docs/split.png)

1. Choose the split icon beside **New tab**, **••• → Tabs and spaces → Split view** or **Ctrl+Shift+D**.
2. Pick **Add right** or **Add below**, then choose another open tab in the current Space or **New pane**. Repeat for up to four panes.
3. Drag a divider. **Grid**, **Rotate**, **Swap** and **Balance** rearrange the panes. Use a pane title to select it. Clicking a Chromium page also selects it and updates the address bar.
4. Use **×** on a pane header to remove it from the split while keeping the tab. **Exit split** returns to one page. Regular panes and divider positions survive restart. Play can be docked again when needed.

## Engines and compatibility

- Select the engine button or press **Ctrl+Shift+M**. Under **This tab only**, choose **Chromium**, **Servo** or **Use default**. Other tabs keep their choices, even on the same site. A change may reload the page. **Try in a new tab instead**, when available, keeps the original open.
- **Browser defaults → Auto** starts Chromium for compatibility. A **Website rule** applies to the exact host. **Reset site** clears it. **Chromium by default** ignores website rules and respects individual tab choices. **Turn off Chromium** is global for regular tabs. Select **Auto** to enable Chromium again. The separate Play window has its own runtime.
- Live links keep the page's engine. Memory pressure never switches a running game, video or form to another renderer. A failed Servo startup can fall back to Chromium while it is enabled.
- Servo is experimental and uses temporary storage. A renderer switch opens the address without transferring cookies or active logins. Use Chromium for sign-ins, media and extensions. Sable reads the active Servo address through Windows accessibility. Separate inner tabs and uncommitted edits in the Servo shell are outside session restore.
- A website popup opened from a user gesture can use the original WebView2 request, including forms and communication with its opener. Play keeps clicked links in a temporary stack and restores the game alone. Blank popup pages, common popup sign-in callbacks and links over 4 KiB reopen as empty tabs. Session restore never resubmits a form body.
- Memory saver requests suspension after 45 seconds for eligible hidden pages. It skips visible split panes, audible pages and the opener of the active popup. **Settings → Performance → Unload background tabs** lets you review before releasing inactive pages. Save work first.

## Full screen and borderless windows

- **F10** or **••• → View → Borderless window** hides the frame while keeping a resizable window. Move to the top center and drag the address area to reposition it. Drag an edge to resize. Press F10 or Esc to leave. Sable keeps the visible window bounds after a move or resize. An untouched maximized window returns maximized.
- On a loaded Chromium page, choose the four-corner icon beside the address or press **F11**. The page fills the current monitor. Press **Esc** or **F11** to return. Move the pointer to the top center to reveal **Exit full screen**. This button also works when an embedded renderer owns the keyboard.
- In Play, open the profile menu and turn on **Start games in full screen** to enter automatically after opening or restoring a game. This is off by default. Switching manually to AFK or Pause leaves full screen. The game stays loaded.
- Changing the site's origin brings the browser controls back. Choosing the normal browser full screen command in Servo hides the Sable frame while the embedded shell keeps its own controls.
- On Android choose **••• → Full screen**. Use the Back button or gesture to return to the same page. A full-screen video inside a full-screen page exits first.

## Sable Play

![A separate Play process docked to the left of an ordinary browser page](docs/play-left.png)

**Play** or **Ctrl+Shift+P** opens the current web address in its own window, normally borderless. If Play is already running, Sable brings it back without replacing the game. The Play profile has its own cookies and Chromium processes. Sign in separately if needed. It receives the link alone. Once Play loads, Sable tries to suspend the original Chromium page if it is still the selected, unchanged source. Select that tab to resume it.

Choose **Split view → Play on the left** to start or dock Play. The left pane counts toward the four-pane limit. Use the pop-out icon or **Exit split** to return the game to its own window. Closing the browser also lets the game continue separately. **••• → Play and media → In-tab profiles** keeps the original Chromium page and sign-in when that is more important than process isolation.

![Play window settings](docs/settings-play.png)

遊戲保持亮屏預設開啟。撳 **Settings → Play window → Keep screen on** 可以切換。畫面見到遊戲，而且用緊 **Focus**，就算喺右邊分頁打字，左邊遊戲仍可保持亮屏。切換 **AFK**、**Pause**、隱藏或最小化遊戲之後，就會跟返 Windows 原有設定。

Choose [**Focus**, **AFK** or **Pause**](docs/play.png) in the game window. In borderless and full screen, move to the top center to reveal the controls. **Settings → Play window** and the game's own controls share CPU, AFK and display settings. Auto caps the Play process group at 75% when active, 25% in the background and 10% in AFK or Pause. Manual limits are 75%, 50%, 25% and Off. Windows job support is required. Regular tabs and in-tab profiles stay outside this limit.

| Profile | Behavior |
| --- | --- |
| Focus | Visible game, normal memory target and audio, with the option to keep the display on |
| AFK | Hidden page, low memory target and optional mute. Sable does not explicitly suspend the page. |
| Pause | Hidden and muted. Requests WebView2 suspension of scripts and animation. |

**Keep screen on** defaults to On. While a game is visible in **Focus**, Sable asks Windows to prevent idle display timeout and system sleep. The request ends when you minimize or hide the game, enter AFK or Pause, or leave Play. The option is in **Settings → Play window** and the game's profile controls. In-tab profiles keep their own setting. [Windows power requests](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-powersetrequest) leave the power plan unchanged and respect manual sleep.

Use **Ctrl+Shift+A** to toggle AFK. Auto AFK defaults to off. Choose minimization or one or five minutes away from the window. Auto AFK returns to Focus when you come back. Manual AFK stays on until you change it. A game can pause or disconnect when hidden. Running the isolated window alongside the browser costs extra memory because the isolated profile has its own Chromium processes. GPU, DWM, memory and network resources remain shared. The CPU limit cannot guarantee frame rate or responsiveness.

### Check CPU and memory

Open **Menu → Play and media → Game usage**. Inside Play, use **CPU / RAM**, **Usage** or the waveform icon. The panel samples while visible, roughly every two seconds. The first CPU result needs two readings. Pin **Game usage** from the menu to keep it on the toolbar.

| Row | What it measures |
| --- | --- |
| Dedicated | The separate Play host and its WebView2 processes, including any game popups |
| In tab | Renderer processes associated with that game, including its child frames when available |
| Shared | A renderer also serves other tabs. Its counters include them. Adding shared rows can double count. |

CPU is a percentage of the machine's logical processor capacity. **RAM** is private resident memory. **Commit** marks a fallback that can include paged-out memory. A partial or unavailable reading can occur when a process exits or the installed runtime lacks frame information. Normal tabs are not listed as games.

![A Focus game and an AFK tab in the game usage panel](docs/game-usage.png)

### AFK timer

Move to the top center in borderless or full screen and click the **stopwatch**. A docked game has the same icon. In a framed window, choose **Focus → AFK timer**. Choose **5m**, **15m**, **30m**, **1h** or use the hours, minutes and seconds controls for any duration from one second to 99:59:59.

![AFK timer with separate hours, minutes, seconds, volume and repeat controls](docs/afk-timer.png)

- **Start AFK** hides the game immediately. When the countdown ends, Play resumes **Focus** in the same page and plays the selected alert. A minimized window stays minimized. If you are using another tab or the other side of a split, your selection and keyboard focus stay there.
- **Resume now** ends AFK early. **Stay AFK** cancels the countdown and keeps the page hidden. **Edit timer → Restart timer** replaces the countdown. Closing the editor with **Keep timer** leaves its original deadline in place.
- **Settings → Play window → AFK timer** saves defaults for standalone and docked Play without starting a countdown. The in-tab version remembers its own choices. Starting a timer also saves that selection for next time. A running timer keeps its own duration and sound until you restart it. Closing the game cancels it.
- The two alerts come from Window Toolbar. **Wood** defaults to 80% with three plays. Choose **Glass** or **Off**, adjust the volume and click **Repeat** for one, two or three plays. **Preview** and **Stop** let you check the sound. **Mute in AFK** only affects the game. The alert uses the current Windows output and respects its volume and mute state.

遊戲視窗撳 **Focus → AFK timer**，或者喺頂部控制列撳秒錶。揀好時間後撳 **Start AFK**，即刻進入 AFK，到鐘自動恢復 Focus 同響提示音。**Resume now** 提早恢復，**Stay AFK** 取消倒數後繼續掛機。

## Private browsing

Use **Ctrl+Shift+N** for an Incognito window. A new private tab in the same window shares that private session. Sable creates a disposable directory, requires a WebView2 InPrivate controller, and keeps the tabs and site data separate from regular browsing. Import, sync, extensions, saved groups and Servo are unavailable there. Close the complete window to end the session. Downloads, activity visible to websites and networks, and files left by an abnormal shutdown can outlive the window.

## Music and video

![The floating music player, with optional volume boost](docs/music.png)

Choose **••• → Play and media → Music player** to open local audio files. The queue lasts for this window. **Video volume** adjusts compatible media on the active Chromium page. Both controls start at 100%. Enable **Boost** to raise the limit to 500%. Start low, especially with headphones. Loud audio can distort. Reset returns to 100%. Neither control changes the system mixer.

Start media playback first. Encrypted, cross-origin, site-managed or embedded players may be unavailable. Some pages need a click to unlock Web Audio. Navigation resets the page control. Adjust the level again when a site replaces the player.

## Bring data from another browser

Press **Ctrl+Shift+B** and select **Setup guide** to open the bilingual offline guide. You can also open `Transfer guide.html` beside the executable.

**On the same PC** — Select **Find browsers**, choose a regular Chrome, Edge, Brave, Vivaldi or Chromium profile, and review the available bookmark, history and top-site counts. Source files are opened read-only. Close the source browser and retry if files are busy. Import one profile at a time.

**Bookmarks only** — Export bookmarks as HTML in your other browser. Sable for Windows also accepts a selected Chromium `Bookmarks` JSON file and Google history JSON containing a `Browser History` array.

**More categories** — In your other Chromium browser, open the extensions manager, enable developer mode and select **Load unpacked**. Choose `Sable Transfer` from the Windows ZIP or `transfer` in this repository. Open the extension, choose categories and select **Review transfer**. Grant only the permissions you want. Save the local JSON file. Remove the extension when finished.

The exporter supports bookmarks and folder paths, open windows and tab groups, recently closed pages, history, reading list and top sites, subject to the source browser's APIs. It excludes private windows and non-web URLs. Passwords, cookies, payment data, active sign-in sessions and extension settings are outside this transfer.

On Windows press **Ctrl+Shift+B** and **Choose file**. Review the counts and toggle categories. Open and recently closed tabs are copied to saved groups without opening pages. **Ctrl+H** searches local imports. On new tab-group imports Sable maps supported group colors to its palette and keeps the selected tab and pin flags. Folder paths stay in the local archive. Library bookmarks can sync if selected. Other imported data stays local. Clear removes the local index and leaves site engine settings intact. Separate copies in Library or saved groups must be removed separately.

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

1. Connect the PC and phone to the same private network. Select **••• → Library and sync → Sync phone** on Windows.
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

Outputs are under `dist`. Run `pwsh -NoProfile -File ./scripts/Verify.ps1` to check the ZIP, APK and matching `.apk.idsig` file and write `dist/SHA256SUMS.txt`. For a regular phone install, use the APK. Add `-Stage` to both build commands and the verification command to test outputs under `target` before updating `dist`.

Keep the generated `.tools/signing` directory private and back it up securely if you need to update the same Android installation. The Windows executable is unsigned. Runtime data lives under `%LOCALAPPDATA%\Sable` with an independent `Play` subfolder. Local records and transfers contain plain-text URLs.

See [testing and measured limits](docs/TESTING.md), the [bilingual quick guide](Getting%20Started.txt) and [component notices](THIRD-PARTY.md).
