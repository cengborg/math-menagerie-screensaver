# Math menagerie screen saver

A native **Rust + Wayland layer-shell** screensaver plugin for **Omarchy** that cycles in a randomized order through **16 bioluminescent, CRT-phosphor mathematical creatures** — rendered crisp white over a deep obsidian vignette with soft radial bloom, subtle tube persistence decay, drifting dust motes, and swirling particle-scatter transitions.

![Math menagerie screen saver preview](preview.png)

## Credits

The mathematical creature equations are based on the generative art sketches of **[Yuruyurau](https://x.com/yuruyurau)**:

- **GitHub:** [github.com/yuruyurau](https://github.com/yuruyurau)
- **X (Twitter):** [x.com/yuruyurau](https://x.com/yuruyurau)

## Features

- **16 creatures** at their full original sample counts (`10k`, `20k`, and `40k` points) including the mirrored **Lorenz Butterfly** attractor, **Jellyfish**, **Scarab**, **Gargoyle**, **Sea Feather**, **Ouroboros**, **Leviathan**, **Anemone**, **Kelp Leaf**, and more.
- **Native Rust Wayland overlay** (`smithay-client-toolkit` + `wl_shm`): runs completely out-of-process so it puts **zero rendering load** on `omarchy-shell`'s main thread.
- **CRT phosphor look (always on):** crisp white density ramp, wide two-pass radial bloom, faint neutral tube persistence decay, soft `+` anti-aliased splats, obsidian radial vignette, ambient dust motes, and swirling particle-scatter transitions.
- **No on-screen labels** and a **fresh Fisher-Yates shuffle** on every launch.
- **Adapts to any display:** supports multi-monitor, HiDPI logical scaling, automatic bounds fitting on narrow/portrait monitors (keeping creatures upright when `height > width`), dynamic bloom grid scaling (`720p`–`4K+`), and resolution-scaled splat radii.
- **Respects Omarchy idle state:** honors `stay-awake`, `org.freedesktop.ScreenSaver` app inhibitors, and closes automatically when the session locks.

## Requirements

- Omarchy with Quickshell (`omarchy-shell`)
- Rust toolchain (`cargo` / `rustc`) to compile the native binary (`omarchy install dev-env rust` or [rustup](https://rustup.rs))
- Wayland + `xkbcommon` runtime libraries (already included on Omarchy)

## Installation

1. **Add and enable the plugin:**
   ```bash
   omarchy plugin add https://github.com/cengborg/math-menagerie-screensaver --enable
   ```

2. **Build the native Rust binary:**
   ```bash
   ~/.config/omarchy/plugins/io.github.cengborg.math-menagerie-screensaver/build.sh
   ```

3. **Disable Omarchy's built-in screensaver** so both don't launch on idle:
   Set `"screensaver": 0` under `"idle"` in `~/.config/omarchy/shell.json`:
   ```json
   "idle": {
     "screensaver": 0,
     "lock": 300
   }
   ```
   *(The plugin's own idle timeout defaults to `150` seconds and respects `stay-awake` and app inhibitors.)*

4. **Restart the shell:**
   ```bash
   omarchy restart shell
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
~/.config/omarchy/plugins/io.github.cengborg.math-menagerie-screensaver/build.sh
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
Restore `"screensaver": 150` under `"idle"` in `~/.config/omarchy/shell.json` if you want Omarchy's default screensaver back.

## License

MIT — see [LICENSE](LICENSE).
