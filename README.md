# Sable Canvas

**Windows x64 · 0.6.5+canvas.7**

A Rust browser with movable panes. Keep a reference page beside your work, group related tabs in a pane, or drag one out to make a new pane. The desktop shell uses native Windows controls. Web pages use WebView2 or the optional Servo engine.

[Build and packaging](BUILD.md) · [Verification](QA.md) · [廣東話使用指南](Windows/qa/Start-Here.txt) · [Components](Windows/THIRD-PARTY.md)

## Using Canvas

| To | Action |
| --- | --- |
| Switch panes | Click an inactive pane once to select it. The next click reaches its page. |
| Use a floating panel | An extension or browser panel can cover the edge of a neighboring pane. Click inside the panel to use it. Once it closes, that edge selects the pane again. |
| Reorder a whole pane | Drag the name in the bottom bar. Its tabs move together. Hover over the arrows to reach hidden positions. |
| Move one tab | Drag its top title into another pane, or down into its own page to split it out. |
| Go back | Use the browser button or mouse side button. When a child tab has no earlier history, Back selects its opener. |
| Refocus a page | Click the selected bottom title again. This rechecks visibility, suspension and focus while keeping the current document. |
| Adjust video | Use the selected title's playback buttons. **Volume → Show video bar** or **Hide video bar** overrides detection for this document. |

## Canvas 7

A drag stays with the page where it started, even when the pointer crosses another pane. Interrupted title and divider gestures are cancelled before the next click. Escape reaches a web dialog when browser controls do not need the key. Video buttons use the visible HTML video on the page, with no site-specific styles or host list. Embedded or protected players may still need their own controls.

The release workflow can remember an existing installation and replace its files after testing. Keep the same shortcut. Save drafts, close Canvas and Play normally, then reopen to use the new code. Builds use the existing Canvas profile. A service may still require a fresh sign-in.

## Source and updates

The repository contains the Windows source, browser fixtures and release tools. Build outputs, browser profiles, pairing data, keys and local installation paths are excluded. Packaging requires the pinned offline runtime described in [BUILD.md](BUILD.md).

Run `pwsh -NoProfile -File ./tools/Release.ps1 -StageOnly` to produce a local kit with no installation. For a previously bound local release directory, run the same command without `-StageOnly` to test and apply an upgrade. The app does not download or install code from the repository.
