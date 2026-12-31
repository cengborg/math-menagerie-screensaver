# Math menagerie screen saver

A native **Rust + Wayland layer-shell** screensaver plugin for **Omarchy** that cycles in a randomized order through **16 mathematical creatures** — rendered white over a black background with swirling particle-scatter transitions.

![Jellyfish](media/jellyfish.gif)

| | |
| :---: | :---: |
| ![Lorenz Butterfly](media/lorenz-butterfly.gif) | ![Sea Feather](media/sea-feather.gif) |
| ![Scarab](media/scarab.gif) | ![Anemone](media/anemone.gif) |

## Credits

The mathematical creature equations are based on the generative art sketches of **[Yuruyurau](https://x.com/yuruyurau)**:

- **GitHub:** [github.com/yuruyurau](https://github.com/yuruyurau)
- **X (Twitter):** [x.com/yuruyurau](https://x.com/yuruyurau)

## Features

- **16 creatures** including the **Lorenz Butterfly** attractor, **Jellyfish**, **Scarab**, **Gargoyle**, **Sea Feather**, **Ouroboros**, **Leviathan**, **Anemone**, **Kelp Leaf**, and more.
- **Native Rust Wayland overlay** (`smithay-client-toolkit` + `wl_shm`): runs completely out-of-process so it puts **zero rendering load** on `omarchy-shell`'s main thread.
- **Fresh Fisher-Yates shuffle** on every launch.
- **Adapts to your display:** supports multi-monitor, HiDPI logical scaling, automatic bounds fitting on narrow/portrait monitors (keeping creatures upright when `height > width`), dynamic bloom grid scaling (`720p`–`4K+`), and resolution-scaled splat radii.
- **Zero-config install & clean removal:** automatically detects your architecture (`x86_64` for Intel/AMD, `aarch64` for Apple Silicon/Snapdragon/ARM), downloads the checksum-verified GitHub Actions release binary (no Rust required), toggles Omarchy's built-in `screensaver-off` flag while enabled, and automatically turns Omarchy's built-in screensaver back on when disabled or removed (only if this plugin turned it off).
- **Respects Omarchy idle state:** honors `stay-awake`, `org.freedesktop.ScreenSaver` app inhibitors, and closes automatically when the session locks.

## Installation

One command:

```bash
omarchy plugin add https://github.com/cengborg/math-menagerie-screensaver --enable
```

On first run, the plugin will automatically:
1. Detect your CPU architecture (`x86_64` or `aarch64`), download the matching prebuilt binary built by GitHub Actions from the latest release, and verify it against `SHA256SUMS` (no Rust install needed).
2. Enable Omarchy's `screensaver-off` toggle so the built-in `ttfx` screensaver doesn't launch underneath your creatures (your `shell.json` is left untouched).

### Building from source (optional / other architectures)

If you prefer compiling from source or are on another architecture, install Rust (`omarchy install dev-env rust` or [rustup](https://rustup.rs)) and run:

```bash
~/.config/omarchy/plugins/io.github.cengborg.math-menagerie-screensaver/build.sh
```

## Usage & Controls

Preview or control the screensaver anytime from a terminal:

```bash
omarchy-shell creatures show                 # Launch now (random order)
omarchy-shell creatures set "Jellyfish"      # Launch a specific creature
omarchy-shell creatures next                 # Scatter to the next creature
omarchy-shell creatures prev                 # Scatter to the previous creature
omarchy-shell creatures list                 # List all 16 creatures
omarchy-shell creatures status               # Show JSON status
omarchy-shell creatures hide                 # Exit
```

While the screensaver is open:
- **Right Arrow** / `l` / `n` → next creature
- **Left Arrow** / `h` / `p` → previous creature
- **Any other key**, mouse click, or mouse move → exit (after a short launch grace period)

### Updating

```bash
omarchy plugin update io.github.cengborg.math-menagerie-screensaver
rm -f ~/.config/omarchy/plugins/io.github.cengborg.math-menagerie-screensaver/bin/creatures-screensaver
omarchy restart shell
```

### Benchmark

```bash
~/.config/omarchy/plugins/io.github.cengborg.math-menagerie-screensaver/bin/creatures-screensaver --bench
```

## Removal

```bash
omarchy plugin remove io.github.cengborg.math-menagerie-screensaver
```

If this plugin enabled `screensaver-off`, disabling or removing it automatically restores Omarchy's default screensaver.

## License

MIT — see [LICENSE](LICENSE).
