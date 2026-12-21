<p align="center">
  <img src="docs/img/poi-logo.png" alt="POI logo" width="120">
</p>

<h1 align="center">POI: Porting Over Interpreter</h1>

<p align="center">
  A friendly Windows launcher for running an Xbox Series title on PC, made by <b>Nate</b> (<a href="https://github.com/NateNeverTooLate">NateNeverTooLate</a>).<br>
  Black interface that adopts <span>🟢 NVIDIA green</span>, <span>🔴 AMD red</span> or <span>🔵 Intel blue</span> from your graphics card.
</p>

---

## What is POI?

POI is my personal fork of **[VODKA](https://github.com/skuza-oss/vodka)** by skuza-oss (currently based on engine **0.8.1**), which itself builds on the open-source `larp` Xbox Series compatibility layer. It uses the same engine underneath, with a new interface, a new setup flow and my own defaults on top.

What POI changes compared with VODKA:

| | |
|---|---|
| **Own look** | New POI logo, a floating glass header with a glowing capsule navigation, and smooth animations (switched off automatically if Windows is set to reduce motion) |
| **GPU-aware colours** | Detects your graphics card on first run: NVIDIA = black + green, AMD = black + red, Intel = black + blue |
| **Older-GPU notice** | Recognises RX 400/500 (Polaris) cards such as the RX 580 and tells you honestly what to expect |
| **Two update watchers** | POI checks *this* repository for new POI releases and prompts you. It also watches the upstream engine and tells you when a newer engine exists |
| **Install all** | **System → Runtimes → Install all** downloads every runtime that is missing or damaged, not just the recommended ones |
| **Quality levels** | **Settings → Experimental → Quality levels**: Ultra low, Low, Medium, High and Ultra high set every quality option to the same point of its range, with Undo |
| **Smooth driving (hard disk)** | **Settings → Experimental → Apply Smooth driving** prepares every shader before play, turns on HDD boost and lowers the options that decide how much new data must load while you drive |
| **HDD boost** | **Settings → Behavior → HDD boost (experimental)** reads the game's biggest data files once before launch so Windows keeps them in memory (read-only, uses spare RAM only) |
| **One-click installer** | `POI-Setup.exe`, built automatically by GitHub Actions from this source |

The underlying runtime still does the heavy lifting: runtime downloads with hash checks, **Repair**, the **PC Setup** health check, controller and graphics settings, and mods all work as they do in VODKA.

> **No game files are included.** POI contains no game code, assets, saves or proprietary SDK files. You must supply your own copy of the title. POI is independent of the game's developer and publisher and of Microsoft, AMD, NVIDIA and Intel.

---

## Before you start: check your PC

The runtime has **hard requirements**. If your graphics card is missing one, the game will not start no matter what the launcher does.

| Needs | Why it matters |
|---|---|
| Windows 10 or 11 (64-bit), CPU with **AVX2** | Basic requirement |
| GPU with **Direct3D 12 enhanced barriers**, **Shader Model 6.6** and **32-lane waves** | Checked when the device is created |
| 8 GB or more VRAM, plenty of RAM, an SSD | Streaming and shader work are heavy |
| Microsoft Edge **WebView2 Runtime** | The launcher window needs it (Windows 10/11 usually has it) |

**Graphics card guide**

- **NVIDIA RTX**: the tested path.
- **AMD RX 6000 and newer (RDNA 2+)**: experimental. Start with FSR and frame generation off.
- **Intel Arc**: untested here.
- **AMD RX 400/500 (Polaris, e.g. RX 580) and other older cards**: *below the requirements.* POI will install runtimes and try to start, but expect it to refuse or crash. Nothing in a launcher can add GPU features the hardware lacks.

---

## Install POI (the easy way)

1. Open the **[Releases](https://github.com/NateNeverTooLate/POI/releases)** page.
2. Download **`POI-Setup.exe`** and **`SHA256SUMS.txt`** from the same release.
3. *(Recommended)* Check the download. In PowerShell:
   ```powershell
   Get-FileHash -Algorithm SHA256 .\POI-Setup.exe
   ```
   The result must match the line for `POI-Setup.exe` in `SHA256SUMS.txt`.
4. Run `POI-Setup.exe`. Windows SmartScreen may warn that the publisher is unknown, because the installer is not code-signed. If the hash matched, choose **More info → Run anyway**.
5. If POI is already installed, setup tells you which version it found and where, and asks before replacing it. Your settings, downloaded runtimes, mods and saves are kept. If POI or the game is running, setup asks you to close it first.
6. For a new install, pick an install folder (a dedicated folder is best) and finish the wizard.

**Prefer portable?** Download `poi-win64.zip`, extract it somewhere writable (not inside your game folder), and run the launcher. To keep settings next to the program, create an empty file named `poi-portable.txt` beside `poi-launcher.exe` before the first launch.

---

## First run in five steps

1. **Open POI.** It detects your GPU and sets your colour theme automatically (change it any time under **Settings**).
2. **Choose your game folder** on the **Play** page. Select the folder that contains your copy of the title.
3. **Install runtimes.** Open **Runtimes** and install the recommended files. POI downloads them and checks their hashes. If anything fails verification, press **Repair**.
4. **Run PC Setup.** Open **PC Setup** and press **Apply all recommended**. It checks pagefile, GPU scheduling, drivers, RAM and disk space. Some fixes need administrator approval and a restart.
5. **Press Play.** If something goes wrong, open **Console** to see the log.

More detail, tips and fixes are in the **[full guide](docs/GUIDE.md)**.

---

## Build it yourself

No local tools needed. GitHub builds it for you:

1. Fork or use this repository.
2. Go to **Actions → Build POI (Windows installer) → Run workflow**.
3. Enter a version tag that matches the app version, such as `v0.8.1` and start it.
4. When it finishes (about 20-40 minutes), the **Releases** page lists `POI-Setup.exe`, the portable zip and `SHA256SUMS.txt`.

To build locally on Windows you need Rust (see `rust-toolchain.toml`), pnpm 11, NSIS and WebView2, then run `scripts\build-release.ps1`.

---

## Updates

- **POI updates** come from this repository's Releases. On start, POI compares its version with the newest release here and shows an **Update** banner when yours is newer.
- **Engine updates** are watched upstream. When the engine POI is built on gets a newer release, a notice and a menu entry (click the version button, bottom left) open its release notes. POI never installs upstream builds by itself, because that would replace POI; new engine versions arrive in a new POI release.
- **Publishing a release (for the maintainer):** run `scripts\bump-version.ps1 -Version 0.8.2`, commit, then run **Actions → Build POI (Windows installer)** with tag `v0.8.2`. Each release needs a higher version than the last, or installed copies will not see it as an update.

## Windows "Unknown publisher" prompts

Windows only shows a publisher name for programs that are **code-signed** with a certificate from a trusted authority. A licence file or version info does not change that. POI ships with proper version information, and the build workflow signs `POI-Setup.exe` automatically when you add the repository secrets `SIGN_PFX_BASE64` and `SIGN_PFX_PASSWORD` (a certificate you obtained from a certificate authority or a signing service for open-source projects).

## Troubleshooting

| Problem | What to try |
|---|---|
| "Select the POI executable (poi.exe)" when updating | POI is still using an old saved engine path. Press **Use poi.exe from this install** in the notice, or set **Settings → Launcher → Folders → POI core** to the `poi.exe` in your install folder |
| Launcher says WebView2 is missing | Install or repair the Evergreen **WebView2 Runtime**, then reopen POI |
| Game will not start on an older GPU | Your GPU probably lacks the required Direct3D 12 features (see above). Update the driver first |
| A runtime shows as failed | **Runtimes → Repair** |
| Crashes or low frame rate | Run **PC Setup → Apply all recommended**, then turn off frame generation and upscalers |
| PlayStation controller not responding | Install **SDL3** under **Runtimes**, then choose **SDL** under **Settings → Controls** |
| Want to report a bug | Use the **Report issue** button, which pre-fills diagnostics for this repository |

---

## More documentation

- [`docs/GUIDE.md`](docs/GUIDE.md): step-by-step setup guide.
- [`docs/COMPATIBILITY.md`](docs/COMPATIBILITY.md): hardware requirements, older cards, loading speed and error meanings.

## Credits and licence

- **POI** by **Nate** ([@NateNeverTooLate](https://github.com/NateNeverTooLate)).
- Based on **[VODKA](https://github.com/skuza-oss/vodka)** by **skuza-oss** and its contributors, and on the **larp** compatibility layer. Their original README is kept in [`docs/UPSTREAM-README.md`](docs/UPSTREAM-README.md) for the full feature reference.
- Research on hardware requirements and older cards draws on the notes of **VIctory Bogdy** and **PengVIn**, both GPL-3.0 projects in the same family.
- Ultrawide support is **VI-Ultrawide** by outcome; DLSS frame generation uses **MFG-Unlocker**; see the upstream README for other credits.

POI is free software under the **GNU General Public License v3.0 or later**, the same licence as the code it is based on. See [`LICENSE`](LICENSE). You may use, study and modify it, and if you distribute it you must also share the source under the same licence and keep the original copyright and attribution notices.
