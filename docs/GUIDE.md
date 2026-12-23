# POI guide

A step-by-step walkthrough for installing, setting up and fixing POI. If you only want the short version, the [README](../README.md) has it.

## 1. Installing

**Installer (recommended):** download `POI-Setup.exe` and `SHA256SUMS.txt` from the same [release](https://github.com/NateNeverTooLate/POI/releases), compare the hash (`Get-FileHash -Algorithm SHA256 .\POI-Setup.exe`), then run it. It installs for your user only and does not need administrator rights.

**Portable zip:** extract `poi-win64.zip` to a writable folder. Keep `poi-launcher.exe` beside `poi.exe`. Add an empty `poi-portable.txt` next to the launcher before first launch to keep settings in that folder.

**Updating over an existing install:** run the new `POI-Setup.exe`. It detects the POI you already have, shows its version and folder, and asks before replacing it. Settings, runtimes, mods and saves stay. Close POI and the game first, or setup will ask you to.

**Uninstalling:** use *Apps → Installed apps* in Windows. Your game files and saves are not touched.

## 2. First launch

1. POI reads your graphics card and picks its colours: green for NVIDIA, red for AMD, blue for Intel. Open **Settings** to change the theme or use Palette Studio to design your own.
2. On **Play**, choose the folder that holds your copy of the game. The launcher looks for the game's executable inside it.
3. On older graphics cards (RX 400/500 series) a notice explains that the card is below the runtime's requirements. You can continue, but the game may not start.

## 3. Runtimes

The **Runtimes** page lists the extra files the game needs. Each one is downloaded from a pinned address and checked against a known hash before it is used.

| Runtime | When you need it |
|---|---|
| Direct3D 12 Agility SDK | Always (required to start) |
| DLSS / Streamline / MFG | NVIDIA RTX upscaling and frame generation |
| FidelityFX (FSR) | AMD or any GPU upscaling and frame generation |
| Intel XeSS | Optional XeSS upscaling and frame generation |
| SDL3 | PlayStation controllers |

If a file is missing or damaged, its row shows an error. Press **Repair** and POI downloads it again.

## 4. PC Setup

This page finds the usual causes of crashes and slowdowns: pagefile size, GPU scheduling, which GPU runs the game on dual-GPU laptops, driver version, controller remappers and overlays, free RAM and disk space. **Apply all recommended** fixes what it can. Pagefile and GPU scheduling need administrator approval and a restart.

## 5. Playing

- Choose resolution, upscaler and frame generation on **Play**. Start conservative: native resolution, upscalers and frame generation off, then raise things one at a time.
- Press **F10** in the game for live options. **F9** shows render and output sizes.
- Open **Console** if the game closes unexpectedly. It shows the log for the last run.
- The **Report issue** button opens this repository's bug form with diagnostics filled in. Review them before posting.

## 6. Older or lower-end hardware

Honest expectations:

- The runtime refuses to create a graphics device without Direct3D 12 enhanced barriers, Shader Model 6.6 and 32-lane waves. Cards without them (including AMD RX 400/500 and older) cannot run it, whatever you set in the launcher.
- On supported cards with less VRAM, lower the resolution, keep upscalers on Performance, and turn off ray tracing and frame generation. **PC Setup** includes VRAM-aware recommendations.
- An SSD helps a lot with streaming and stutter. A hard disk will struggle.

## 7. Updating and going back

POI checks this repository's releases when it starts and shows an **Update** banner when a newer version exists. It also watches the upstream engine it is built on. If a newer engine release appears, the version menu (bottom left) gets an **Engine vX released upstream** entry that opens its release notes. Nothing from upstream is installed automatically.

**Install all:** *System → Runtimes → Install all* downloads every runtime that is missing or damaged, including the optional ones. *Install recommended* stays available for just the files your GPU needs.

**Quality levels:** *Settings → Experimental → Quality levels* offers Ultra low, Low, Medium, High and Ultra high. Each moves every quality option to the same point of its range. Ultra low also uses the lowest upscaler mode with frame generation off; Ultra high uses the Series X profile. Use **Undo** on the Graphics page to go back.

**Smooth driving (hard disk):** *Settings → Experimental → Apply Smooth driving* is meant for games on a hard disk. It sets Shader preparation to Full and Lazy Pipeline Compilation off (no shaders compile while you drive), turns on HDD boost (which also limits the game to two disk reader threads), turns on Preload cutscene shaders and Smoother streaming (these target cutscenes that fail after a mission loads in sections), and lowers texture detail, draw distance, crowds, traffic and ray-traced shadows so less new data has to load at speed. Undo on the Graphics page reverts it. It reduces hitching; it cannot make a hard disk behave like an SSD.

**HDD boost:** *Settings → Behavior → HDD boost (experimental)* reads the game's largest data files once, in order, when you press Play, so Windows keeps them in its file cache. It only reads, uses at most 40% of the free RAM (never more than 8 GB, and nothing if under 4 GB is free) and may help loading from a hard disk. Moving the game and the shader cache to an SSD helps much more.

POI also checks the upstream engine it is built on. If a newer engine release appears, a notice offers to open its release notes. It never installs anything by itself; the new engine arrives in a future POI update.

**Ultra low preset:** *Settings → Experimental → Apply Ultra low* sets texture detail, draw distance, crowds, traffic, resolution and screen effects to their lowest values, picks the lowest upscaler mode and turns frame generation off. Raise things one at a time afterwards.

POI checks the POI releases page for newer versions. **Settings → Game & Paths → Previous versions** lets you roll back to an earlier release. Your game files, saves and caches stay in place.

## 8. Mods, controllers and extras

These come from the upstream engine and work the same way. The upstream documentation is kept in [UPSTREAM-README.md](UPSTREAM-README.md): HDR, ultrawide, keyboard and mouse controls, DLSS frame generation, mods and the command line.

## 9. Common problems

**"Select the POI executable (poi.exe)" when you press Update:** POI is using an old saved engine path (often `vodka.exe` from an early install). Press **Use poi.exe from this install** in the red notice. If you prefer to do it by hand, go to **Settings → Launcher → Folders**, set **POI core** to the `poi.exe` inside your install folder (normally `C:\Users\<you>\AppData\Local\POI`), and try again. More on older cards and requirements is in [COMPATIBILITY.md](COMPATIBILITY.md).

| Symptom | Fix |
|---|---|
| "WebView2 missing" | Install the Evergreen WebView2 Runtime and reopen POI |
| Game closes immediately | Check **Console**, run **PC Setup**, update your GPU driver, and confirm your card meets the requirements |
| Missing textures or objects | Common on GPUs without mesh shaders. Lower settings and update drivers |
| Runtime marked failed | **Runtimes → Repair** |
| Controller ignored | Install SDL3, then set PlayStation input to SDL under **Settings → Controls** |
| SmartScreen warning on the installer | The installer is unsigned. Verify the SHA-256 hash, then **More info → Run anyway** |

## 10. Building POI

Use **Actions → Build POI (Windows installer) → Run workflow** on GitHub, enter a tag such as `v0.1.0`, and download the result from **Releases**. See the README for local build requirements.
