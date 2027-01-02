<p align="center">
  <img src="docs/img/poi-logo.png" alt="POI logo" width="120">
</p>

<h1 align="center">POI: Porting Over Interpreter</h1>

<p align="center">
  A Windows launcher and compatibility runtime for running an Xbox Series title on PC, made by <b>Nate</b> (<a href="https://github.com/NateNeverTooLate">NateNeverTooLate</a>).<br>
  The interface adopts NVIDIA green, AMD red or Intel blue from your graphics card.
</p>

---

## What is POI?

POI runs an Xbox Series game on a Windows PC from a copy you supply. It translates the console's GPU work to Direct3D 12 and provides the system services the game expects. Around that sits a launcher that installs the needed runtimes, checks your PC, prepares shaders and applies settings.

> **No game files are included.** POI contains no game code, assets, saves or proprietary SDK files. You must supply your own copy of the title. POI is independent of the game's developer and publisher and of Microsoft, AMD, NVIDIA and Intel.

Main features:

| | |
|---|---|
| **GPU-aware interface** | Black with green (NVIDIA), red (AMD) or blue (Intel) accents, chosen on first run |
| **Hardware check** | POI reads your graphics card, processor and memory and **refuses to start the game on hardware that cannot run it**, with the reason |
| **Driver checks** | POI asks the graphics driver what the card supports, tells you when the driver is out of date, and never blocks on a slow or unreadable answer |
| **Multiplayer** | **Multiplayer** tab: install the client, host a server for friends (Windows and Linux), and pick a way for them to connect (home network, port forwarding, Tailscale or your own tailnet). POI never scans ports |
| **Mod manager and scanner** | **Mods** tab: add mods from a .dll or .zip after POI has looked inside them, see a safety badge on every mod, scan again, ask your antivirus, and quarantine or remove. It is a check, not a guarantee |
| **Runtimes** | **System → Runtimes** installs, verifies (hash check) and repairs every runtime. **Install all** fetches everything missing |
| **PC Setup** | Checks page file, GPU scheduling, drivers, RAM and disk space and applies recommended fixes |
| **Quality levels** | **Settings → Experimental**: Ultra low, Low, Medium, High, Ultra high, with Undo |
| **Smooth driving (hard disk)** | An experimental preset for games on a hard disk: shaders prepared before play, cutscene shaders preloaded, adaptive streaming, read-ahead and fewer disk readers |
| **Updates** | Checks the public releases page and prompts you when a newer POI exists |
| **One-click installer** | `POI-Setup.exe` detects an existing install and asks before replacing it; settings and saves are kept |

---

## Will it run on my PC?

The engine draws almost the whole world with **mesh shaders** and needs Direct3D 12 feature level 12_0, Shader Model 6.6 and enhanced barriers. A graphics card without them either cannot start the game or starts it with most of the world missing. POI checks this for you and blocks the launch on cards that cannot work.

### Graphics cards

| Vendor | Works | Below minimum or untested (POI warns, still starts) | Blocked (POI will not start the game) |
|---|---|---|---|
| **NVIDIA** | **RTX 20, 30, 40 and 50 series** (RTX 20-series is the oldest). RTX is the tested family | **GTX 16-series** (GTX 1650, 1660): has mesh shaders but no ray tracing hardware | **GTX 10-series** (GTX 1050 to 1080 Ti, GT 1030, Titan X Pascal/Xp) and **everything older** (GTX 900, 700, 600 and earlier, Quadro P/M/K) |
| **AMD** | **RX 6000 (RDNA 2), RX 7000 (RDNA 3), RX 9000 (RDNA 4)**, with 8 GB of video memory or more. AMD is experimental | RX 6400 and 6500 XT (only 4 GB of video memory) | **RX 5000 (RDNA 1)**, **Radeon VII and RX Vega**, **RX 400 and RX 500 (Polaris, e.g. RX 580)**, and all older Radeon cards (R5/R7/R9/HD) |
| **Intel** | | **Arc A-series and B-series** (untested) | **UHD, HD and Iris Xe integrated graphics** |

Also recognised and handled the same way: workstation cards follow their generation (RTX A-series and Quadro RTX as their GeForce equivalent; Quadro P, M and K blocked; Radeon PRO W6000, W7000 and W9000 as RX 6000, 7000 and 9000; Radeon PRO WX blocked), GeForce MX150 to MX350 and older Radeon APU graphics are blocked, and **virtual machines, remote-desktop sessions and Windows' basic display driver** are blocked because there is no real graphics card.

Video memory: **8 GB or more** recommended. Cards with 6 to 8 GB can run with reduced settings (POI's quality levels keep ray-traced shadows and frame generation off on small cards). POI blocks cards with less than 4 GB.

Laptop versions follow the same generation as their desktop name (for example an RTX 3060 Laptop is RTX 30-series). Cards POI does not recognise are allowed to start, with no promise.

### Processor and memory

| | Minimum (POI blocks below this) | Recommended |
|---|---|---|
| **Processor** | 64-bit with **AVX2, BMI2, FMA and LZCNT**: Intel Core 4th generation (Haswell, 2013) or newer, AMD Ryzen (any). Some Pentium and Celeron models lack AVX2 | **6 cores or more** (a Ryzen 5 3600 class CPU or better) |
| **Memory** | **8 GB** | **16 GB minimum for comfortable play, 32 GB recommended** |
| **Disk** | The game on any drive | An **SSD** for the game and POI's cache. A hard disk works but loads slowly and stutters while driving |
| **Windows** | Windows 10 version 2004 or newer, 64-bit | Windows 11 with current graphics drivers |

To override the hardware block on your own responsibility (for example if POI misreads a card), set the environment variable `POI_ALLOW_UNSUPPORTED=1`. Expect missing graphics or a crash.

---

## Install POI

1. Open the **[Releases](https://github.com/NateNeverTooLate/POI/releases)** page.
2. Download **`POI-Setup.exe`** and **`SHA256SUMS.txt`** from the same release.
3. *(Recommended)* Check the download. In PowerShell:
   ```powershell
   Get-FileHash -Algorithm SHA256 .\POI-Setup.exe
   ```
   The result must match the line for `POI-Setup.exe` in `SHA256SUMS.txt`.
4. Run `POI-Setup.exe`. Windows SmartScreen may warn that the publisher is unknown while the installer is not code-signed. If the hash matched, choose **More info → Run anyway**. How signing is set up for maintainers is in [`docs/SIGNING.md`](docs/SIGNING.md).
5. If POI is already installed, setup tells you which version it found and where, and asks before replacing it. Your settings, downloaded runtimes, mods and saves are kept. If POI or the game is running, setup asks you to close it first.
6. For a new install, pick an install folder and finish the wizard.

**Prefer portable?** Download `poi-win64.zip`, extract it somewhere writable, and run `poi-launcher.exe`. To keep settings next to the program, create an empty file named `poi-portable.txt` beside it before the first launch.

---

## First run in five steps

1. **Open POI.** It detects your GPU and sets the colour theme.
2. **Choose your game folder** on the **Play** page.
3. **Install runtimes.** Open **System → Runtimes** and press **Install all**. If a file fails verification, press **Repair**.
4. **Run PC Setup** and press **Apply all recommended**. Some fixes need administrator approval and a restart.
5. **Press Play.** If something goes wrong, open **Console** to see the log.

More detail is in the **[guide](docs/GUIDE.md)**.

---

## Troubleshooting

| Problem | What to try |
|---|---|
| POI says your graphics card cannot run the game | See the table above. The card lacks mesh shaders or required Direct3D 12 features; no setting can add them |
| Most of the world is invisible, only hair or smoke shows | The card has no mesh shaders. This is the same limit and is why POI blocks those cards |
| Update says "A launcher backup already exists" | A leftover file from an earlier update (`poi-launcher.exe.old` in the install folder) is in the way. POI 0.8.2 removes it itself. On an older version: close POI completely (also from Task Manager), delete that file, and press Update again, or run the newest `POI-Setup.exe` |
| "Select the POI executable (poi.exe)" when updating | POI is still using an old saved engine path. Press **Use poi.exe from this install** in the notice, or set **Settings → Launcher → Folders → POI core** to the `poi.exe` in your install folder |
| Launcher says WebView2 is missing | Install or repair the Evergreen **WebView2 Runtime**, then reopen POI |
| A runtime shows as failed | **System → Runtimes → Repair** |
| Crashes or low frame rate | **PC Setup → Apply all recommended**, then turn off frame generation and upscalers |
| Stutter while driving or slow loading | Use an SSD. On a hard disk try **Settings → Experimental → Apply Smooth driving** |
| Cutscenes fail after a mission loads in sections | **Settings → Fixes**: turn on **Preload cutscene shaders** and **Smoother streaming** |
| Want to report a bug | Use the **Report issue** button, which pre-fills diagnostics |

More background: [`docs/MODS.md`](docs/MODS.md) (mod manager and safety scan), [`docs/MULTIPLAYER.md`](docs/MULTIPLAYER.md) (hosting and joining), [`docs/COMPATIBILITY.md`](docs/COMPATIBILITY.md) (requirements and error meanings) and [`docs/REFERENCE.md`](docs/REFERENCE.md) (full feature reference).

---

## Build it yourself

GitHub builds it for you. See [`docs/RELEASES.md`](docs/RELEASES.md) for publishing. To build locally on Windows you need Rust (see `rust-toolchain.toml`), pnpm 11, NSIS and WebView2, then run `scripts\build-release.ps1`.

---

## Licence and credits

POI is free software under the **GNU General Public License v3.0 or later**. See [`LICENSE`](LICENSE). Copyright and attribution notices of the code and third-party components it contains are listed in [`NOTICE.md`](NOTICE.md) and kept in the source files, as the licence requires.
