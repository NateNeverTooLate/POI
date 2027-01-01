# POI compatibility notes

What the engine needs, what happens on older cards, and how to read errors. This page
collects the findings of the open-source projects POI builds on, and says plainly which
parts have been tested and which have not. No game files are included with POI.

## Hard requirements (the game will not start without them)

POI checks the graphics card, processor and memory before every launch and blocks it, with the reason, when one of these is clearly missing. The README lists which card families pass.

| Requirement | What you see when it is missing |
|---|---|
| Windows 10 version 2004 (build 19041) or newer, 64-bit | Warnings from PC Setup |
| CPU with AVX2 (and BMI1/2, FMA, F16C, LZCNT, MOVBE) | The program closes or reports a CPU error |
| A real hardware GPU with Direct3D 12 feature level 12_0 | A generic "could not initialize Direct3D 12" error |
| Shader Model 6.6 | The same generic error (the detail is only in the log) |
| Direct3D 12 enhanced barriers | "POI requires Direct3D 12 enhanced barriers" |
| Direct3D 12 Agility SDK files in a `D3D12` folder beside `poi.exe` | Error `0x887E0003` "SDK version configuration is invalid". Fix: **System → Runtimes → Install all** |

## Graphics driver checks

POI decides in three steps, and each step is built so that a slow, odd or unreadable driver can never lock a working PC out:

1. **The card's name** identifies families that cannot work (GTX 10-series and older, RX 5000 and older, Intel integrated graphics). This blocks the launch.
2. **The driver is asked** whether the card supports mesh shaders. The question runs on its own thread with an 8-second limit. Only a clear "no" blocks the launch. If the driver does not answer, or the question cannot be asked (for example Windows 10 before version 2004), POI does not block.
   If the card is from a family that should support mesh shaders but the driver says no, POI tells you the **driver is probably out of date** and to install the newest one, instead of calling the card unsupported.
3. **PC Setup** compares the driver version with a recommended minimum and shows a warning, not a block: NVIDIA 572.16, AMD 32.0.21013.1000 (Adrenalin 25.6.1), Intel 32.0.101.6877.

Enhanced barriers and Shader Model 6.6 are shown in PC Setup but do not block a launch, because the engine brings its own Direct3D 12 files and Windows' built-in answer can be stricter than the real result.

## Optional features and what happens without them

| Feature | Without it |
|---|---|
| Ray tracing 1.1 | Ray tracing is turned off |
| Mesh shaders | Every pipeline that uses a mesh shader is rejected: **that geometry is not drawn**. There is no alternative path |
| 32-wide waves | 64-wide programs are split in halves |
| 8.5 GiB of video memory or less | The engine switches to a small-card memory layout and trims textures; POI's quality levels keep ray-traced shadows and frame generation off |

## "Invisible world": only hair and smoke are drawn

The engine draws almost all geometry through **mesh shaders**. When the graphics card has none (NVIDIA **GTX 10-series and older**, AMD RX 5000 and older), the engine refuses every pipeline that needs one (the log says "the host GPU has no mesh shaders"). Pipelines that use ordinary vertex shaders still work, which is why a GTX 1080 Ti can show good frame rates, a floating hair strand and a smoke trail, and nothing else. Quality settings cannot change this.

Cards that do have mesh shaders: NVIDIA **RTX 20-series and GTX 16-series (Turing) or newer**, AMD **RX 6000 (RDNA 2) or newer**, Intel Arc. The real fix would be a compatibility path that runs mesh shaders as compute shaders on older cards. That is a large engine project; POI does not have it, and I cannot test one from here.

## Older and lower-end cards

A December 2026 code audit by related open-source projects rates **RX 400/500 (Polaris)**,
Vega, Radeon VII and **RX 5000 (RDNA 1)** as having no ray tracing and no mesh shaders, with enhanced
barriers and Shader Model 6.6 depending on the newest driver. Their result: the game either does not start,
or starts with ray tracing off and mesh-shader geometry missing. They note this is a code audit and general
hardware knowledge, **not measured on those cards**, and the same applies to POI.

In short: an RX 580 is below what the engine asks for. POI installs the runtimes and will try, but it cannot
add hardware features. Lowering settings does not bring back geometry that depends on mesh shaders.

## Memory and loading speed

- 8 GB cards: the engine trims textures under memory pressure (up to two levels) and uses smaller memory heaps.
  Close browsers and chat programs that use hardware acceleration: they hold video memory the game then lacks.
- **Loading from a hard disk:** the game's streaming is much slower from a hard disk than from an SSD. POI's
  **HDD boost** reads the biggest data files once, at low priority, so Windows keeps them in memory. Upstream
  projects only enable their own, more careful version of this with 32 GB of RAM or more and an SSD; with 16 GB the
  gain is small. Moving the game and POI's cache to an SSD helps far more.

## Stutter while driving

Fast travel makes the game load a lot of new world data. Three things cause hitches, in this order:

1. **Shaders compiled during play.** Fix: **Settings → Advanced → Shader preparation = Full** and **Lazy Pipeline Compilation off**, then run shader preparation once. The Smooth driving preset sets both.
2. **Slow disk reads.** A hard disk answers many small reads slowly. Moving the game, and POI's cache folder, to an SSD is the only real cure. HDD boost and lower detail only soften it.
3. **Running out of video or system memory.** 8 GB cards and 16 GB of RAM leave little room: close browsers and overlays, and keep ray-traced shadows and frame generation off.

**What "console-style" loading means here.** An Xbox streams from a fast SSD with dedicated hardware that decompresses data, loads only the texture detail actually needed, and ships shaders already compiled. The engine already emulates the decompression and has an adaptive texture-streaming limit. POI's **Smooth driving (hard disk)** preset turns on the PC equivalents together: shaders prepared before play, cutscene shaders preloaded, adaptive streaming, a read-ahead and two disk reader threads. Writing a true deferred-loading system (loading world data in the background in priority order) is engine work that needs a Windows build and real testing; POI does not do that yet and cannot be tested from here.

## PC balance check

PC Setup has a **PC balance** row. It lists what stands out when memory, processor and graphics card are compared: less than 16 GB of memory, less than 4 GB free right now (close browsers and launchers), fewer than 6 processor threads, and less than 8 GB of video memory. It changes nothing; it tells you what to fix first.

## Game storage check

PC Setup has a **Game storage** row. It says when the game, or POI's cache folder, is on a hard disk, because that is the usual cause of slow loading and of stutter while driving. It reads only the drive type and changes nothing. The fix that works is an SSD for the game and the cache folder (Settings → Launcher → Folders).

## Update says "Select the POI executable (poi.exe)"

POI remembers which engine file to use. If that saved path still points at an old file name (for example
an older file name from an early preview install), updates and some settings saves fail. Fix: press **Use poi.exe from
this install** in the notice, or open **Settings → Launcher → Folders**, set **POI core** to the `poi.exe` in your
install folder (usually `C:\Users\<you>\AppData\Local\POI\poi.exe`), then try again.

## Sources

- Code audits and research notes of related open-source engines (see `NOTICE.md`).
- The engine's own documentation (`docs/REFERENCE.md`).

POI is free software under the GPL-3.0. Copyright and licence notices of the projects it is built on are kept.
