# WinSmooth

[Download WinSmooth.exe for Windows 11 x64](https://github.com/kurosakijin/WinSmooth/releases/latest/download/WinSmooth.exe)

Work in progress. Installing the desktop replacement changes your Windows shell. To restore the Windows desktop, open the installer and select **Remove WinSmooth**.

## Credits and licensing

WinSmooth is maintained by [kurosakijin](https://github.com/kurosakijin). This distribution includes modified versions of [WinRust](https://github.com/HuhDept/WinRust) by Lemxy, HuhDept and contributors, and [Smooth](https://github.com/fursonek/smooth) by fursonek and contributors. Modified December 29, 2026.

The combined distribution is available under [GPL v3](LICENSE). The original [WinRust MIT](WinRust/LICENSE-MIT), [Apache 2.0](WinRust/LICENSE-APACHE) and [Smooth GPL v3](smooth/LICENSE) notices are included.

WinTube adapts [Stream Tube Desktop](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop/tree/2468493e86e70fa14d23c27f92e32deb1de17172) by Avaneesh Inamdar ([MIT notice](apps/WinTube/LICENSE)). WinClean adapts [SysCleanX](https://github.com/htmnsrc/SysCleanX/tree/a2c079f94164bd6396b5677e3f30ae53a1aeb75d) by Hitman ([MIT notice](apps/WinClean/LICENSE)). WinSmooth maintains the Windows interfaces, shell integration and update packaging for both forks.

To build the installer from source on Windows with Rust and the MSVC build tools, run [build-all.ps1](WinRust/scripts/build-all.ps1) in PowerShell. Keep `WinRust` and `smooth` side by side.
