mod creatures;

use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use calloop::signals::{Signal, Signals};
use calloop::timer::{TimeoutAction, Timer};
use calloop::{EventLoop, LoopHandle};
use calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState};
use smithay_client_toolkit::delegate_compositor;
use smithay_client_toolkit::delegate_keyboard;
use smithay_client_toolkit::delegate_layer;
use smithay_client_toolkit::delegate_output;
use smithay_client_toolkit::delegate_pointer;
use smithay_client_toolkit::delegate_registry;
use smithay_client_toolkit::delegate_seat;
use smithay_client_toolkit::delegate_shm;
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::registry_handlers;
use smithay_client_toolkit::seat::keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers};
use smithay_client_toolkit::seat::pointer::{PointerEvent, PointerEventKind, PointerHandler};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::wlr_layer::{
    Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
    LayerSurfaceConfigure,
};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shm::slot::SlotPool;
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface};
use wayland_client::{Connection, QueueHandle};

use creatures::{Cache, CREATURES};

const BASE_FPS: f32 = 20.0;
const MAX_DEFAULT_PIXELS: u64 = 1920 * 1080;

struct Rng(u64);

impl Rng {
    fn from_clock() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9e37_79b9_7f4a_7c15);
        let pid = std::process::id() as u64;
        let seed = nanos ^ pid.rotate_left(17) ^ 0xbf58_476d_1ce4_e5b9;
        Self(if seed == 0 { 0xdead_beef_cafe_babe } else { seed })
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u32 << 24) as f32)
    }

    fn shuffle(&mut self, items: &mut [usize]) {
        for i in (1..items.len()).rev() {
            let j = (self.next_u64() as usize) % (i + 1);
            items.swap(i, j);
        }
    }
}

#[derive(Clone, Copy)]
struct Theme {
    bg: (u8, u8, u8),
    accent: (u8, u8, u8),
}

fn parse_hex(s: &str) -> Option<(u8, u8, u8)> {
    let hex = s.trim().trim_matches('"').trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some((r, g, b))
}

fn theme_colors_path() -> Option<String> {
    if let Ok(state_home) = env::var("XDG_STATE_HOME") {
        let trimmed = state_home.trim_end_matches('/');
        if trimmed.starts_with('/') {
            return Some(format!("{trimmed}/omarchy/current/theme/colors.toml"));
        }
    }
    let home = env::var("HOME").ok()?;
    if home.is_empty() {
        return None;
    }
    Some(format!("{home}/.local/state/omarchy/current/theme/colors.toml"))
}

fn load_theme() -> Theme {
    let mut theme = Theme {
        bg: (8, 9, 11),
        accent: (125, 174, 163),
    };
    let Some(path) = theme_colors_path() else {
        return theme;
    };
    let Ok(text) = fs::read_to_string(path) else {
        return theme;
    };
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let Some(rgb) = parse_hex(v) else {
            continue;
        };
        match k.trim() {
            "background" => {
                // Deep obsidian backdrop tinted subtly by the active theme.
                theme.bg = (
                    (rgb.0 as f32 * 0.16).clamp(3.0, 12.0) as u8,
                    (rgb.1 as f32 * 0.16).clamp(3.0, 12.0) as u8,
                    (rgb.2 as f32 * 0.20).clamp(4.0, 14.0) as u8,
                );
            }
            "accent" => theme.accent = rgb,
            _ => {}
        }
    }
    theme
}

#[inline]
fn add_rgb_px(dst: [u8; 4], r: i32, g: i32, b: i32) -> [u8; 4] {
    // Little-endian Xrgb8888 layout: [B, G, R, X].
    let db = dst[0] as i32;
    let dg = dst[1] as i32;
    let dr = dst[2] as i32;
    [
        (db + b).min(255) as u8,
        (dg + g).min(255) as u8,
        (dr + r).min(255) as u8,
        0xff,
    ]
}

#[inline]
fn pack_px(r: u8, g: u8, b: u8) -> [u8; 4] {
    [b, g, r, 0xff]
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn compute_dpi_scale(width: usize, height: usize) -> f32 {
    (width.min(height) as f32 / 1080.0).max(0.5)
}

#[derive(Clone, Copy)]
struct Mote {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    phase: f32,
    speed: f32,
    bright: f32,
    cool: f32,
}

struct MoteField {
    motes: Vec<Mote>,
    time: f32,
}

impl MoteField {
    fn new(count: usize) -> Self {
        let mut rng = Rng(
            0x517c_c1b7_2722_0a95
                ^ SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_nanos() as u64)
                    .unwrap_or(1),
        );
        let motes = (0..count)
            .map(|_| Mote {
                x: rng.next_f32(),
                y: rng.next_f32(),
                vx: (rng.next_f32() - 0.5) * 0.008,
                vy: -0.002 - rng.next_f32() * 0.007,
                phase: rng.next_f32() * std::f32::consts::TAU,
                speed: 0.4 + rng.next_f32() * 1.1,
                bright: 0.28 + rng.next_f32() * 0.55,
                cool: rng.next_f32(),
            })
            .collect();
        Self { motes, time: 0.0 }
    }

    fn advance(&mut self, dt_secs: f32) {
        self.time += dt_secs;
        for m in &mut self.motes {
            m.x += m.vx * dt_secs;
            m.y += m.vy * dt_secs;
            if m.x < 0.0 {
                m.x += 1.0;
            } else if m.x >= 1.0 {
                m.x -= 1.0;
            }
            if m.y < 0.0 {
                m.y += 1.0;
            } else if m.y >= 1.0 {
                m.y -= 1.0;
            }
        }
    }

    #[inline]
    fn draw(
        &self,
        pixels: &mut [[u8; 4]],
        width: usize,
        height: usize,
        accent: (u8, u8, u8),
        dpi: f32,
    ) {
        if width < 3 || height < 3 {
            return;
        }
        let t = self.time;
        let scaled = dpi > 1.05;
        let wf = width as i32;
        let hf = height as i32;
        for m in &self.motes {
            let twinkle = 0.55 + 0.45 * (t * m.speed + m.phase).sin();
            let a = m.bright * twinkle * 0.44;
            let r = (lerp(245.0, lerp(230.0, accent.0 as f32, 0.25), m.cool) * a) as i32;
            let g = (lerp(247.0, lerp(235.0, accent.1 as f32, 0.25), m.cool) * a) as i32;
            let b = (lerp(250.0, lerp(242.0, accent.2 as f32, 0.25), m.cool) * a) as i32;
            let px = (m.x * (width as f32 - 2.0)) as usize;
            let py = (m.y * (height as f32 - 2.0)) as usize;
            if !scaled {
                let idx = py * width + px;
                pixels[idx] = add_rgb_px(pixels[idx], r, g, b);
                // Tiny soft cross on brighter motes.
                if m.bright > 0.58 {
                    let hr = r / 3;
                    let hg = g / 3;
                    let hb = b / 3;
                    if px > 0 {
                        pixels[idx - 1] = add_rgb_px(pixels[idx - 1], hr, hg, hb);
                    }
                    if px + 1 < width {
                        pixels[idx + 1] = add_rgb_px(pixels[idx + 1], hr, hg, hb);
                    }
                    if py > 0 {
                        pixels[idx - width] = add_rgb_px(pixels[idx - width], hr, hg, hb);
                    }
                    if py + 1 < height {
                        pixels[idx + width] = add_rgb_px(pixels[idx + width], hr, hg, hb);
                    }
                }
            } else {
                // Scale mote radius with DPI so ambient dust stays physically sized.
                let radius = if m.bright > 0.58 {
                    (dpi * 1.65).clamp(1.0, 6.0)
                } else {
                    (dpi * 0.95).clamp(1.0, 4.0)
                };
                let ir = radius.ceil() as i32;
                let inv_r = 1.0 / radius;
                let pxi = px as i32;
                let pyi = py as i32;
                for dy in -ir..=ir {
                    let ny = pyi + dy;
                    if ny < 0 || ny >= hf {
                        continue;
                    }
                    let dy2 = (dy * dy) as f32;
                    let row = ny as usize * width;
                    for dx in -ir..=ir {
                        let nx = pxi + dx;
                        if nx < 0 || nx >= wf {
                            continue;
                        }
                        let dist = ((dx * dx) as f32 + dy2).sqrt();
                        if dist >= radius {
                            continue;
                        }
                        let u = 1.0 - dist * inv_r;
                        let w = if m.bright > 0.58 { u * u } else { u };
                        let idx = row + nx as usize;
                        pixels[idx] = add_rgb_px(
                            pixels[idx],
                            (r as f32 * w) as i32,
                            (g as f32 * w) as i32,
                            (b as f32 * w) as i32,
                        );
                    }
                }
            }
        }
    }
}

/// Per-output rendering state so multi-monitor setups never thrash buffers or
/// double-decay CRT phosphor persistence across surfaces.
struct SurfaceRenderer {
    hits: Vec<u8>,
    touched: Vec<usize>,
    // 1080p-normalized density grid used on HiDPI outputs (>1080p) so hit-level
    // distribution and bloom energy stay identical across resolutions while
    // geometry remains crisp at native pixel resolution.
    density: Vec<u8>,
    dens_touched: Vec<usize>,
    dens_w: usize,
    dens_h: usize,
    // Sparse max-composited core splat buffer (HiDPI only): packs
    // (weight_0_255 << 3) | level_1_6 so dense clusters never blow out.
    splat_buf: Vec<u16>,
    splat_touched: Vec<usize>,
    // Precomputed DPI-scaled splat & halo kernels (rebuilt only on resize).
    core_offsets: Vec<(i32, i32, u8)>,
    core_ir: i32,
    halo_offsets: Vec<(i32, i32, i32)>,
    bg_buf: Vec<[u8; 4]>,
    bloom_div: usize,
    bloom_w: usize,
    bloom_h: usize,
    bloom_a: Vec<[f32; 3]>,
    bloom_b: Vec<[f32; 3]>,
    // Sparse CRT phosphor persistence buffer.
    persist: Vec<u32>,
    persist_touched: Vec<usize>,
    persist_next: Vec<usize>,
    persist_creature: Option<usize>,
    width: usize,
    height: usize,
    dpi: f32,
    theme: Theme,
}

impl SurfaceRenderer {
    fn new(theme: Theme) -> Self {
        Self {
            hits: Vec::new(),
            touched: Vec::with_capacity(42_000),
            density: Vec::new(),
            dens_touched: Vec::with_capacity(42_000),
            dens_w: 0,
            dens_h: 0,
            splat_buf: Vec::new(),
            splat_touched: Vec::with_capacity(96_000),
            core_offsets: Vec::new(),
            core_ir: 0,
            halo_offsets: Vec::new(),
            bg_buf: Vec::new(),
            bloom_div: 4,
            bloom_w: 0,
            bloom_h: 0,
            bloom_a: Vec::new(),
            bloom_b: Vec::new(),
            persist: Vec::new(),
            persist_touched: Vec::with_capacity(64_000),
            persist_next: Vec::with_capacity(64_000),
            persist_creature: None,
            width: 0,
            height: 0,
            dpi: 1.0,
            theme,
        }
    }

    fn ensure_size(&mut self, width: usize, height: usize) {
        let size = width * height;
        if self.width == width && self.height == height && self.hits.len() == size {
            return;
        }
        self.width = width;
        self.height = height;
        self.dpi = compute_dpi_scale(width, height);
        self.hits.clear();
        self.hits.resize(size, 0);

        if self.dpi > 1.02 {
            self.dens_w = ((width as f32 / self.dpi).round() as usize).max(1);
            self.dens_h = ((height as f32 / self.dpi).round() as usize).max(1);
            let dsize = self.dens_w * self.dens_h;
            self.density.clear();
            self.density.resize(dsize, 0);
            self.splat_buf.clear();
            self.splat_buf.resize(size, 0);

            // Precompute DPI-scaled round core footprint (unit = 255 at center).
            let core_rad = (self.dpi * 0.68).clamp(0.75, 2.5);
            self.core_ir = core_rad.ceil() as i32;
            self.core_offsets.clear();
            for dy in -self.core_ir..=self.core_ir {
                for dx in -self.core_ir..=self.core_ir {
                    let dist = ((dx * dx + dy * dy) as f32).sqrt();
                    let w = if dx == 0 && dy == 0 {
                        1.0
                    } else if dist <= core_rad + 0.35 {
                        (1.0 - dist / (core_rad + 0.65)).clamp(0.0, 1.0)
                    } else {
                        continue;
                    };
                    let w8 = (w * 255.0).round() as u8;
                    if w8 >= 24 {
                        self.core_offsets.push((dx, dy, w8));
                    }
                }
            }

            // Precompute DPI-scaled halo kernel once per resize; normalized to
            // match 1080p's total halo flux (4 neighbors × 1.0, scaled by dpi²).
            let halo_rad = (self.dpi * 1.10).clamp(1.2, 3.2);
            let halo_ir = halo_rad.ceil() as i32;
            let mut raw_halo: Vec<(i32, i32, i32)> = Vec::new();
            for dy in -halo_ir..=halo_ir {
                for dx in -halo_ir..=halo_ir {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let dist = ((dx * dx + dy * dy) as f32).sqrt();
                    if dist >= halo_rad + 0.35 {
                        continue;
                    }
                    let w = (1.0 - dist / (halo_rad + 0.35)).clamp(0.0, 1.0);
                    raw_halo.push((dx, dy, (w * 256.0).round() as i32));
                }
            }
            let halo_wsum: i32 = raw_halo.iter().map(|&(_, _, w)| w).sum::<i32>().max(1);
            let halo_scale_256 =
                ((4.0 * 256.0 * (self.dpi * self.dpi)) / halo_wsum as f32).round() as i32;
            self.halo_offsets.clear();
            for (dx, dy, w) in raw_halo {
                let sw = (w * halo_scale_256) >> 8;
                if sw > 12 {
                    self.halo_offsets.push((dx, dy, sw));
                }
            }
            if self.halo_offsets.is_empty() {
                self.halo_offsets.push((-1, 0, 256));
                self.halo_offsets.push((1, 0, 256));
                self.halo_offsets.push((0, -1, 256));
                self.halo_offsets.push((0, 1, 256));
            }
        } else {
            self.dens_w = width;
            self.dens_h = height;
            self.density.clear();
            self.splat_buf.clear();
            self.core_offsets.clear();
            self.core_ir = 0;
            self.halo_offsets.clear();
        }
        self.dens_touched.clear();
        self.splat_touched.clear();

        // Precompute near-black backdrop with a subtle radial vignette.
        self.bg_buf.clear();
        self.bg_buf.resize(size, [0; 4]);
        let br = self.theme.bg.0 as f32;
        let bg = self.theme.bg.1 as f32;
        let bb = self.theme.bg.2 as f32;
        let cx = width as f32 * 0.5;
        let cy = height as f32 * 0.5;
        let inv_rx = 1.0 / (cx.max(1.0) * 1.15);
        let inv_ry = 1.0 / (cy.max(1.0) * 1.15);
        for y in 0..height {
            let dy = (y as f32 - cy) * inv_ry;
            let dy2 = dy * dy;
            let row = y * width;
            for x in 0..width {
                let dx = (x as f32 - cx) * inv_rx;
                let dist2 = (dx * dx + dy2).min(1.8);
                // Slightly brighter deep navy/obsidian core fading to near-pure black edges.
                let vig = (1.0 - dist2 * 0.42).max(0.22);
                let lift = (1.0 - dist2 * 0.65).max(0.0);
                let r = (br * vig + self.theme.accent.0 as f32 * 0.032 * lift).clamp(0.0, 255.0) as u8;
                let g = (bg * vig + self.theme.accent.1 as f32 * 0.032 * lift).clamp(0.0, 255.0) as u8;
                let b = (bb * vig + self.theme.accent.2 as f32 * 0.040 * lift).clamp(0.0, 255.0) as u8;
                self.bg_buf[row + x] = pack_px(r, g, b);
            }
        }

        // Dynamic bloom downsample (~270px tall regardless of resolution)
        // keeps bloom halo size & CPU cost consistent from 720p to 4K+.
        self.bloom_div = ((height + 135) / 270).clamp(2, 12);
        self.bloom_w = (width + self.bloom_div - 1) / self.bloom_div;
        self.bloom_h = (height + self.bloom_div - 1) / self.bloom_div;
        let bsize = self.bloom_w * self.bloom_h;
        self.bloom_a.clear();
        self.bloom_a.resize(bsize, [0.0; 3]);
        self.bloom_b.clear();
        self.bloom_b.resize(bsize, [0.0; 3]);

        // Reset sparse phosphor persistence buffer on resize.
        self.persist.clear();
        self.persist.resize(size, 0);
        self.persist_touched.clear();
        self.persist_next.clear();
    }

    fn box_blur_separable(&mut self, radius: usize) {
        let bw = self.bloom_w;
        let bh = self.bloom_h;
        let inv_denom = 1.0 / ((2 * radius + 1) as f32);

        // Horizontal: bloom_a -> bloom_b
        for y in 0..bh {
            let row = y * bw;
            let mut sr = 0.0f32;
            let mut sg = 0.0f32;
            let mut sb = 0.0f32;
            for x in 0..=radius.min(bw.saturating_sub(1)) {
                let p = self.bloom_a[row + x];
                sr += p[0];
                sg += p[1];
                sb += p[2];
            }
            for x in 0..bw {
                self.bloom_b[row + x] = [sr * inv_denom, sg * inv_denom, sb * inv_denom];
                let add_x = x + radius + 1;
                if add_x < bw {
                    let p = self.bloom_a[row + add_x];
                    sr += p[0];
                    sg += p[1];
                    sb += p[2];
                }
                if x >= radius {
                    let p = self.bloom_a[row + x - radius];
                    sr -= p[0];
                    sg -= p[1];
                    sb -= p[2];
                }
            }
        }

        // Vertical: bloom_b -> bloom_a
        for x in 0..bw {
            let mut sr = 0.0f32;
            let mut sg = 0.0f32;
            let mut sb = 0.0f32;
            for y in 0..=radius.min(bh.saturating_sub(1)) {
                let p = self.bloom_b[y * bw + x];
                sr += p[0];
                sg += p[1];
                sb += p[2];
            }
            for y in 0..bh {
                self.bloom_a[y * bw + x] = [sr * inv_denom, sg * inv_denom, sb * inv_denom];
                let add_y = y + radius + 1;
                if add_y < bh {
                    let p = self.bloom_b[add_y * bw + x];
                    sr += p[0];
                    sg += p[1];
                    sb += p[2];
                }
                if y >= radius {
                    let p = self.bloom_b[(y - radius) * bw + x];
                    sr -= p[0];
                    sg -= p[1];
                    sb -= p[2];
                }
            }
        }
    }

    fn apply_bloom(&mut self, pixels: &mut [[u8; 4]], width: usize, height: usize) {
        // Two wider passes approximate a smooth, wide overdriven CRT phosphor halo.
        self.box_blur_separable(4);
        self.box_blur_separable(4);

        let bw = self.bloom_w;
        let bh = self.bloom_h;
        if bw == 0 || bh == 0 {
            return;
        }
        let bdiv = self.bloom_div;
        let half = bdiv / 2;

        // Zero-shift bilinear upsample using 16.16 fixed-point row stepping
        // so HiDPI halos stay silky smooth without square blocks or float overhead.
        let y_steps = bh + 1;
        let x_steps = bw + 1;
        for gy in 0..y_steps {
            let y0 = if gy == 0 { 0 } else { (gy - 1) * bdiv + half };
            let y1 = if gy == bh { height } else { (gy * bdiv + half).min(height) };
            if y0 >= y1 {
                continue;
            }
            let by0 = gy.saturating_sub(1);
            let by1 = gy.min(bh - 1);
            let row0 = by0 * bw;
            let row1 = by1 * bw;
            let dy_span = (y1 - y0).max(1) as f32;
            let inv_dy = 1.0 / dy_span;

            for gx in 0..x_steps {
                let x0 = if gx == 0 { 0 } else { (gx - 1) * bdiv + half };
                let x1 = if gx == bw { width } else { (gx * bdiv + half).min(width) };
                if x0 >= x1 {
                    continue;
                }
                let bx0 = gx.saturating_sub(1);
                let bx1 = gx.min(bw - 1);
                let c00 = self.bloom_a[row0 + bx0];
                let c10 = self.bloom_a[row0 + bx1];
                let c01 = self.bloom_a[row1 + bx0];
                let c11 = self.bloom_a[row1 + bx1];
                // Skip completely dark quadrants immediately.
                let max_ch = (c00[0] + c00[1] + c00[2])
                    .max(c10[0] + c10[1] + c10[2])
                    .max(c01[0] + c01[1] + c01[2])
                    .max(c11[0] + c11[1] + c11[2]);
                if max_ch < 1.0 {
                    continue;
                }
                let inv_dx = 1.0 / (x1 - x0).max(1) as f32;
                let fp = 65536.0f32;
                let mut row_l_r = c00[0];
                let mut row_l_g = c00[1];
                let mut row_l_b = c00[2];
                let mut row_r_r = c10[0];
                let mut row_r_g = c10[1];
                let mut row_r_b = c10[2];
                let dly_r = (c01[0] - c00[0]) * inv_dy;
                let dly_g = (c01[1] - c00[1]) * inv_dy;
                let dly_b = (c01[2] - c00[2]) * inv_dy;
                let dry_r = (c11[0] - c10[0]) * inv_dy;
                let dry_g = (c11[1] - c10[1]) * inv_dy;
                let dry_b = (c11[2] - c10[2]) * inv_dy;
                // Sample at pixel centers (+0.5 * inv_dy).
                row_l_r += dly_r * 0.5;
                row_l_g += dly_g * 0.5;
                row_l_b += dly_b * 0.5;
                row_r_r += dry_r * 0.5;
                row_r_g += dry_g * 0.5;
                row_r_b += dry_b * 0.5;

                for y in y0..y1 {
                    let dr_f = (row_r_r - row_l_r) * inv_dx;
                    let dg_f = (row_r_g - row_l_g) * inv_dx;
                    let db_f = (row_r_b - row_l_b) * inv_dx;
                    let mut r_fp = ((row_l_r + dr_f * 0.5) * fp) as i32;
                    let mut g_fp = ((row_l_g + dg_f * 0.5) * fp) as i32;
                    let mut b_fp = ((row_l_b + db_f * 0.5) * fp) as i32;
                    let dr_fp = (dr_f * fp) as i32;
                    let dg_fp = (dg_f * fp) as i32;
                    let db_fp = (db_f * fp) as i32;
                    let base = y * width;
                    for p in &mut pixels[base + x0..base + x1] {
                        let rb = (r_fp.max(0) >> 16) as u8;
                        let gb = (g_fp.max(0) >> 16) as u8;
                        let bb = (b_fp.max(0) >> 16) as u8;
                        p[0] = p[0].saturating_add(bb);
                        p[1] = p[1].saturating_add(gb);
                        p[2] = p[2].saturating_add(rb);
                        r_fp += dr_fp;
                        g_fp += dg_fp;
                        b_fp += db_fp;
                    }
                    row_l_r += dly_r;
                    row_l_g += dly_g;
                    row_l_b += dly_b;
                    row_r_r += dry_r;
                    row_r_g += dry_g;
                    row_r_b += dry_b;
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_into(
        &mut self,
        pixels: &mut [[u8; 4]],
        width: usize,
        height: usize,
        meta_idx: usize,
        cache: &Cache,
        motes: &MoteField,
        phase: f32,
        opacity: f32,
        scatter: f32,
    ) {
        let size = match width.checked_mul(height) {
            Some(s) if s > 0 => s,
            _ => return,
        };
        if pixels.len() < size {
            return;
        }
        let pixels = &mut pixels[..size];
        let meta = &CREATURES[meta_idx];
        self.ensure_size(width, height);

        // Instant memcpy of precomputed obsidian + vignette background directly into SHM canvas.
        pixels.copy_from_slice(&self.bg_buf);

        // Subtle drifting ambient dust motes behind the creature.
        let dpi = self.dpi;
        let use_hidpi_density = dpi > 1.02;
        motes.draw(pixels, width, height, self.theme.accent, dpi);

        // Faint CRT tube persistence decay (sparse list, clears cleanly on creature swap).
        if self.persist_creature != Some(meta_idx) {
            for &idx in &self.persist_touched {
                self.persist[idx] = 0;
            }
            self.persist_touched.clear();
            self.persist_creature = Some(meta_idx);
        } else {
            self.persist_next.clear();
            for &idx in &self.persist_touched {
                let p = self.persist[idx];
                // Clean neutral phosphor decay (~68% retention).
                let nr = (((p >> 16) & 0xff) * 172) >> 8;
                let ng = (((p >> 8) & 0xff) * 172) >> 8;
                let nb = ((p & 0xff) * 172) >> 8;
                if nr > 2 || ng > 2 || nb > 2 {
                    self.persist[idx] = (nr << 16) | (ng << 8) | nb;
                    pixels[idx] = add_rgb_px(pixels[idx], nr as i32, ng as i32, nb as i32);
                    self.persist_next.push(idx);
                } else {
                    self.persist[idx] = 0;
                }
            }
            std::mem::swap(&mut self.persist_touched, &mut self.persist_next);
        }

        // Sparse-clear previous hit buffer, HiDPI density/splat buffers & bloom seed buffer.
        for &idx in &self.touched {
            self.hits[idx] = 0;
        }
        self.touched.clear();
        if use_hidpi_density {
            for &didx in &self.dens_touched {
                self.density[didx] = 0;
            }
            self.dens_touched.clear();
            for &sidx in &self.splat_touched {
                self.splat_buf[sidx] = 0;
            }
            self.splat_touched.clear();
        }
        for b in &mut self.bloom_a {
            *b = [0.0; 3];
        }

        let cx = meta.cx;
        let cy = meta.cy;
        // Keep horizontal 90° rotation only on landscape outputs; portrait displays
        // keep creatures upright naturally.
        let rotate90 = meta.rotate90 && width >= height;
        let (eff_w, eff_h) = if rotate90 {
            (meta.bh, meta.bw)
        } else {
            (meta.bw, meta.bh)
        };
        let base_scale = (height as f32 / 400.0) * 0.90 * meta.scale;
        let max_w_scale = (width as f32 * 0.94) / eff_w.max(1.0);
        let max_h_scale = (height as f32 * 0.94) / eff_h.max(1.0);
        let unit_scale = base_scale.min(max_w_scale).min(max_h_scale);
        let half_w = width as f32 * 0.5;
        let half_h = height as f32 * 0.5;
        let wf = width as i32;
        let hf = height as i32;
        let dens_w = self.dens_w;
        let dens_h = self.dens_h;
        let dens_sx = dens_w as f32 / width as f32;
        let dens_sy = dens_h as f32 / height as f32;

        // Smooth particle-scatter amount (0 = intact, 1 = dispersed).
        let sc_amt = scatter * scatter;
        let sc_px = sc_amt * (height as f32 * 0.48);

        let hits = &mut self.hits;
        let touched = &mut self.touched;
        let density = &mut self.density;
        let dens_touched = &mut self.dens_touched;
        let mut pt_i = 0u32;

        cache.render(phase, |ox, oy| {
            pt_i = pt_i.wrapping_add(1);
            if !ox.is_finite() || !oy.is_finite() {
                return;
            }
            let (dx0, dy0) = if rotate90 {
                (oy - cy, -(ox - cx))
            } else {
                (ox - cx, oy - cy)
            };
            let mut sx = dx0 * unit_scale + half_w;
            let mut sy = dy0 * unit_scale + half_h;

            if sc_amt > 0.0005 {
                // Deterministic per-point radial + swirl scatter on transitions.
                let mut h = pt_i.wrapping_mul(0x9e37_79b9);
                h ^= h >> 16;
                let jitter = ((h & 0xff) as f32) / 255.0;
                let dx = sx - half_w;
                let dy = sy - half_h;
                let len = (dx * dx + dy * dy).sqrt().max(1.0);
                let push = sc_px * (0.35 + jitter * 1.15);
                let swirl = sc_amt * (jitter - 0.5) * 2.2;
                let (ss, cs) = swirl.sin_cos();
                let rx = dx * cs - dy * ss;
                let ry = dx * ss + dy * cs;
                sx = half_w + rx + (rx / len) * push;
                sy = half_h + ry + (ry / len) * push;
            }

            let ix = sx.floor() as i32;
            let iy = sy.floor() as i32;
            if ix < 0 || ix >= wf || iy < 0 || iy >= hf {
                return;
            }
            let idx = (iy as usize) * width + (ix as usize);
            if use_hidpi_density {
                if hits[idx] == 0 {
                    hits[idx] = 1;
                    touched.push(idx);
                }
                let bx = ((ix as f32 * dens_sx) as usize).min(dens_w - 1);
                let by = ((iy as f32 * dens_sy) as usize).min(dens_h - 1);
                let didx = by * dens_w + bx;
                let dv = density[didx];
                if dv == 0 {
                    density[didx] = 1;
                    dens_touched.push(didx);
                } else if dv < 6 {
                    density[didx] = dv + 1;
                }
            } else {
                let v = hits[idx];
                if v == 0 {
                    hits[idx] = 1;
                    touched.push(idx);
                } else if v < 6 {
                    hits[idx] = v + 1;
                }
            }
        });

        // Crisp white density ramp: faint silver-white filaments -> clean bright
        // white body -> pure white glowing cores (tiny whisper of theme tint).
        let ac = (
            self.theme.accent.0 as f32,
            self.theme.accent.1 as f32,
            self.theme.accent.2 as f32,
        );
        let pure_white = (255.0f32, 255.0f32, 255.0f32);

        let cool_base = (
            lerp(222.0, ac.0, 0.14),
            lerp(228.0, ac.1, 0.14),
            lerp(236.0, ac.2, 0.14),
        );
        let body_base = (
            lerp(246.0, ac.0, 0.05),
            lerp(248.0, ac.1, 0.05),
            lerp(250.0, ac.2, 0.05),
        );
        let warm = pure_white;

        let bw = self.bloom_w;
        let bh = self.bloom_h;
        let bdiv = self.bloom_div;

        let mut core_rgb = [(0i32, 0i32, 0i32); 7];
        let mut halo_rgb = [(0i32, 0i32, 0i32); 7];
        let mut bloom_rgb = [[0.0f32; 3]; 7];

        for level in 1..=6 {
            let (base_c, intensity, halo_mul, bloom_mul) = match level {
                1 => (cool_base, 0.58f32, 0.00f32, 0.06f32),
                2 => (
                    (
                        lerp(cool_base.0, body_base.0, 0.55),
                        lerp(cool_base.1, body_base.1, 0.55),
                        lerp(cool_base.2, body_base.2, 0.55),
                    ),
                    0.78,
                    0.26,
                    0.18,
                ),
                3 => (body_base, 0.96, 0.34, 0.42),
                4 => (
                    (
                        lerp(body_base.0, warm.0, 0.25),
                        lerp(body_base.1, warm.1, 0.25),
                        lerp(body_base.2, warm.2, 0.25),
                    ),
                    1.08,
                    0.42,
                    0.75,
                ),
                5 => (
                    (
                        lerp(body_base.0, warm.0, 0.48),
                        lerp(body_base.1, warm.1, 0.48),
                        lerp(body_base.2, warm.2, 0.48),
                    ),
                    1.18,
                    0.50,
                    1.15,
                ),
                _ => (
                    (
                        lerp(body_base.0, warm.0, 0.72),
                        lerp(body_base.1, warm.1, 0.72),
                        lerp(body_base.2, warm.2, 0.72),
                    ),
                    1.28,
                    0.58,
                    1.55,
                ),
            };
            let s = intensity * opacity;
            core_rgb[level] = (
                (base_c.0 * s).clamp(0.0, 255.0) as i32,
                (base_c.1 * s).clamp(0.0, 255.0) as i32,
                (base_c.2 * s).clamp(0.0, 255.0) as i32,
            );
            let hs = s * halo_mul;
            halo_rgb[level] = (
                (base_c.0 * hs).clamp(0.0, 255.0) as i32,
                (base_c.1 * hs).clamp(0.0, 255.0) as i32,
                (base_c.2 * hs).clamp(0.0, 255.0) as i32,
            );
            let bs = opacity * bloom_mul * 25.0;
            // Clean white overdriven phosphor glow.
            bloom_rgb[level] = [
                (base_c.0 * 1.06).min(255.0) * bs / 255.0,
                (base_c.1 * 1.06).min(255.0) * bs / 255.0,
                (base_c.2 * 1.08).min(255.0) * bs / 255.0,
            ];
        }

        let bloom_cap = 240.0;

        if use_hidpi_density {
            // Seed bloom once per 1080p-normalized density bin so bloom energy
            // matches 1080p exactly at 1440p, 4K, 5K, and beyond.
            for &didx in &self.dens_touched {
                let level = self.density[didx] as usize;
                if level >= 2 {
                    let dx = didx % dens_w;
                    let dy = didx / dens_w;
                    let bx = (dx.saturating_mul(bw) / dens_w).min(bw - 1);
                    let by = (dy.saturating_mul(bh) / dens_h).min(bh - 1);
                    let b = &mut self.bloom_a[by * bw + bx];
                    let add = bloom_rgb[level];
                    b[0] = (b[0] + add[0]).min(bloom_cap);
                    b[1] = (b[1] + add[1]).min(bloom_cap);
                    b[2] = (b[2] + add[2]).min(bloom_cap);
                }
            }

            // Max-composite the precomputed DPI-scaled core footprint into splat_buf
            // so dense clusters keep crisp detail and never blow out.
            let is_int_2x = dens_w * 2 == width && dens_h * 2 == height;
            let core_ir = self.core_ir as usize;
            let core_offsets = &self.core_offsets;
            let splat_buf = &mut self.splat_buf;
            let splat_touched = &mut self.splat_touched;
            for &idx in &self.touched {
                let x = idx % width;
                let y = idx / width;
                let (bx, by) = if is_int_2x {
                    (x >> 1, y >> 1)
                } else {
                    (
                        ((x as f32 * dens_sx) as usize).min(dens_w - 1),
                        ((y as f32 * dens_sy) as usize).min(dens_h - 1),
                    )
                };
                let level = self.density[by * dens_w + bx] as usize;
                let interior = x >= core_ir
                    && x + core_ir < width
                    && y >= core_ir
                    && y + core_ir < height;
                if interior {
                    for &(dx, dy, w8) in core_offsets {
                        let nidx = (idx as isize + dy as isize * width as isize + dx as isize) as usize;
                        let prev = splat_buf[nidx];
                        if prev == 0 {
                            splat_touched.push(nidx);
                            splat_buf[nidx] = ((w8 as u16) << 3) | (level as u16);
                        } else if (level as u32 * w8 as u32)
                            > ((prev & 0x7) as u32 * (prev >> 3) as u32)
                        {
                            splat_buf[nidx] = ((w8 as u16) << 3) | (level as u16);
                        }
                    }
                } else {
                    let xi = x as i32;
                    let yi = y as i32;
                    for &(dx, dy, w8) in core_offsets {
                        let nx = xi + dx;
                        let ny = yi + dy;
                        if nx < 0 || nx >= wf || ny < 0 || ny >= hf {
                            continue;
                        }
                        let nidx = ny as usize * width + nx as usize;
                        let prev = splat_buf[nidx];
                        if prev == 0 {
                            splat_touched.push(nidx);
                            splat_buf[nidx] = ((w8 as u16) << 3) | (level as u16);
                        } else if (level as u32 * w8 as u32)
                            > ((prev & 0x7) as u32 * (prev >> 3) as u32)
                        {
                            splat_buf[nidx] = ((w8 as u16) << 3) | (level as u16);
                        }
                    }
                }
            }

            // Composite core splats + seed DPI-scaled phosphor persistence.
            let seed_persist = scatter < 0.15;
            for &sidx in &self.splat_touched {
                let packed = self.splat_buf[sidx];
                let level = (packed & 0x7) as usize;
                let w = (packed >> 3) as i32;
                let (cr0, cg0, cb0) = core_rgb[level];
                let cr = (cr0 * w) >> 8;
                let cg = (cg0 * w) >> 8;
                let cb = (cb0 * w) >> 8;
                pixels[sidx] = add_rgb_px(pixels[sidx], cr, cg, cb);

                if seed_persist {
                    let pr = ((cr as u32) * 92) >> 8;
                    let pg = ((cg as u32) * 92) >> 8;
                    let pb = ((cb as u32) * 92) >> 8;
                    let prev = self.persist[sidx];
                    if prev == 0 {
                        self.persist_touched.push(sidx);
                    }
                    let nr = ((prev >> 16) & 0xff).max(pr);
                    let ng = ((prev >> 8) & 0xff).max(pg);
                    let nb = (prev & 0xff).max(pb);
                    self.persist[sidx] = (nr << 16) | (ng << 8) | nb;
                }
            }

            // Seed precomputed DPI-scaled soft halos once per dense bin (L2+).
            let inv_dens_sx = width as f32 / dens_w as f32;
            let inv_dens_sy = height as f32 / dens_h as f32;
            let halo_offsets = &self.halo_offsets;
            for &didx in &self.dens_touched {
                let level = self.density[didx] as usize;
                if level < 2 {
                    continue;
                }
                let dx_b = didx % dens_w;
                let dy_b = didx / dens_w;
                let (cx, cy) = if is_int_2x {
                    ((dx_b * 2 + 1) as i32, (dy_b * 2 + 1) as i32)
                } else {
                    (
                        ((dx_b as f32 + 0.5) * inv_dens_sx) as i32,
                        ((dy_b as f32 + 0.5) * inv_dens_sy) as i32,
                    )
                };
                let (hr0, hg0, hb0) = halo_rgb[level];
                for &(ox, oy, w256) in halo_offsets {
                    let nx = cx + ox;
                    let ny = cy + oy;
                    if nx < 0 || nx >= wf || ny < 0 || ny >= hf {
                        continue;
                    }
                    let nidx = ny as usize * width + nx as usize;
                    pixels[nidx] = add_rgb_px(
                        pixels[nidx],
                        (hr0 * w256) >> 8,
                        (hg0 * w256) >> 8,
                        (hb0 * w256) >> 8,
                    );
                }
            }
        } else {
            // Standard (<=1080p) fast path: 1:1 pixel density, crisp `+` dot splats + bloom seed.
            let splat_radius = (height as f32 / 1080.0).round().clamp(0.0, 1.0) as usize;
            for &idx in &self.touched {
                let level = self.hits[idx] as usize;
                let (cr, cg, cb) = core_rgb[level];
                pixels[idx] = add_rgb_px(pixels[idx], cr, cg, cb);

                // Seed CRT phosphor persistence with a subtle fraction of this frame's hit.
                if scatter < 0.15 {
                    let pr = ((cr as u32) * 92) >> 8;
                    let pg = ((cg as u32) * 92) >> 8;
                    let pb = ((cb as u32) * 92) >> 8;
                    let prev = self.persist[idx];
                    if prev == 0 {
                        self.persist_touched.push(idx);
                    }
                    let nr = ((prev >> 16) & 0xff).max(pr);
                    let ng = ((prev >> 8) & 0xff).max(pg);
                    let nb = (prev & 0xff).max(pb);
                    self.persist[idx] = (nr << 16) | (ng << 8) | nb;
                }

                let x = idx % width;
                let y = idx / width;

                if splat_radius >= 1 && level >= 2 {
                    let (hr, hg, hb) = halo_rgb[level];
                    if x > 0 {
                        pixels[idx - 1] = add_rgb_px(pixels[idx - 1], hr, hg, hb);
                    }
                    if x + 1 < width {
                        pixels[idx + 1] = add_rgb_px(pixels[idx + 1], hr, hg, hb);
                    }
                    if y > 0 {
                        pixels[idx - width] = add_rgb_px(pixels[idx - width], hr, hg, hb);
                    }
                    if y + 1 < height {
                        pixels[idx + width] = add_rgb_px(pixels[idx + width], hr, hg, hb);
                    }
                }

                if level >= 2 {
                    let bx = (x / bdiv).min(bw - 1);
                    let by = (y / bdiv).min(bh - 1);
                    let b = &mut self.bloom_a[by * bw + bx];
                    let add = bloom_rgb[level];
                    b[0] = (b[0] + add[0]).min(bloom_cap);
                    b[1] = (b[1] + add[1]).min(bloom_cap);
                    b[2] = (b[2] + add[2]).min(bloom_cap);
                }
            }
        }

        if opacity > 0.05 {
            self.apply_bloom(pixels, width, height);
        }
    }
}

struct OutputSurface {
    output: wl_output::WlOutput,
    layer: LayerSurface,
    renderer: SurfaceRenderer,
    logical_w: u32,
    logical_h: u32,
    scale: i32,
    configured: bool,
    frame_pending: bool,
    frame_requested_at: Instant,
}

fn effective_buffer_scale(logical_w: u32, logical_h: u32, output_scale: i32, allow_hidpi: bool) -> i32 {
    let max_scale = output_scale.clamp(1, 4);
    if allow_hidpi || logical_w == 0 || logical_h == 0 {
        return max_scale;
    }
    for s in (1..=max_scale).rev() {
        let pw = logical_w as u64 * s as u64;
        let ph = logical_h as u64 * s as u64;
        if pw.saturating_mul(ph) <= MAX_DEFAULT_PIXELS {
            return s;
        }
    }
    1
}

impl OutputSurface {
    fn effective_scale(&self, allow_hidpi: bool) -> i32 {
        effective_buffer_scale(self.logical_w, self.logical_h, self.scale, allow_hidpi)
    }

    fn pixel_size(&self, allow_hidpi: bool) -> (u32, u32) {
        let s = self.effective_scale(allow_hidpi) as u32;
        (self.logical_w.saturating_mul(s), self.logical_h.saturating_mul(s))
    }
}

struct App {
    registry_state: RegistryState,
    compositor_state: CompositorState,
    output_state: OutputState,
    seat_state: SeatState,
    shm: Shm,
    layer_shell: LayerShell,
    pool: SlotPool,
    qh: QueueHandle<Self>,
    _loop_handle: LoopHandle<'static, Self>,

    surfaces: Vec<OutputSurface>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,

    theme: Theme,
    motes: MoteField,
    rng: Rng,
    playlist: Vec<usize>,
    playlist_pos: usize,
    creature_idx: usize,
    cache: Cache,
    phase: f32,
    opacity: f32,
    scatter: f32,
    fading_to: Option<usize>,
    last_switch: Instant,
    last_tick: Instant,
    started_at: Instant,
    cycle_duration: Duration,
    frame_interval: Duration,
    hidpi: bool,
    last_pointer: Option<(f64, f64)>,
    status_file: Option<String>,
    status_error_logged: bool,
    exit: bool,
}

fn write_status_file(path: &str, contents: &str) -> io::Result<()> {
    let target = Path::new(path);
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid status file path"))?;

    match fs::symlink_metadata(target) {
        Ok(meta) => {
            if !meta.file_type().is_file() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "refusing to write to non-regular status path",
                ));
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }

    let parent = match target.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };

    let pid = std::process::id();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);

    // Create a unique sibling file with O_CREAT | O_EXCL (mode 0600) so we never
    // follow symlinks or open pre-existing files, hardlinks, or FIFOs, then
    // atomically rename it into place (which replaces the entry without following links).
    let mut created = None;
    for attempt in 0u32..16 {
        let tmp_path = parent.join(format!(".{file_name}.tmp.{pid}.{nanos}.{attempt}"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp_path)
        {
            Ok(file) => {
                created = Some((tmp_path, file));
                break;
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }

    let (tmp_path, mut file) = created
        .ok_or_else(|| io::Error::new(io::ErrorKind::AlreadyExists, "could not create temp file"))?;

    if let Err(e) = file.write_all(contents.as_bytes()).and_then(|()| file.flush()) {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }
    drop(file);

    if let Err(e) = fs::rename(&tmp_path, target) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }

    Ok(())
}

impl App {
    fn write_status(&mut self) {
        let Some(ref path) = self.status_file else {
            return;
        };
        if let Err(e) = write_status_file(path, &format!("{}\n", CREATURES[self.creature_idx].name)) {
            if !self.status_error_logged {
                eprintln!("creatures-screensaver: failed to write status file '{path}': {e}");
                self.status_error_logged = true;
            }
        }
    }

    fn begin_switch(&mut self, target_idx: usize) {
        let next = target_idx % CREATURES.len();
        if self.fading_to.is_some() || next == self.creature_idx {
            return;
        }
        self.fading_to = Some(next);
        self.last_switch = Instant::now();
    }

    fn next_creature(&mut self) {
        if self.fading_to.is_some() {
            return;
        }
        self.playlist_pos += 1;
        if self.playlist_pos >= self.playlist.len() {
            let prev = self.creature_idx;
            self.rng.shuffle(&mut self.playlist);
            // Avoid repeating the same creature across a reshuffle boundary.
            if self.playlist.len() > 1 && self.playlist[0] == prev {
                self.playlist.swap(0, 1);
            }
            self.playlist_pos = 0;
        }
        let target = self.playlist[self.playlist_pos];
        self.begin_switch(target);
    }

    fn prev_creature(&mut self) {
        if self.fading_to.is_some() {
            return;
        }
        if self.playlist_pos == 0 {
            self.playlist_pos = self.playlist.len() - 1;
        } else {
            self.playlist_pos -= 1;
        }
        let target = self.playlist[self.playlist_pos];
        self.begin_switch(target);
    }

    fn output_scale(&self, output: &wl_output::WlOutput) -> i32 {
        self.output_state
            .info(output)
            .map(|info| info.scale_factor.clamp(1, 4))
            .unwrap_or(1)
    }

    fn ensure_surface_for_output(&mut self, output: wl_output::WlOutput) {
        if self.surfaces.iter().any(|s| s.output == output) {
            return;
        }
        let scale = self.output_scale(&output);
        let surface = self.compositor_state.create_surface(&self.qh);
        surface.set_buffer_scale(if self.hidpi { scale } else { 1 });
        let layer = self.layer_shell.create_layer_surface(
            &self.qh,
            surface,
            Layer::Overlay,
            Some("omarchy-creatures-screensaver"),
            Some(&output),
        );
        layer.set_anchor(Anchor::all());
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        layer.commit();
        self.surfaces.push(OutputSurface {
            output,
            layer,
            renderer: SurfaceRenderer::new(self.theme),
            logical_w: 0,
            logical_h: 0,
            scale,
            configured: false,
            frame_pending: false,
            frame_requested_at: Instant::now(),
        });
    }

    fn tick(&mut self) {
        if self.exit {
            return;
        }

        let now = Instant::now();
        let dt_secs = now
            .saturating_duration_since(self.last_tick)
            .as_secs_f32()
            .clamp(0.0, 0.25);
        self.last_tick = now;

        // Advance simulation only when at least one surface can accept a frame.
        let frame_stall_limit = self.frame_interval.max(Duration::from_millis(250));
        let any_ready = self.surfaces.iter().any(|s| {
            let (pw, ph) = s.pixel_size(self.hidpi);
            s.configured
                && pw > 0
                && ph > 0
                && (!s.frame_pending || now.saturating_duration_since(s.frame_requested_at) >= frame_stall_limit)
        });
        if !any_ready {
            return;
        }

        self.motes.advance(dt_secs);

        // Auto-cycle on timer (cycle_duration == 0 disables auto-cycling).
        if !self.cycle_duration.is_zero()
            && self.fading_to.is_none()
            && self.last_switch.elapsed() >= self.cycle_duration
        {
            self.next_creature();
        }

        // Particle-scatter transition: disperse outward -> swap -> coalesce inward.
        let step = (dt_secs / 0.72).clamp(0.0, 0.35);
        if let Some(target) = self.fading_to {
            self.scatter = (self.scatter + step).min(1.0);
            self.opacity = (1.0 - self.scatter).max(0.0);
            if self.scatter >= 1.0 {
                self.creature_idx = target;
                self.cache = Cache::build(target);
                self.phase = 0.0;
                self.fading_to = None;
                self.write_status();
            }
        } else if self.scatter > 0.0 || self.opacity < 1.0 {
            self.scatter = (self.scatter - step).max(0.0);
            self.opacity = (1.0 - self.scatter).min(1.0);
        }

        // Keep creature animation speed consistent across different --fps settings.
        self.phase += CREATURES[self.creature_idx].dt * (dt_secs * BASE_FPS);

        for s in &mut self.surfaces {
            let eff_scale = s.effective_scale(self.hidpi);
            let (pw, ph) = s.pixel_size(self.hidpi);
            if !s.configured || pw == 0 || ph == 0 {
                continue;
            }
            if s.frame_pending && now.saturating_duration_since(s.frame_requested_at) < frame_stall_limit {
                continue;
            }
            let width = pw as usize;
            let height = ph as usize;
            let stride = (width * 4) as i32;
            let Ok((buffer, canvas)) = self.pool.create_buffer(
                width as i32,
                height as i32,
                stride,
                wl_shm::Format::Xrgb8888,
            ) else {
                continue;
            };

            let (pixels, _) = canvas.as_chunks_mut::<4>();
            s.renderer.draw_into(
                pixels,
                width,
                height,
                self.creature_idx,
                &self.cache,
                &self.motes,
                self.phase,
                self.opacity,
                self.scatter,
            );

            let surface = s.layer.wl_surface();
            surface.set_buffer_scale(eff_scale);
            surface.frame(&self.qh, surface.clone());
            s.frame_pending = true;
            s.frame_requested_at = now;
            surface.damage_buffer(0, 0, width as i32, height as i32);
            let _ = buffer.attach_to(surface);
            surface.commit();
        }
    }

    fn in_grace(&self) -> bool {
        self.started_at.elapsed() < Duration::from_millis(600)
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        new_factor: i32,
    ) {
        let scale = new_factor.clamp(1, 4);
        if let Some(s) = self.surfaces.iter_mut().find(|s| s.layer.wl_surface() == surface) {
            s.scale = scale;
            surface.set_buffer_scale(s.effective_scale(self.hidpi));
        }
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, _: u32) {
        if let Some(s) = self.surfaces.iter_mut().find(|s| s.layer.wl_surface() == surface) {
            s.frame_pending = false;
        }
    }
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        self.ensure_surface_for_output(output);
    }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        let new_scale = self.output_scale(&output);
        if let Some(s) = self.surfaces.iter_mut().find(|s| s.output == output) {
            s.scale = new_scale;
            s.layer.wl_surface().set_buffer_scale(s.effective_scale(self.hidpi));
        }
    }
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        self.surfaces.retain(|s| s.output != output);
    }
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.exit = true;
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _: u32,
    ) {
        let fallback_info = self
            .surfaces
            .iter()
            .find(|s| &s.layer == layer)
            .and_then(|s| self.output_state.info(&s.output));
        if let Some(s) = self.surfaces.iter_mut().find(|s| &s.layer == layer) {
            if let Some(ref info) = fallback_info {
                s.scale = info.scale_factor.clamp(1, 4);
            }
            if configure.new_size.0 > 0 && configure.new_size.1 > 0 {
                s.logical_w = configure.new_size.0;
                s.logical_h = configure.new_size.1;
            } else if let Some(info) = fallback_info {
                if let Some((w, h)) = info.logical_size {
                    s.logical_w = w.max(1) as u32;
                    s.logical_h = h.max(1) as u32;
                }
            }
            s.layer.wl_surface().set_buffer_scale(s.effective_scale(self.hidpi));
            s.configured = true;
            s.frame_pending = false;
        }
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, capability: Capability) {
        if capability == Capability::Keyboard && self.keyboard.is_none() {
            self.keyboard = self.seat_state.get_keyboard(qh, &seat, None).ok();
        }
        if capability == Capability::Pointer && self.pointer.is_none() {
            self.pointer = self.seat_state.get_pointer(qh, &seat).ok();
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, capability: Capability) {
        if capability == Capability::Keyboard {
            if let Some(kb) = self.keyboard.take() {
                kb.release();
            }
        }
        if capability == Capability::Pointer {
            if let Some(ptr) = self.pointer.take() {
                ptr.release();
            }
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl KeyboardHandler for App {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32, _: &[u32], _: &[Keysym]) {}
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32) {}
    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        match event.keysym {
            Keysym::Right | Keysym::l | Keysym::L | Keysym::n | Keysym::N => self.next_creature(),
            Keysym::Left | Keysym::h | Keysym::H | Keysym::p | Keysym::P => self.prev_creature(),
            _ => {
                if !self.in_grace() {
                    self.exit = true;
                }
            }
        }
    }
    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: KeyEvent) {}
    fn update_modifiers(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: Modifiers, _: u32) {}
}

impl PointerHandler for App {
    fn pointer_frame(&mut self, _: &Connection, _: &QueueHandle<Self>, pointer: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        for event in events {
            match event.kind {
                PointerEventKind::Enter { serial, .. } => {
                    pointer.set_cursor(serial, None, 0, 0);
                    self.last_pointer = Some(event.position);
                }
                PointerEventKind::Press { .. } => {
                    if !self.in_grace() {
                        self.exit = true;
                    }
                }
                PointerEventKind::Motion { .. } => {
                    if let Some((lx, ly)) = self.last_pointer {
                        let dx = event.position.0 - lx;
                        let dy = event.position.1 - ly;
                        if !self.in_grace() && dx * dx + dy * dy > 144.0 {
                            self.exit = true;
                        }
                    } else {
                        self.last_pointer = Some(event.position);
                    }
                }
                _ => {}
            }
        }
    }
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

delegate_compositor!(App);
delegate_output!(App);
delegate_shm!(App);
delegate_seat!(App);
delegate_keyboard!(App);
delegate_pointer!(App);
delegate_layer!(App);
delegate_registry!(App);

#[derive(Debug, PartialEq, Eq)]
enum Command {
    Run(Config),
    Bench,
    List,
    Help,
    Version,
}

#[derive(Debug, PartialEq, Eq)]
struct Config {
    explicit_start: Option<usize>,
    cycle_secs: u64,
    fps: u64,
    hidpi: bool,
    status_file: Option<String>,
}

fn print_usage() {
    println!(
        "Usage: creatures-screensaver [OPTIONS]\n\
         \n\
         Options:\n\
         \x20 --creature <NAME>    Start with the named creature\n\
         \x20 --cycle <SECONDS>    Auto-cycle interval (0 disables cycling; default: 28)\n\
         \x20 --fps <FPS>          Target frame rate, 1-120 (default: 20)\n\
         \x20 --hidpi              Allow HiDPI buffer scaling above 1920x1080\n\
         \x20 --status-file <PATH> Atomically write the active creature name to PATH\n\
         \x20 --list               List all creature names and exit\n\
         \x20 --bench              Run a 1920x1080 rendering benchmark and exit\n\
         \x20 -V, --version        Print version and exit\n\
         \x20 -h, --help           Print this help message and exit\n\
         \n\
         Options taking a value also accept the --flag=value form."
    );
}

fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Result<Command, String> {
    let args: Vec<String> = args.into_iter().collect();
    let mut explicit_start: Option<usize> = None;
    let mut cycle_secs = 28u64;
    let mut fps = 20u64;
    let mut hidpi = false;
    let mut status_file: Option<String> = None;
    let mut bench = false;

    let mut i = 1;
    while i < args.len() {
        let arg = args[i].as_str();
        let (flag, inline_val) = match arg.split_once('=') {
            Some((k, v)) if k.starts_with("--") => (k, Some(v)),
            _ => (arg, None),
        };
        let next_value = |i: &mut usize, name: &str| -> Result<String, String> {
            if let Some(v) = inline_val {
                return Ok(v.to_string());
            }
            let val = args
                .get(*i + 1)
                .ok_or_else(|| format!("missing value for {name}"))?;
            *i += 1;
            Ok(val.clone())
        };

        match flag {
            "-h" | "--help" if inline_val.is_none() => return Ok(Command::Help),
            "-V" | "--version" if inline_val.is_none() => return Ok(Command::Version),
            "--bench" if inline_val.is_none() => bench = true,
            "--list" if inline_val.is_none() => return Ok(Command::List),
            "--hidpi" if inline_val.is_none() => hidpi = true,
            "--creature" => {
                let name = next_value(&mut i, "--creature")?;
                let idx = creatures::index_by_name(&name)
                    .ok_or_else(|| format!("unknown creature: {name}"))?;
                explicit_start = Some(idx);
            }
            "--cycle" => {
                let raw = next_value(&mut i, "--cycle")?;
                cycle_secs = raw
                    .parse::<u64>()
                    .map_err(|_| format!("invalid value for --cycle: {raw}"))?;
            }
            "--fps" => {
                let raw = next_value(&mut i, "--fps")?;
                let parsed = raw
                    .parse::<u64>()
                    .map_err(|_| format!("invalid value for --fps: {raw}"))?;
                if !(1..=120).contains(&parsed) {
                    return Err(format!("--fps must be between 1 and 120 (got {parsed})"));
                }
                fps = parsed;
            }
            "--status-file" => {
                let p = next_value(&mut i, "--status-file")?;
                if p.is_empty() {
                    return Err("--status-file path cannot be empty".to_string());
                }
                status_file = Some(p);
            }
            _ => return Err(format!("unknown option: {arg}")),
        }
        i += 1;
    }

    if bench {
        return Ok(Command::Bench);
    }

    Ok(Command::Run(Config {
        explicit_start,
        cycle_secs,
        fps,
        hidpi,
        status_file,
    }))
}

fn run_benchmark() {
    let theme = load_theme();
    let mut renderer = SurfaceRenderer::new(theme);
    let mut motes = MoteField::new(72);
    let (w, h) = (1920usize, 1080usize);
    let mut pixels = vec![[0u8; 4]; w * h];
    let mut total_ms = 0.0f64;

    println!("Benchmark at {w}x{h} (always-on CRT phosphor bloom + decay):");
    for (idx, meta) in CREATURES.iter().enumerate() {
        let cache = Cache::build(idx);
        renderer.draw_into(&mut pixels, w, h, idx, &cache, &motes, 0.0, 1.0, 0.0);
        let frames = 15u32;
        let t0 = Instant::now();
        for f in 0..frames {
            motes.advance(0.05);
            renderer.draw_into(&mut pixels, w, h, idx, &cache, &motes, f as f32 * meta.dt, 1.0, 0.0);
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0 / frames as f64;
        total_ms += ms;
        println!(
            "  {:<18} {:>6.2} ms/frame ({:>5} lit px)",
            meta.name,
            ms,
            renderer.touched.len()
        );
    }
    println!(
        "Average across {} creatures: {:.2} ms/frame",
        CREATURES.len(),
        total_ms / CREATURES.len() as f64
    );
}

fn fail(msg: impl std::fmt::Display) -> ! {
    eprintln!("creatures-screensaver: {msg}");
    std::process::exit(1);
}

fn main() {
    let cfg = match parse_args(env::args()) {
        Ok(Command::Help) => {
            print_usage();
            return;
        }
        Ok(Command::Version) => {
            println!("creatures-screensaver {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        Ok(Command::List) => {
            for c in CREATURES {
                println!("{}", c.name);
            }
            return;
        }
        Ok(Command::Bench) => {
            run_benchmark();
            return;
        }
        Ok(Command::Run(cfg)) => cfg,
        Err(err) => {
            eprintln!("creatures-screensaver: {err}\nRun with --help for usage.");
            std::process::exit(1);
        }
    };

    // Build randomized playlist so every screensaver session plays a fresh order.
    let mut rng = Rng::from_clock();
    let mut playlist: Vec<usize> = (0..CREATURES.len()).collect();
    rng.shuffle(&mut playlist);
    if let Some(idx) = cfg.explicit_start {
        if let Some(pos) = playlist.iter().position(|&c| c == idx) {
            playlist.swap(0, pos);
        }
    }
    let start_idx = playlist[0];

    let conn = Connection::connect_to_env().unwrap_or_else(|e| fail(format!("failed to connect to Wayland: {e}")));
    let (globals, event_queue) =
        registry_queue_init(&conn).unwrap_or_else(|e| fail(format!("failed to init Wayland registry: {e}")));
    let qh = event_queue.handle();

    let compositor_state =
        CompositorState::bind(&globals, &qh).unwrap_or_else(|_| fail("wl_compositor unavailable"));
    let layer_shell =
        LayerShell::bind(&globals, &qh).unwrap_or_else(|_| fail("wlr_layer_shell unavailable"));
    let shm = Shm::bind(&globals, &qh).unwrap_or_else(|_| fail("wl_shm unavailable"));
    let output_state = OutputState::new(&globals, &qh);
    let seat_state = SeatState::new(&globals, &qh);
    let registry_state = RegistryState::new(&globals);
    let pool = SlotPool::new(1920 * 1080 * 4, &shm)
        .unwrap_or_else(|e| fail(format!("failed to create wl_shm pool: {e}")));

    let mut event_loop: EventLoop<'static, App> =
        EventLoop::try_new().unwrap_or_else(|e| fail(format!("failed to create event loop: {e}")));
    let loop_handle = event_loop.handle();

    let theme = load_theme();
    let cache = Cache::build(start_idx);
    let frame_interval = Duration::from_micros(1_000_000 / cfg.fps);
    let now = Instant::now();

    let mut app = App {
        registry_state,
        compositor_state,
        output_state,
        seat_state,
        shm,
        layer_shell,
        pool,
        qh,
        _loop_handle: loop_handle.clone(),
        surfaces: Vec::new(),
        keyboard: None,
        pointer: None,
        theme,
        motes: MoteField::new(72),
        rng,
        playlist,
        playlist_pos: 0,
        creature_idx: start_idx,
        cache,
        phase: 0.0,
        opacity: 1.0,
        scatter: 0.0,
        fading_to: None,
        last_switch: now,
        last_tick: now,
        started_at: now,
        cycle_duration: Duration::from_secs(cfg.cycle_secs),
        frame_interval,
        hidpi: cfg.hidpi,
        last_pointer: None,
        status_file: cfg.status_file,
        status_error_logged: false,
        exit: false,
    };
    app.write_status();

    WaylandSource::new(conn, event_queue)
        .insert(loop_handle.clone())
        .unwrap_or_else(|e| fail(format!("failed to insert Wayland source: {e}")));

    let signals = Signals::new(&[Signal::SIGTERM, Signal::SIGINT, Signal::SIGUSR1, Signal::SIGUSR2])
        .unwrap_or_else(|e| fail(format!("failed to register signals: {e}")));
    loop_handle
        .insert_source(signals, |event, _, app| match event.signal() {
            Signal::SIGTERM | Signal::SIGINT => app.exit = true,
            Signal::SIGUSR1 => app.next_creature(),
            Signal::SIGUSR2 => app.prev_creature(),
            _ => {}
        })
        .unwrap_or_else(|e| fail(format!("failed to insert signals source: {e}")));

    let timer = Timer::immediate();
    loop_handle
        .insert_source(timer, move |_, _, app| {
            app.tick();
            TimeoutAction::ToDuration(app.frame_interval)
        })
        .unwrap_or_else(|e| fail(format!("failed to insert frame timer: {e}")));

    while !app.exit {
        if let Err(e) = event_loop.dispatch(Some(Duration::from_millis(250)), &mut app) {
            fail(format!("event loop dispatch failed: {e}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{symlink, PermissionsExt};

    fn unique_test_dir(label: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = env::temp_dir().join(format!(
            "creatures-status-test-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir(&dir).unwrap();
        dir
    }

    #[test]
    fn write_status_creates_and_updates_private_regular_file() {
        let dir = unique_test_dir("regular");
        let path = dir.join("status");
        let path_str = path.to_str().unwrap();

        write_status_file(path_str, "Jellyfish\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "Jellyfish\n");
        let mode = fs::symlink_metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);

        write_status_file(path_str, "Manta\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "Manta\n");

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn write_status_refuses_symlink_and_dangling_symlink() {
        let dir = unique_test_dir("symlink");
        let victim = dir.join("victim");
        let link = dir.join("status");
        fs::write(&victim, "keep-me\n").unwrap();
        symlink(&victim, &link).unwrap();

        let err = write_status_file(link.to_str().unwrap(), "Manta\n").unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        assert_eq!(fs::read_to_string(&victim).unwrap(), "keep-me\n");
        assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink());

        let missing = dir.join("missing");
        let dangling = dir.join("dangling");
        symlink(&missing, &dangling).unwrap();
        let err = write_status_file(dangling.to_str().unwrap(), "Manta\n").unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        assert!(!missing.exists());

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn write_status_does_not_overwrite_hardlink_target() {
        let dir = unique_test_dir("hardlink");
        let victim = dir.join("victim");
        let link = dir.join("status");
        fs::write(&victim, "keep-me\n").unwrap();
        fs::hard_link(&victim, &link).unwrap();

        write_status_file(link.to_str().unwrap(), "Kraken\n").unwrap();
        assert_eq!(fs::read_to_string(&victim).unwrap(), "keep-me\n");
        assert_eq!(fs::read_to_string(&link).unwrap(), "Kraken\n");

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn write_status_refuses_directory() {
        let dir = unique_test_dir("dir");
        let target = dir.join("status_dir");
        fs::create_dir(&target).unwrap();

        let err = write_status_file(target.to_str().unwrap(), "Plume\n").unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn parse_args_handles_help_version_and_validation() {
        let s = |items: &[&str]| items.iter().map(|v| (*v).to_string()).collect::<Vec<_>>();
        assert_eq!(parse_args(s(&["bin", "--help"])).unwrap(), Command::Help);
        assert_eq!(parse_args(s(&["bin", "-V"])).unwrap(), Command::Version);
        assert_eq!(parse_args(s(&["bin", "--list"])).unwrap(), Command::List);
        assert_eq!(parse_args(s(&["bin", "--bench"])).unwrap(), Command::Bench);
        assert_eq!(
            parse_args(s(&["bin", "--cycle", "0", "--fps", "60", "--creature", "manta"])).unwrap(),
            Command::Run(Config {
                explicit_start: creatures::index_by_name("manta"),
                cycle_secs: 0,
                fps: 60,
                hidpi: false,
                status_file: None,
            })
        );
        assert_eq!(
            parse_args(s(&[
                "bin",
                "--hidpi",
                "--cycle=15",
                "--fps=30",
                "--creature=Jellyfish",
                "--status-file=/tmp/test.status",
            ]))
            .unwrap(),
            Command::Run(Config {
                explicit_start: creatures::index_by_name("Jellyfish"),
                cycle_secs: 15,
                fps: 30,
                hidpi: true,
                status_file: Some("/tmp/test.status".to_string()),
            })
        );
        assert!(parse_args(s(&["bin", "--bogus"])).is_err());
        assert!(parse_args(s(&["bin", "--hidpi=true"])).is_err());
        assert!(parse_args(s(&["bin", "--fps"])).is_err());
        assert!(parse_args(s(&["bin", "--fps", "0"])).is_err());
        assert!(parse_args(s(&["bin", "--fps=999"])).is_err());
        assert!(parse_args(s(&["bin", "--cycle", "abc"])).is_err());
        assert!(parse_args(s(&["bin", "--creature", "nope"])).is_err());
        assert!(parse_args(s(&["bin", "--status-file", ""])).is_err());
        assert!(parse_args(s(&["bin", "--status-file="])).is_err());
    }

    #[test]
    fn effective_scale_caps_at_1080p_unless_hidpi() {
        assert_eq!(effective_buffer_scale(1920, 1080, 2, false), 1);
        assert_eq!(effective_buffer_scale(1920, 1080, 2, true), 2);
        assert_eq!(effective_buffer_scale(1280, 720, 2, false), 1);
        assert_eq!(effective_buffer_scale(1280, 720, 2, true), 2);
        assert_eq!(effective_buffer_scale(960, 540, 2, false), 2);
        assert_eq!(effective_buffer_scale(2560, 1440, 2, false), 1);
        assert_eq!(effective_buffer_scale(2560, 1440, 2, true), 2);
        assert_eq!(effective_buffer_scale(1920, 1080, 1, false), 1);
        assert_eq!(effective_buffer_scale(1000, 700, 3, false), 1);
    }

    #[test]
    fn draw_into_guards_zero_and_short_buffers() {
        let theme = Theme {
            bg: (8, 9, 11),
            accent: (125, 174, 163),
        };
        let motes = MoteField::new(4);
        let cache = Cache::build(0);
        let mut r = SurfaceRenderer::new(theme);
        let mut empty = Vec::new();
        r.draw_into(&mut empty, 0, 100, 0, &cache, &motes, 0.0, 1.0, 0.0);
        r.draw_into(&mut empty, 100, 0, 0, &cache, &motes, 0.0, 1.0, 0.0);
        let mut short = vec![[0u8; 4]; 10];
        r.draw_into(&mut short, 10, 10, 0, &cache, &motes, 0.0, 1.0, 0.0);
    }

    #[test]
    fn surface_renderers_keep_independent_persistence() {
        let theme = Theme {
            bg: (8, 9, 11),
            accent: (125, 174, 163),
        };
        let motes = MoteField::new(8);
        let cache = Cache::build(0);
        let mut r1 = SurfaceRenderer::new(theme);
        let mut r2 = SurfaceRenderer::new(theme);
        let mut b1 = vec![[0u8; 4]; 320 * 180];
        let mut b2 = vec![[0u8; 4]; 240 * 320];

        r1.draw_into(&mut b1, 320, 180, 0, &cache, &motes, 0.0, 1.0, 0.0);
        r2.draw_into(&mut b2, 240, 320, 0, &cache, &motes, 0.0, 1.0, 0.0);

        assert_eq!((r1.width, r1.height), (320, 180));
        assert_eq!((r2.width, r2.height), (240, 320));
        assert!(!r1.persist_touched.is_empty());
        assert!(!r2.persist_touched.is_empty());
    }

    #[test]
    fn compute_dpi_scale_matches_common_displays() {
        assert!((compute_dpi_scale(320, 180) - 0.5).abs() < 1e-4);
        assert!((compute_dpi_scale(1280, 720) - (720.0 / 1080.0)).abs() < 1e-4);
        assert!((compute_dpi_scale(1920, 1080) - 1.0).abs() < 1e-4);
        assert!((compute_dpi_scale(1080, 1920) - 1.0).abs() < 1e-4);
        assert!((compute_dpi_scale(2560, 1440) - (1440.0 / 1080.0)).abs() < 1e-4);
        assert!((compute_dpi_scale(3840, 2160) - 2.0).abs() < 1e-4);
        assert!((compute_dpi_scale(2160, 3840) - 2.0).abs() < 1e-4);
    }

    #[test]
    fn hidpi_4k_preserves_1080p_bloom_energy() {
        let theme = Theme {
            bg: (8, 9, 11),
            accent: (125, 174, 163),
        };
        let motes = MoteField::new(16);
        let cache = Cache::build(1); // Jellyfish
        let mut r1080 = SurfaceRenderer::new(theme);
        let mut r4k = SurfaceRenderer::new(theme);
        let mut b1080 = vec![[0u8; 4]; 1920 * 1080];
        let mut b4k = vec![[0u8; 4]; 3840 * 2160];

        r1080.draw_into(&mut b1080, 1920, 1080, 1, &cache, &motes, 0.0, 1.0, 0.0);
        r4k.draw_into(&mut b4k, 3840, 2160, 1, &cache, &motes, 0.0, 1.0, 0.0);

        let e1080: f64 = r1080.bloom_a.iter().map(|p| (p[0] + p[1] + p[2]) as f64).sum();
        let e4k: f64 = r4k.bloom_a.iter().map(|p| (p[0] + p[1] + p[2]) as f64).sum();
        let ratio = e4k / e1080.max(1.0);
        assert!(
            (0.95..=1.05).contains(&ratio),
            "expected 4K bloom energy near 1080p (ratio={ratio:.4}, e1080={e1080:.1}, e4k={e4k:.1})"
        );
        assert!(!r4k.persist_touched.is_empty());
        assert!(!r4k.splat_touched.is_empty());
    }
}
