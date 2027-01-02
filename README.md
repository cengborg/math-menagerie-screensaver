# Math menagerie screen saver

A native **Rust + Wayland layer-shell** screensaver plugin for **Omarchy** that cycles in a randomized order through **16 mathematical creatures** — rendered with a crisp white CRT-phosphor glow over a subtly theme-tinted obsidian vignette backdrop and swirling particle-scatter transitions.

## Credits

The mathematical creature equations are taken directly from the generative art sketches of **[Yuruyurau](https://x.com/yuruyurau)**:

- **GitHub:** [github.com/yuruyurau](https://github.com/yuruyurau)
- **X (Twitter):** [x.com/yuruyurau](https://x.com/yuruyurau)

All credit goes to them.

## Creatures

All 16 procedural creatures are evaluated point-by-point for $i \in \{0, \dots, N-1\}$ with phase $t$ advancing by $\Delta t$ each frame, then centered and scaled to fit the display (rotated $90^\circ$ on landscape outputs where noted).

<table>
<thead>
<tr>
<th width="38%">Animation</th>
<th width="62%">Equation</th>
</tr>
</thead>
<tbody>

<tr>
<td align="center" valign="middle">
<img src="https://github.com/user-attachments/assets/74e8c376-1eec-41d0-b94a-338d7102b821" alt="Sea Feather" width="300" /><br />
<strong>Sea Feather</strong><br />
<sub><i>N</i> = 20,000 &middot; <i>x</i> = <i>i</i> mod 100 &middot; <i>y</i> = <i>i</i>/100 &middot; &Delta;<i>t</i> = &pi;/60</sub>
</td>
<td align="center" valign="middle">

```math
\begin{aligned}
k &= \tfrac{x}{4} - 12.5,\quad e = \tfrac{y}{9} + 5 \\
o &= \tfrac{\sqrt{k^2 + e^2}}{9},\quad c = \tfrac{oe}{30} - \tfrac{t}{8} \\
q &= x + 99 + \tan\!\tfrac{1}{k} \\
  &\quad + ok\!\left(\tfrac{\cos 9e}{4} + \cos\!\tfrac{y}{2}\right)\!\sin(4o - t) \\
X &= 0.7q\sin c + 9\cos\!\left(\tfrac{y}{19} + t\right) + 200 \\
Y &= 200 + 0.5q\cos c
\end{aligned}
```

</td>
</tr>

<tr>
<td align="center" valign="middle">
<img src="https://github.com/user-attachments/assets/a6469d5b-39a4-4f90-a485-b82735e4747e" alt="Jellyfish" width="300" /><br />
<strong>Jellyfish</strong><br />
<sub><i>N</i> = 40,000 &middot; <i>x</i> = <i>i</i> mod 200 &middot; <i>y</i> = <i>i</i>/200 &middot; &Delta;<i>t</i> = &pi;/90 &middot; rotated 90&deg;</sub>
</td>
<td align="center" valign="middle">

```math
\begin{aligned}
k &= \tfrac{x}{8} - 12.5,\quad e = \tfrac{y}{8} - 12.5 \\
o &= \tfrac{\sqrt{k^2 + e^2}}{12}\cos\!\left(\sin\!\tfrac{k}{2}\cos\!\tfrac{e}{2}\right) \\
d &= 5\cos o \\
X &= \tfrac{1}{1.5}\!\left(x + dk\!\left(\sin(2d+t) + \tfrac{\sin(yo^2)}{9}\right)\right) \\
  &\quad + 133 \\
Y &= 1.5\!\left(\tfrac{y}{3} - 40d + 19\cos(d + t)\right) + 300
\end{aligned}
```

</td>
</tr>

<tr>
<td align="center" valign="middle">
<img src="https://github.com/user-attachments/assets/f56c3387-a7d5-439f-94d8-78a191d62c6d" alt="Shrimp" width="300" /><br />
<strong>Shrimp</strong><br />
<sub><i>N</i> = 10,000 &middot; <i>x</i> = <i>i</i> &middot; <i>y</i> = <i>i</i>/235 &middot; &Delta;<i>t</i> = &pi;/120 &middot; rotated 90&deg;</sub>
</td>
<td align="center" valign="middle">

```math
\begin{aligned}
k &= (4 + \cos y)\cos\!\tfrac{x}{4},\quad e = \tfrac{y}{8} - 20 \\
d &= \sqrt{k^2 + e^2},\quad c = d - t \\
q &= \sin 3k \\
  &\quad + k\sin\!\left(\tfrac{y}{19} + 9\right)\!\bigl(6 + \sin(14e - d)\bigr) \\
X &= q\cos\!\left(\tfrac{d}{8} + \tfrac{t}{4}\right) + 50\cos c + 200 \\
Y &= q\sin c + 7d\sin\!\tfrac{c}{4} + 200
\end{aligned}
```

</td>
</tr>

<tr>
<td align="center" valign="middle">
<img src="https://github.com/user-attachments/assets/24c689b2-ada0-402b-b97b-565619e03486" alt="Scarab" width="300" /><br />
<strong>Scarab</strong><br />
<sub><i>N</i> = 40,000 &middot; <i>x</i> = <i>i</i> mod 200 &middot; <i>y</i> = <i>i</i>/200 &middot; &Delta;<i>t</i> = &pi;/90 &middot; rotated 90&deg;</sub>
</td>
<td align="center" valign="middle">

```math
\begin{aligned}
k &= \tfrac{x}{8} - 12.5,\quad e = \tfrac{y}{8} - 12 \\
o &= 3 - \tfrac{\sqrt{k^2 + e^2}}{3} \\
d &= -4\sin\!\tfrac{k}{2}\cos e,\quad c = d + t \\
X &= 0.7\,(x + e\cos t + dk\sin c) \\
  &\quad + ko + 130 \\
Y &= 0.7\,(y - 19d + de\cos c) + 130
\end{aligned}
```

</td>
</tr>

<tr>
<td align="center" valign="middle">
<img src="https://github.com/user-attachments/assets/5440d622-34ad-49ca-8528-1d0537c503a4" alt="Plume" width="300" /><br />
<strong>Plume</strong><br />
<sub><i>N</i> = 10,000 &middot; <i>x</i> = <i>i</i> &middot; <i>y</i> = <i>i</i>/235 &middot; &Delta;<i>t</i> = &pi;/240</sub>
</td>
<td align="center" valign="middle">

```math
\begin{aligned}
k &= \left(4 + \sin\!\left(\tfrac{x}{11} + 8t\right)\right)\!\cos\!\tfrac{x}{14} \\
e &= \tfrac{y}{8} - 19 \\
d &= \sqrt{k^2 + e^2} + \sin\!\left(\tfrac{y}{9} + 2t\right) \\
q &= 2\sin 2k \\
  &\quad + k\sin\!\tfrac{y}{17}\bigl(9 + 2\sin(y - 3d)\bigr) \\
c &= \tfrac{d^2}{49} - t \\
X &= q + 50\cos c + 200 \\
Y &= q\sin c + 39d - 440
\end{aligned}
```

</td>
</tr>

<tr>
<td align="center" valign="middle">
<img src="https://github.com/user-attachments/assets/e1fe80d2-751d-41b6-ac2c-916e958c3ebb" alt="Ribbon Veil" width="300" /><br />
<strong>Ribbon Veil</strong><br />
<sub><i>N</i> = 10,000 &middot; <i>x</i> = <i>i</i> mod 200 &middot; <i>y</i> = <i>i</i>/55 &middot; &Delta;<i>t</i> = &pi;/45</sub>
</td>
<td align="center" valign="middle">

```math
\begin{aligned}
k &= 9\cos\!\tfrac{x}{8},\quad e = \tfrac{y}{8} - 12.5 \\
d &= \tfrac{k^2 + e^2}{99} + \tfrac{1}{2} + \tfrac{\sin t}{6} \\
q &= 99 - \tfrac{e\sin(7\,\mathrm{atan2}(k, e))}{d} \\
  &\quad + k\bigl(3 + 2\cos(d^2 - t)\bigr) \\
c &= \tfrac{d}{2} + \tfrac{e}{69} - \tfrac{t}{16} \\
X &= q\sin c + 200 \\
Y &= (q + 19d)\cos c + 200
\end{aligned}
```

</td>
</tr>

<tr>
<td align="center" valign="middle">
<img src="https://github.com/user-attachments/assets/831389f8-ab51-4edb-ab82-6ec4f35e7472" alt="Manta" width="300" /><br />
<strong>Manta</strong><br />
<sub><i>N</i> = 20,000 &middot; <i>x</i> = <i>i</i> &middot; <i>y</i> = <i>i</i>/1000 &middot; &Delta;<i>t</i> = &pi;/30</sub>
</td>
<td align="center" valign="middle">

```math
\begin{aligned}
k &= (5 + \sin y)\cos 2x,\quad e = \tfrac{y}{6} - 13 \\
d &= \sqrt{k^2 + e^2} - 3 \\
q &= 3\sin 2k + 99 \\
  &\quad + \tfrac{ky}{19}\!\left(e + \tfrac{d}{3}\sin(e - 4d + t)\right) \\
c &= d + 8(i \bmod 2) - \tfrac{t}{4} \\
X &= q\sin c\cos\!\left(\tfrac{c}{4} + \tfrac{e}{3}\right) + 200 \\
Y &= \tfrac{qd}{9}\cos\!\left(\tfrac{c}{2} + 7\right) + 200
\end{aligned}
```

</td>
</tr>

<tr>
<td align="center" valign="middle">
<img src="https://github.com/user-attachments/assets/84e783e6-8f1c-4a5e-aa69-0fca67945214" alt="Kraken" width="300" /><br />
<strong>Kraken</strong><br />
<sub><i>N</i> = 20,000 &middot; <i>y</i> = <i>i</i>/600 &middot; &Delta;<i>t</i> = &pi;/30</sub>
</td>
<td align="center" valign="middle">

```math
\begin{aligned}
k &= \cos 7y \cdot \begin{cases} 31\sin\!\left(9y + \tfrac{t}{8}\right) & y < 19 \\ 9 & y \ge 19 \end{cases} \\
e &= \tfrac{y}{8} - 13,\quad o = \tfrac{\sqrt{k^2 + e^2}}{6} \\
q &= 59 + \tfrac{\cos y}{k} \\
  &\quad + \tfrac{4k}{o}\!\left(\tfrac{45}{oe} + \sin(3o - 9e - t)\right) \\
c &= \tfrac{o}{2} - \tfrac{e}{6} - \tfrac{t}{8} + 3(i \bmod 2) \\
X &= q\sin c + 200 \\
Y &= 200 + (q + 70)\cos c
\end{aligned}
```

</td>
</tr>

<tr>
<td align="center" valign="middle">
<img src="https://github.com/user-attachments/assets/c43251b1-ee0f-4b90-9d02-2455aa657824" alt="Ouroboros" width="300" /><br />
<strong>Ouroboros</strong><br />
<sub><i>N</i> = 20,000 &middot; <i>y</i> = <i>i</i>/500 &middot; &Delta;<i>t</i> = &pi;/360 &middot; rotated 90&deg;</sub>
</td>
<td align="center" valign="middle">

```math
\begin{aligned}
k &= \cos 9y \cdot \begin{cases} 19\sin(t + y) & y < 9 \\ 9 & y \ge 9 \end{cases} \\
e &= \tfrac{y}{8} - 13,\quad o = \sqrt{k^2 + e^2} \\
q &= \tfrac{ky}{19} + 69 + 2k\cos y\sin(o - 8t) \\
c &= \tfrac{oe}{96} + t + 9(i \bmod 2) \\
X &= q\sin c + 40\sin\!\tfrac{c}{2} + 200 \\
Y &= 200 + (q + 70)\cos c
\end{aligned}
```

</td>
</tr>

<tr>
<td align="center" valign="middle">
<img src="https://github.com/user-attachments/assets/985dde0e-e2e2-46fc-b25a-93c5c58758e8" alt="Gargoyle" width="300" /><br />
<strong>Gargoyle</strong><br />
<sub><i>N</i> = 40,000 &middot; <i>x</i> = <i>i</i> mod 200 &middot; <i>y</i> = <i>i</i>/200 &middot; &Delta;<i>t</i> = &pi;/90 &middot; rotated 90&deg;</sub>
</td>
<td align="center" valign="middle">

```math
\begin{aligned}
k &= \tfrac{x}{8} - 12.5,\quad e = \tfrac{y}{8} - 12 \\
o &= 2 - \tfrac{\sqrt{k^2 + e^2}}{3} \\
d &= -5\left\lvert\sin\!\tfrac{k}{2}\cos\!\tfrac{3e}{5}\right\rvert,\quad c = d + t \\
X &= 0.7\,(x + e\cos t + dk\sin c) \\
  &\quad + ko + 130 \\
Y &= 0.7\!\left(y - 9do + \tfrac{ye}{19} + de\cos c\right) \\
  &\quad + eo + 150
\end{aligned}
```

</td>
</tr>

<tr>
<td align="center" valign="middle">
<img src="https://github.com/user-attachments/assets/bdb81c4c-a286-4f47-87df-810f35b3a817" alt="Spine Jelly" width="300" /><br />
<strong>Spine Jelly</strong><br />
<sub><i>N</i> = 10,000 &middot; <i>x</i> = <i>i</i> &middot; <i>y</i> = <i>i</i>/41 &middot; &Delta;<i>t</i> = &pi;/240</sub>
</td>
<td align="center" valign="middle">

```math
\begin{aligned}
k &= 5\cos\!\tfrac{x}{19}\cos\!\tfrac{y}{30},\quad e = \tfrac{y}{8} - 12 \\
d &= \tfrac{k^2 + e^2}{59} + 2,\quad c = \tfrac{d^2}{7} - t \\
q &= 4\sin(9\,\mathrm{atan2}(k, e)) + 9\sin(d - t) \\
  &\quad - \tfrac{k}{d}\bigl(9 + 3\sin(9d - 16t)\bigr) \\
X &= q + 50\cos c + 200 \\
Y &= q\sin c + 45d - 9
\end{aligned}
```

</td>
</tr>

<tr>
<td align="center" valign="middle">
<img src="https://github.com/user-attachments/assets/c7729d68-5a7d-43c3-a7c6-7ebc8017fdd2" alt="Twin Centipedes" width="300" /><br />
<strong>Twin Centipedes</strong><br />
<sub><i>N</i> = 20,000 &middot; <i>y</i> = <i>i</i>/500 &middot; &Delta;<i>t</i> = &pi;/40</sub>
</td>
<td align="center" valign="middle">

```math
\begin{aligned}
k &= \cos 99y \cdot \begin{cases} 20 + 8\sin y & y < 9 \\ 11 & y \ge 9 \end{cases} \\
e &= \tfrac{y}{8} - 13,\quad o = \tfrac{\sqrt{k^2 + e^2}}{6} \\
q &= \tfrac{ky}{19} + 59 \\
  &\quad + k\sin y\sin\!\left(2o - \tfrac{e}{3} - t\right) \\
c &= \tfrac{o}{3} - \tfrac{e}{5} + 8(i \bmod 4) - \tfrac{t}{8} \\
X &= q\sin c - 89\cos\!\tfrac{c}{3} + 200 \\
Y &= 200 + (q + 70)\cos c
\end{aligned}
```

</td>
</tr>

<tr>
<td align="center" valign="middle">
<img src="https://github.com/user-attachments/assets/ba07af01-62d9-4c05-8146-b3d952c08e6e" alt="Leviathan" width="300" /><br />
<strong>Leviathan</strong><br />
<sub><i>N</i> = 20,000 &middot; <i>y</i> = <i>i</i>/600 &middot; &Delta;<i>t</i> = &pi;/30 &middot; rotated 90&deg;</sub>
</td>
<td align="center" valign="middle">

```math
\begin{aligned}
k &= \cos 7y \cdot \begin{cases} 31\sin\!\left(8y + \tfrac{t}{8}\right) & y < 19 \\ 9 & y \ge 19 \end{cases} \\
e &= \tfrac{y}{8} - 13,\quad o = \tfrac{\sqrt{k^2 + e^2}}{5} \\
q &= 59 + \tfrac{\cos y}{k} \\
  &\quad + \tfrac{3k}{o}\bigl(2 + \sin(3o - 9e - t)\bigr) \\
c &= \tfrac{o}{2} - \tfrac{e}{6} - \tfrac{t}{8} + 8(i \bmod 2) \\
X &= q\sin c + 200 \\
Y &= 200 + q\cos c - 99\sin\!\tfrac{c}{3}
\end{aligned}
```

</td>
</tr>

<tr>
<td align="center" valign="middle">
<img src="https://github.com/user-attachments/assets/65a5068e-49e7-4937-ad1b-4bd55af2e4b0" alt="Lorenz Butterfly" width="300" /><br />
<strong>Lorenz Butterfly</strong><br />
<sub><i>N</i> = 40,000 &middot; (<i>x</i><sub>0</sub>, <i>y</i><sub>0</sub>, <i>z</i><sub>0</sub>) = (6, 6, 6) &middot; <i>a</i> = 9, <i>b</i> = 28, <i>c</i> = 2, <i>d</i> = 10<sup>&minus;3</sup> &middot; &Delta;<i>t</i> = 1</sub>
</td>
<td align="center" valign="middle">

```math
\begin{aligned}
x' &= x + a(y - x)d \\
y' &= y + \bigl(x(b - z) - y\bigr)d \\
z' &= z + (xy - cz)d \\
\theta &= \tfrac{\pi t}{60} - \tfrac{x^2}{139} + \tfrac{z}{39} + 5.8(i \bmod 2) \\
X &= 3.7x(\sin\theta + 1.2) + 200 \\
Y &= 200 + \tfrac{z}{4}\sin\!\tfrac{\pi t}{60} + (79 - 5z)(-1)^i
\end{aligned}
```

</td>
</tr>

<tr>
<td align="center" valign="middle">
<img src="https://github.com/user-attachments/assets/f50240e5-1239-4a04-9810-ee54692642a7" alt="Anemone" width="300" /><br />
<strong>Anemone</strong><br />
<sub><i>N</i> = 20,000 &middot; <i>y</i> = <i>i</i>/885 &middot; &Delta;<i>t</i> = &pi;/480</sub>
</td>
<td align="center" valign="middle">

```math
\begin{aligned}
k &= \bigl(5 + 4\sin(y + 4)\bigr)\cos\!\tfrac{i}{7} \\
e &= \tfrac{y}{5} - 8 \\
d &= \sqrt{k^2 + e^2} - \sin\!\left(2t - \tfrac{k^2}{9}\right) \\
q &= 3\sin 2k + 19\sin(3t - d) + 90 \\
  &\quad + \tfrac{ky}{12}\bigl(5 + \sin(6e - 5d)\bigr) \\
c &= \tfrac{d}{2} - t \\
X &= q\sin c + 200 \\
Y &= q\cos c + 9d + 150
\end{aligned}
```

</td>
</tr>

<tr>
<td align="center" valign="middle">
<img src="https://github.com/user-attachments/assets/bb2ed2a0-6e1e-4ad0-b84f-0021fdd02b71" alt="Kelp Leaf" width="300" /><br />
<strong>Kelp Leaf</strong><br />
<sub><i>N</i> = 20,000 &middot; <i>y</i> = <i>i</i>/598 &middot; &Delta;<i>t</i> = &pi;/120</sub>
</td>
<td align="center" valign="middle">

```math
\begin{aligned}
k &= (4 + \sin 2y)\cos\!\tfrac{i}{7},\quad e = \tfrac{y}{5} - 11 \\
d &= \sqrt{k^2 + e^2} \\
q &= 99 + 3\sin 3k \\
  &\quad + \tfrac{ky}{18}\bigl(e + 2\sin(3t - d) + \sin 9e\bigr) \\
c &= \tfrac{d}{6} - \tfrac{e}{9} - \tfrac{t}{3} + \tfrac{\sin(3t - 3e - 2d)}{9} \\
X &= q\sin c + 200,\quad Y = q\cos c + 200
\end{aligned}
```

</td>
</tr>

</tbody>
</table>

## Features

- **16 creatures** including the **Lorenz Butterfly** attractor, **Jellyfish**, **Scarab**, **Gargoyle**, **Sea Feather**, **Ouroboros**, **Leviathan**, **Anemone**, **Kelp Leaf**, and more.
- **Native Rust Wayland overlay** (`smithay-client-toolkit` + `wl_shm`): runs completely out-of-process so it puts **zero rendering load** on `omarchy-shell`'s main thread.
- **Fresh Fisher-Yates shuffle** on every launch.
- **Adapts to your display:** supports multi-monitor (with independent per-output rendering buffers), HiDPI buffer scaling, automatic bounds fitting on narrow/portrait monitors (keeping creatures upright when `height > width`), dynamic bloom grid scaling (`720p`–`4K+`), and resolution-scaled splat radii.
- **Zero-config install & clean removal:** automatically detects your architecture (`x86_64` for Intel/AMD, `aarch64` for Apple Silicon/Snapdragon/ARM), downloads the checksum-verified GitHub Actions release binary (no Rust required), suppresses the built-in `ttfx` idle launch via `idle.screensaver: 0` (leaving Omarchy's `screensaver-off` toggle working natively for this plugin), overrides the Omarchy Menu → System → Screensaver button when not already customized, and restores your previous settings on disable or removal.
- **Respects Omarchy idle state:** honors `omarchy toggle screensaver` (`screensaver-off`), `stay-awake`, `org.freedesktop.ScreenSaver` app inhibitors, and closes automatically when the session locks.

## Installation

One command:

```bash
omarchy plugin add https://github.com/cengborg/math-menagerie-screensaver --enable
```

> **Verified snapshots vs. `HEAD`:** `omarchy plugin add` and `omarchy plugin update` do not take a version flag—they clone/fast-forward `main`. To install only a Marketplace-verified commit SHA, install/update through the Omarchy Plugin Manager. Either way, `fetch-binary.sh` and `bin/.release-tag` pin the exact prebuilt binary release downloaded on startup.

On first run, the plugin will automatically:
1. Detect your CPU architecture (`x86_64` or `aarch64`), download the matching prebuilt binary built by GitHub Actions from the pinned release tag, and verify it against the pinned SHA-256 digest in `fetch-binary.sh` with HTTPS-only, timeout, and size limits (no Rust install needed).
2. Save your previous `idle.screensaver` value in `~/.local/state/omarchy/math-menagerie-owned-idle-screensaver` and set `idle.screensaver: 0` in `~/.config/omarchy/shell.json` so Omarchy's built-in `ttfx` idle launch never fires, while **leaving `screensaver-off` free** so `omarchy toggle screensaver` and the Trigger → Screensaver On/Off menu toggle control this plugin natively. (Upgrading from `v1.0.5` or earlier also releases the legacy owned `screensaver-off` toggle automatically.)
3. Add a `system.screensaver` override in `~/.config/omarchy/extensions/omarchy-menu.jsonc` (only if you don't already have one) so the Omarchy Menu → System → Screensaver button launches your creatures.

> **External dependencies:** `python3` (used by `integrate.py` with stdlib only; already shipped with Omarchy for `omarchy.idle`).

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

### Configuration (optional)

You can customize the plugin by adding optional fields to its entry in `~/.config/omarchy/shell.json` (defaults shown):

```json
{
  "id": "io.github.cengborg.math-menagerie-screensaver",
  "timeoutSeconds": 150,
  "cycleSeconds": 28,
  "fps": 20,
  "hidpi": false,
  "autoDownload": true,
  "claimIdleScreensaver": true,
  "claimMenuButton": true
}
```

- Set `timeoutSeconds: 0` to disable idle launching (IPC-only). When omitted, it inherits your previous `idle.screensaver` value (or `150`).
- Set `cycleSeconds: 0` to disable automatic creature cycling.
- Set `hidpi: true` to allow native buffer scaling above `1920×1080` on 4K/HiDPI displays (uses more CPU and memory).
- Set `autoDownload: false` to disable automatic binary downloads (build with `build.sh` instead).
- Set `claimIdleScreensaver: false` to manage `idle.screensaver` in `shell.json` yourself (also restores your saved value if this plugin changed it; `claimScreensaverOff: false` is kept as a legacy alias).
- Set `claimMenuButton: false` to manage `system.screensaver` in `~/.config/omarchy/extensions/omarchy-menu.jsonc` yourself (also removes the plugin's override if it added it).

### Updating

```bash
omarchy plugin update io.github.cengborg.math-menagerie-screensaver
omarchy restart shell
```

Prebuilt binaries are stamped with their release tag (`bin/.release-tag`), so updating the plugin automatically fetches the new pinned binary on restart without overwriting local source builds from `build.sh`.

### Benchmark

```bash
~/.config/omarchy/plugins/io.github.cengborg.math-menagerie-screensaver/bin/creatures-screensaver --bench
```

## Removal

```bash
omarchy plugin remove io.github.cengborg.math-menagerie-screensaver
```

When disabled or removed, the plugin automatically restores your previous `idle.screensaver` value and removes its `system.screensaver` menu override (only if the plugin added them).

## License

MIT — see [LICENSE](LICENSE).
