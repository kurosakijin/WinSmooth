<div align="center">

# WinSmooth v1

**A modular Rust desktop for Windows 11.**

Run a new desktop and taskbar together, or choose individual apps.

[![Latest release](https://img.shields.io/github/v/release/kurosakijin/WinSmooth?label=release)](https://github.com/kurosakijin/WinSmooth/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/kurosakijin/WinSmooth/total)](https://github.com/kurosakijin/WinSmooth/releases)
[![Installer build](https://github.com/kurosakijin/WinSmooth/actions/workflows/release.yml/badge.svg)](https://github.com/kurosakijin/WinSmooth/actions/workflows/release.yml)
![Windows 11 x64](https://img.shields.io/badge/Windows_11-x64-0078d4)
[![License](https://img.shields.io/badge/license-GPLv3-6554c0)](LICENSE)

**[Website](https://kurosakijin.github.io/WinSmooth/)** · **[Download WinSmooth.exe](https://github.com/kurosakijin/WinSmooth/releases/latest/download/WinSmooth.exe)** · [Install](#install) · [Feature gallery](#feature-gallery) · [Updates and recovery](#updates-and-recovery) · [Support](#support) · [Credits](#credits)

![Floating taskbar](docs/images/tray-bar.png "Monitor system resources, reach pinned apps and control media from the floating taskbar.")

</div>

## About

WinSmooth brings the [WinRust](https://github.com/HuhDept/WinRust) tools and the [Smooth](https://github.com/fursonek/smooth) taskbar together in one installer. The full shell handles sign-in, desktop icons, Start, window switching and folders with `explorer.exe` stopped. It keeps the Windows system file intact.

For a smaller change, start with **File manager**. It opens Explorer as a standalone app while you keep your current desktop. You can come back to setup later and add the shell.

## Install

1. Download [WinSmooth.exe](https://github.com/kurosakijin/WinSmooth/releases/latest/download/WinSmooth.exe) on Windows 11 x64. Save your work and keep a copy of the installer somewhere you can open from Task Manager.
2. Run setup and approve the Windows administrator prompt. Point to a component to review its effects. Use the gear beside **Notepad, Calculator & co.** to choose individual tools.
3. For the full desktop, select **Explorer replacement** and **Smooth taskbar** together. Review the selected components, apply the changes and follow any sign-in or restart prompt.

![WinSmooth setup](docs/images/setup.png "Choose components, add individual apps later or restore the Windows desktop using the same installer.")

> [!IMPORTANT]
> **Review the system changes first.** File search disables Windows Search, which can affect Outlook and other apps. Task Manager and selected WinTools redirect Windows commands system-wide. Explorer replacement also changes InventorySvc and service grouping. **Reduce background activity** changes services and policies.
>
> **Remove apps** is optional and irreversible through WinSmooth. It removes selected bundled apps for existing and future users. Make a backup before choosing it.

### WinPaint

[Download WinPaint for Windows x64](https://github.com/kurosakijin/WinPaint/releases/latest/download/WinPaint-windows-x64.zip) · [See Paint and Studio in action](https://kurosakijin.github.io/WinPaint/)

A separate portable drawing app by Asheparte. Sketch, paint layered PSDs, lay out manga panels and animate with onion skin. WinPaint works with or without the WinSmooth shell and updates independently.

## Feature gallery

Open any screenshot for the full image or [search the interactive gallery](https://kurosakijin.github.io/WinSmooth/#apps). Shell previews use sample data. The controls and devices shown depend on your installation.

[Desktop and windows](#desktop-and-windows) · [Files and search](#files-and-search) · [Capture and performance](#capture-and-performance) · [Apps and settings](#apps-and-settings)

### Desktop and windows

<table>
<tr>
<td width="50%" valign="top">
<a href="docs/images/start.png"><img src="docs/images/start.png" width="100%" alt="Start in WinSmooth"></a>
<p><strong>Start</strong><br>Pin favorites and browse the folders from your Start Menu. Search for an installed app by name.</p>
</td>
<td width="50%" valign="top">
<a href="docs/images/settings-bar.png"><img src="docs/images/settings-bar.png" width="100%" alt="Taskbar in WinSmooth"></a>
<p><strong>Taskbar</strong><br>Choose a Windows 11, 10, 8 or Smooth Start button, or supply a custom bitmap. Unlock the bar to move it, then lock it in place.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/images/tray-quick.png"><img src="docs/images/tray-quick.png" width="100%" alt="Quick Settings in WinSmooth"></a>
<p><strong>Quick Settings</strong><br>Open with <kbd>Win</kbd> + <kbd>A</kbd>. Select a dot to switch pages. Tray icons wrap into rows below volume.</p>
</td>
<td width="50%" valign="top">
<a href="docs/images/sound.png"><img src="docs/images/sound.png" width="100%" alt="Sound in WinSmooth"></a>
<p><strong>Sound</strong><br>Select an output device and adjust volume from the taskbar.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/images/wifi.png"><img src="docs/images/wifi.png" width="100%" alt="Wi-Fi in WinSmooth"></a>
<p><strong>Wi-Fi</strong><br>See nearby networks and manage the current connection.</p>
</td>
<td width="50%" valign="top">
<a href="docs/images/bluetooth.png"><img src="docs/images/bluetooth.png" width="100%" alt="Bluetooth in WinSmooth"></a>
<p><strong>Bluetooth</strong><br>Check paired devices and connection status from the Bluetooth tile.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/images/notes.png"><img src="docs/images/notes.png" width="100%" alt="Notifications in WinSmooth"></a>
<p><strong>Notifications</strong><br>Review alerts, dismiss individual items or clear the list from the bottom of the panel.</p>
</td>
<td width="50%" valign="top">
<a href="docs/images/month.png"><img src="docs/images/month.png" width="100%" alt="Calendar in WinSmooth"></a>
<p><strong>Calendar</strong><br>Click the clock to browse dates in a separate panel.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/images/switcher.png"><img src="docs/images/switcher.png" width="100%" alt="Window switcher in WinSmooth"></a>
<p><strong>Window switcher</strong><br>Use <kbd>Alt</kbd> + <kbd>Tab</kbd> to move between open windows.</p>
</td>
<td width="50%" valign="top">
<a href="docs/images/task-view.png"><img src="docs/images/task-view.png" width="100%" alt="Task View in WinSmooth"></a>
<p><strong>Task View</strong><br>Use <kbd>Win</kbd> + <kbd>Tab</kbd> for an overview of windows and virtual desktops. Snap layouts help arrange windows across displays.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/images/widget-network.png"><img src="docs/images/widget-network.png" width="100%" alt="Network activity in WinSmooth"></a>
<p><strong>Network activity</strong><br>See upload and download rates alongside recent activity.</p>
</td>
<td width="50%" valign="top">
<a href="docs/images/widget-cpu.png"><img src="docs/images/widget-cpu.png" width="100%" alt="Resource widgets in WinSmooth"></a>
<p><strong>Resource widgets</strong><br>Follow processor activity, memory pressure and free space without opening Task Manager.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/images/clips.png"><img src="docs/images/clips.png" width="100%" alt="Clipboard in WinSmooth"></a>
<p><strong>Clipboard</strong><br>Revisit copied items and pin the ones you reuse.</p>
</td>
<td width="50%" valign="top">
<a href="docs/images/player.png"><img src="docs/images/player.png" width="100%" alt="Now playing in WinSmooth"></a>
<p><strong>Now playing</strong><br>See artwork and control a compatible media session from the taskbar.</p>
</td>
</tr>
</table>

### Files and search

<table>
<tr>
<td width="50%" valign="top">
<a href="docs/images/explorer.png"><img src="docs/images/explorer.png" width="100%" alt="Explorer in WinSmooth"></a>
<p><strong>Explorer</strong><br>Open folders with <kbd>Win</kbd> + <kbd>E</kbd>. Use tabs, breadcrumbs, previews, Recycle Bin and file transfers. Remote connections support FTP and SFTP. Synced cloud folders depend on your provider.</p>
</td>
<td width="50%" valign="top">
<a href="docs/images/rx-results.png"><img src="docs/images/rx-results.png" width="100%" alt="Search inside Explorer in WinSmooth"></a>
<p><strong>Search inside Explorer</strong><br>Type in the right-hand field and choose a folder, drive or all drives. Matching files appear below. <kbd>Ctrl</kbd> + <kbd>L</kbd> edits the folder path on the left.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/images/view.png"><img src="docs/images/view.png" width="100%" alt="Folder Options in WinSmooth"></a>
<p><strong>Folder Options</strong><br>Choose thumbnails, hidden files, check boxes, compact rows, extensions and search behavior.</p>
</td>
<td width="50%" valign="top">
<a href="docs/images/rx-menu.png"><img src="docs/images/rx-menu.png" width="100%" alt="File actions in WinSmooth"></a>
<p><strong>File actions</strong><br>Copy paths, compress files and reach installed extensions such as WinRAR. Take ownership asks for approval on eligible items.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/images/search.png"><img src="docs/images/search.png" width="100%" alt="Search and Run in WinSmooth"></a>
<p><strong>Search and Run</strong><br>Find apps from Start. The optional NTFS file search opens with <kbd>Alt</kbd> + <kbd>Space</kbd> and includes a Run dialog.</p>
</td>
<td width="50%" valign="top">
<a href="docs/images/disk.png"><img src="docs/images/disk.png" width="100%" alt="Disk analysis in WinSmooth"></a>
<p><strong>Disk analysis</strong><br>Select an NTFS drive to scan its contents and explore space use by folder or treemap. Reading the volume requires administrator access.</p>
</td>
</tr>
</table>

### Capture and performance

<table>
<tr>
<td width="50%" valign="top">
<a href="docs/images/gaming.png"><img src="docs/images/gaming.png" width="100%" alt="Game Bar in WinSmooth"></a>
<p><strong>Game Bar</strong><br>Press <kbd>Win</kbd> + <kbd>G</kbd> over a game, app or desktop. Choose <strong>Window</strong> to record a single window with audio from its app and child processes, or <strong>Display</strong> for the full monitor and default audio output. If your game mutes itself after Alt+Tab, enable background audio in the game to keep recording its sound. Set resolution, frame rate, bitrate and encoder under Gaming. Installing Game Bar disables Windows Game DVR for your account. Uninstall restores the previous capture flags. If Windows asks which app should open <code>ms-gamingoverlay</code>, select <strong>WinSmooth Game Bar</strong> and choose <strong>Always</strong>.</p>
</td>
<td width="50%" valign="top">
<a href="docs/images/gaming-performance.png"><img src="docs/images/gaming-performance.png" width="100%" alt="Benchmark in WinSmooth"></a>
<p><strong>Benchmark</strong><br>Watch CPU, GPU and memory graphs and compare average and peak usage. Available counters depend on the hardware and drivers.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/images/shot.png"><img src="docs/images/shot.png" width="100%" alt="Screen snip in WinSmooth"></a>
<p><strong>Screen snip</strong><br>Use <kbd>Win</kbd> + <kbd>Shift</kbd> + <kbd>S</kbd> to select a screen region for the clipboard.</p>
</td>
<td width="50%" valign="top">
<a href="docs/images/task-manager.png"><img src="docs/images/task-manager.png" width="100%" alt="Task Manager in WinSmooth"></a>
<p><strong>Task Manager</strong><br>Use <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>Esc</kbd> to search processes, inspect performance, manage startup apps or run a task.</p>
</td>
</tr>
</table>

### Apps and settings

<table>
<tr>
<td width="50%" valign="top">
<a href="docs/images/defaults.png"><img src="docs/images/defaults.png" width="100%" alt="Settings in WinSmooth"></a>
<p><strong>Settings</strong><br>Manage display, sound, connectivity, personalization, accessibility and updates. Choose how Explorer opens music, videos, pictures and documents. Windows still controls system-wide default associations.</p>
</td>
<td width="50%" valign="top">
<a href="docs/images/shortcuts.png"><img src="docs/images/shortcuts.png" width="100%" alt="Shortcuts in WinSmooth"></a>
<p><strong>Shortcuts</strong><br>Find a global or in-app command, change its key combination or reset the defaults.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/images/notepad.png"><img src="docs/images/notepad.png" width="100%" alt="Notepad in WinSmooth"></a>
<p><strong>Notepad</strong><br>Work across tabs with a formatting toolbar and a status bar for position, zoom, line endings and encoding.</p>
</td>
<td width="50%" valign="top">
<a href="docs/images/calculator.png"><img src="docs/images/calculator.png" width="100%" alt="Calculator in WinSmooth"></a>
<p><strong>Calculator</strong><br>Switch between standard, scientific and programmer modes or convert units. Widen the window to keep your calculation history beside the keypad.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/images/photos-gallery.png"><img src="docs/images/photos-gallery.png" width="100%" alt="Photo Viewer in WinSmooth"></a>
<p><strong>Photo Viewer</strong><br>Browse a folder with the filmstrip, zoom, rotate and start a slide show.</p>
</td>
<td width="50%" valign="top">
<a href="docs/images/media-app.png"><img src="docs/images/media-app.png" width="100%" alt="Player in WinSmooth"></a>
<p><strong>Player</strong><br>Build music and video libraries, browse albums and artists, and seek through local media. Codec availability varies by format.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/images/tube-redesign.png"><img src="docs/images/tube-redesign.png" width="100%" alt="WinTube in WinSmooth"></a>
<p><strong>WinTube</strong><br>Search YouTube, paste a link and browse subscriptions, playlists, history and downloads. Online features depend on YouTube.</p>
</td>
<td width="50%" valign="top">
<a href="docs/images/clean-redesign.png"><img src="docs/images/clean-redesign.png" width="100%" alt="WinClean in WinSmooth"></a>
<p><strong>WinClean</strong><br>Review reclaimable space before cleaning. Inspect installed apps, startup entries, services and optional system changes.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/images/defender.png"><img src="docs/images/defender.png" width="100%" alt="Defender in WinSmooth"></a>
<p><strong>Defender</strong><br>Open protection, firewall and device security controls. Microsoft Defender continues to provide protection.</p>
</td>
<td width="50%" valign="top">
<a href="docs/images/reg.png"><img src="docs/images/reg.png" width="100%" alt="Registry Editor in WinSmooth"></a>
<p><strong>Registry Editor</strong><br>Navigate by path or tree, search for a key and compare value names, types and data side by side. The preview uses sample values.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/images/devices.png"><img src="docs/images/devices.png" width="100%" alt="Device Manager in WinSmooth"></a>
<p><strong>Device Manager</strong><br>Choose a hardware category to compare device status. Open <a href="docs/images/device-details.png">device details</a> to inspect the driver, copy hardware information or manage the device from Actions.</p>
</td>
<td width="50%" valign="top">
<a href="docs/images/events.png"><img src="docs/images/events.png" width="100%" alt="Event Viewer in WinSmooth"></a>
<p><strong>Event Viewer</strong><br>Filter a log by severity, source, event ID or text. See the totals for matching events and switch between the message and its XML.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<a href="docs/images/device-details.png"><img src="docs/images/device-details.png" width="100%" alt="Device details in WinSmooth"></a>
<p><strong>Device details</strong><br>Inspect the driver, copy hardware information and manage a device from the Actions menu.</p>
</td>
<td width="50%" valign="top">
<a href="docs/images/disk-management.png"><img src="docs/images/disk-management.png" width="100%" alt="Disk Management showing sample volumes and a partition map"></a>
<p><strong>Disk Management</strong><br>Compare volume capacity and free space, then inspect the partition map. This preview uses sample volumes.</p>
</td>
</tr>
</table>

WinTools also includes a notification utility.

## Updates and recovery

- **Update** from setup to refresh installed components. With automatic updates enabled, the hourly `WinRust-update` task runs the installed updater directly, even when `explorer.exe` is stopped. Choose automatic installation or a notification first. WinSmooth verifies the signed manifest and installer digest before applying a download.
- **Remove WinSmooth** from setup to restore the Windows shell. Removal cannot recover deleted files or packages removed by cleanup.
- **If the desktop is unavailable**, press <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>Esc</kbd>, select **Run new task** and enter the full path to your saved installer. You can also run `explorer.exe` to open Windows Explorer.
- **WinSmooth Recovery** lets you start the taskbar, rescue files in Explorer, read logs in Notepad and open Task Manager, Control Panel or Command Prompt. Open setup to update or remove WinSmooth.

![WinSmooth Recovery](docs/images/recovery.png "Open files, view logs, start the taskbar or run setup if the desktop becomes unavailable.")

## Build from source

On Windows x64 with Rust, MSVC build tools and the Windows SDK, keep the repository directories together. From the repository root in PowerShell, run [the installer build script](WinRust/scripts/build-all.ps1).

```powershell
.\WinRust\scripts\build-all.ps1
```

The local installer is `WinRust\target\release\plugin-launcher.exe`. The [release workflow](.github/workflows/release.yml) publishes it as `WinSmooth.exe` with `manifest.txt` and `manifest.sig`.

## Support

If WinSmooth makes your desktop more useful, you can help fund development and testing.

<a href="https://ko-fi.com/a4_asheparte"><img src="https://storage.ko-fi.com/cdn/kofi2.png?v=3" height="36" alt="Buy me a coffee on Ko-fi"></a>

## Credits

WinSmooth is maintained by [kurosakijin](https://github.com/kurosakijin). This release includes modified versions of the following projects.

- [WinRust](https://github.com/HuhDept/WinRust) by Lemxy, HuhDept and contributors provides the desktop, file manager, utilities and installer. [MIT notice](WinRust/LICENSE-MIT) · [Apache 2.0 notice](WinRust/LICENSE-APACHE)
- [Smooth](https://github.com/fursonek/smooth) by fursonek and contributors provides the taskbar and shell panels. [GPL v3 notice](smooth/LICENSE)
- **WinTube** adapts [Stream Tube Desktop](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop/tree/2468493e86e70fa14d23c27f92e32deb1de17172) by Avaneesh Inamdar ([MIT notice](apps/WinTube/LICENSE)).
- **WinClean** adapts [SysCleanX](https://github.com/htmnsrc/SysCleanX/tree/a2c079f94164bd6396b5677e3f30ae53a1aeb75d) by Hitman ([MIT notice](apps/WinClean/LICENSE)).

WinSmooth maintains the Windows interfaces, shell integration and update packaging for these forks. Modified December 31, 2026.

## License

The combined WinSmooth distribution is available under the [GNU General Public License v3](LICENSE). The original projects retain their respective copyright notices and licenses linked above.
