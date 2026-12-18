# POI (Porting Over Interpreter): fork notes

Fork of VODKA 0.7.7 (GPL-3.0, so POI stays GPL-3.0 and source must be published with any build you distribute).

## Done in this tree
- Vendor themes, auto-picked on first run from the detected GPU's PCI vendor id:
  NVIDIA (0x10DE) = black + green, AMD (0x1002) = black + red, Intel (0x8086) = black + blue.
  Files: launcher/src/palette.ts, main.ts, shell.ts, types.ts. `tsc --noEmit` passes.
- Rebrand: tauri.conf.json (productName POI), scripts/vodka-setup.nsi (installer named POI).

## NOT done, and why (RX 580 reality check)
The runtime hard-fails at device creation (crates/larp-gpu/src/host.rs ~L2442-2451, L2828-2865):
needs FL12_0 + Shader Model 6.6 + D3D12 enhanced barriers, and its shaders assume 32-lane waves.
Polaris (RX 580) has no enhanced barriers, tops out below SM6.6, runs wave64 only, no mesh shaders.
Deleting the checks only moves the crash later: translated shaders and barrier logic depend on those features.
Making it run means a new backend (e.g. Vulkan/D3D11 path with mesh-shader emulation via compute) in larp-gpu/larp-shader:
a large engine project, not a launcher change. Also 8 GB VRAM, 16 GB DDR3 and an HDD are well under what the title streams.

## Building the exe + installer (needs Windows)
Rust (rust-toolchain.toml), pnpm, NSIS, WebView2: run scripts\build-release.ps1. I could not build Windows binaries in this sandbox.
