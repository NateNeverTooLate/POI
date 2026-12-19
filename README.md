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

POI is my personal fork of **[VODKA](https://github.com/skuza-oss/vodka)** by skuza-oss, which itself builds on the open-source `larp` Xbox Series compatibility layer. It uses the same engine underneath, with a new interface, a new setup flow and my own defaults on top.

What POI changes compared with VODKA:

| | |
|---|---|
| **Own look** | New POI logo, a floating top bar instead of a side rail, and smooth animations (switched off automatically if Windows is set to reduce motion) |
| **GPU-aware colours** | Detects your graphics card on first run: NVIDIA = black + green, AMD = black + red, Intel = black + blue |
| **Older-GPU notice** | Recognises RX 400/500 (Polaris) cards such as the RX 580 and tells you honestly what to expect |
| **Own updates** | The launcher checks *this* repository for new POI releases. It also watches the upstream engine and tells you when a newer engine version exists |
| **Ultra low preset** | **Settings → Experimental → Apply Ultra low** sets quality options to their lowest values for very weak PCs |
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
5. Pick an install folder (a dedicated folder is best) and finish the wizard.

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
3. Enter a version tag such as `v0.1.0` and start it.
4. When it finishes (about 20-40 minutes), the **Releases** page lists `POI-Setup.exe`, the portable zip and `SHA256SUMS.txt`.

To build locally on Windows you need Rust (see `rust-toolchain.toml`), pnpm 9+, NSIS and WebView2, then run `scripts\build-release.ps1`.

---

## Troubleshooting

| Problem | What to try |
|---|---|
| Launcher says WebView2 is missing | Install or repair the Evergreen **WebView2 Runtime**, then reopen POI |
| Game will not start on an older GPU | Your GPU probably lacks the required Direct3D 12 features (see above). Update the driver first |
| A runtime shows as failed | **Runtimes → Repair** |
| Crashes or low frame rate | Run **PC Setup → Apply all recommended**, then turn off frame generation and upscalers |
| PlayStation controller not responding | Install **SDL3** under **Runtimes**, then choose **SDL** under **Settings → Controls** |
| Want to report a bug | Use the **Report issue** button, which pre-fills diagnostics for this repository |

---

## Credits and licence

- **POI** by **Nate** ([@NateNeverTooLate](https://github.com/NateNeverTooLate)).
- Based on **[VODKA](https://github.com/skuza-oss/vodka)** by **skuza-oss** and its contributors, and on the **larp** compatibility layer. Their original README is kept in [`docs/VODKA-UPSTREAM-README.md`](docs/VODKA-UPSTREAM-README.md) for the full feature reference.
- Ultrawide support is **VI-Ultrawide** by outcome; DLSS frame generation uses **MFG-Unlocker**; see the upstream README for other credits.

POI is free software under the **GNU General Public License v3.0 or later**, the same licence as the code it is based on. See [`LICENSE`](LICENSE). You may use, study and modify it, and if you distribute it you must also share the source under the same licence and keep the original copyright and attribution notices.
