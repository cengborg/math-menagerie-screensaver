mod creatures;

use std::env;
use std::fs;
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
    fg: (u8, u8, u8),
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

fn load_theme() -> Theme {
    let mut theme = Theme {
        bg: (8, 9, 11),
        fg: (212, 190, 152),
        accent: (125, 174, 163),
    };
    let home = env::var("HOME").unwrap_or_default();
    let path = format!("{home}/.local/state/omarchy/current/theme/colors.toml");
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
            "foreground" => theme.fg = rgb,
            "accent" => theme.accent = rgb,
            _ => {}
        }
    }
    theme
}

#[inline]
fn add_rgb(dst: u32, r: i32, g: i32, b: i32) -> u32 {
    let dr = ((dst >> 16) & 0xff) as i32;
    let dg = ((dst >> 8) & 0xff) as i32;
    let db = (dst & 0xff) as i32;
    let nr = (dr + r).min(255) as u32;
    let ng = (dg + g).min(255) as u32;
    let nb = (db + b).min(255) as u32;
    0xff00_0000 | (nr << 16) | (ng << 8) | nb
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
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

fn build_motes(count: usize) -> Vec<Mote> {
    let mut rng = Rng(0x517c_c1b7_2722_0a95 ^ SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(1));
    (0..count)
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
        .collect()
}

struct Renderer {
    hits: Vec<u8>,
    touched: Vec<usize>,
    bg_buf: Vec<u32>,
    u32_buf: Vec<u32>,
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
    motes: Vec<Mote>,
    mote_time: f32,
    width: usize,
    height: usize,
    theme: Theme,
}

impl Renderer {
    fn new(theme: Theme) -> Self {
        Self {
            hits: Vec::new(),
            touched: Vec::with_capacity(42_000),
            bg_buf: Vec::new(),
            u32_buf: Vec::new(),
            bloom_div: 4,
            bloom_w: 0,
            bloom_h: 0,
            bloom_a: Vec::new(),
            bloom_b: Vec::new(),
            persist: Vec::new(),
            persist_touched: Vec::with_capacity(64_000),
            persist_next: Vec::with_capacity(64_000),
            persist_creature: None,
            motes: build_motes(72),
            mote_time: 0.0,
            width: 0,
            height: 0,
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
        self.hits.clear();
        self.hits.resize(size, 0);

        // Precompute near-black backdrop with a subtle radial vignette.
        self.bg_buf.clear();
        self.bg_buf.resize(size, 0);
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
                let r = (br * vig + self.theme.accent.0 as f32 * 0.032 * lift).clamp(0.0, 255.0) as u32;
                let g = (bg * vig + self.theme.accent.1 as f32 * 0.032 * lift).clamp(0.0, 255.0) as u32;
                let b = (bb * vig + self.theme.accent.2 as f32 * 0.040 * lift).clamp(0.0, 255.0) as u32;
                self.bg_buf[row + x] = 0xff00_0000 | (r << 16) | (g << 8) | b;
            }
        }

        // Dynamic bloom downsample (~270px tall regardless of resolution)
        // keeps bloom halo size & CPU cost consistent from 720p to 4K.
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

    fn advance_motes(&mut self, dt_secs: f32) {
        self.mote_time += dt_secs;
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
    fn draw_motes(&self, pixels: &mut [u32], width: usize, height: usize) {
        let ac = self.theme.accent;
        let t = self.mote_time;
        for m in &self.motes {
            let twinkle = 0.55 + 0.45 * (t * m.speed + m.phase).sin();
            let a = m.bright * twinkle * 0.44;
            let r = (lerp(245.0, lerp(230.0, ac.0 as f32, 0.25), m.cool) * a) as i32;
            let g = (lerp(247.0, lerp(235.0, ac.1 as f32, 0.25), m.cool) * a) as i32;
            let b = (lerp(250.0, lerp(242.0, ac.2 as f32, 0.25), m.cool) * a) as i32;
            let px = (m.x * (width as f32 - 2.0)) as usize;
            let py = (m.y * (height as f32 - 2.0)) as usize;
            let idx = py * width + px;
            pixels[idx] = add_rgb(pixels[idx], r, g, b);
            // Tiny soft cross on brighter motes.
            if m.bright > 0.58 {
                let hr = r / 3;
                let hg = g / 3;
                let hb = b / 3;
                if px > 0 {
                    pixels[idx - 1] = add_rgb(pixels[idx - 1], hr, hg, hb);
                }
                if px + 1 < width {
                    pixels[idx + 1] = add_rgb(pixels[idx + 1], hr, hg, hb);
                }
                if py > 0 {
                    pixels[idx - width] = add_rgb(pixels[idx - width], hr, hg, hb);
                }
                if py + 1 < height {
                    pixels[idx + width] = add_rgb(pixels[idx + width], hr, hg, hb);
                }
            }
        }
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

    fn apply_bloom(&mut self, pixels: &mut [u32], width: usize, height: usize) {
        // Two wider passes approximate a smooth, wide overdriven CRT phosphor halo.
        self.box_blur_separable(4);
        self.box_blur_separable(4);

        let bw = self.bloom_w;
        let bh = self.bloom_h;
        let bdiv = self.bloom_div;
        // Softly composite non-zero bloom tiles back over the full-res frame.
        for by in 0..bh {
            let y0 = by * bdiv;
            let y1 = (y0 + bdiv).min(height);
            let brow = by * bw;
            for bx in 0..bw {
                let p = self.bloom_a[brow + bx];
                if p[0] < 0.8 && p[1] < 0.8 && p[2] < 0.8 {
                    continue;
                }
                let r = p[0] as i32;
                let g = p[1] as i32;
                let b = p[2] as i32;
                let x0 = bx * bdiv;
                let x1 = (x0 + bdiv).min(width);
                for y in y0..y1 {
                    let row = y * width;
                    for x in x0..x1 {
                        pixels[row + x] = add_rgb(pixels[row + x], r, g, b);
                    }
                }
            }
        }
    }

    fn draw_into(
        &mut self,
        pixels: &mut [u32],
        width: usize,
        height: usize,
        meta_idx: usize,
        cache: &Cache,
        phase: f32,
        opacity: f32,
        scatter: f32,
    ) {
        let meta = &CREATURES[meta_idx];
        self.ensure_size(width, height);

        // Instant memcpy of precomputed obsidian + vignette background.
        pixels.copy_from_slice(&self.bg_buf);

        // Subtle drifting ambient dust motes behind the creature.
        self.draw_motes(pixels, width, height);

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
                    pixels[idx] = add_rgb(pixels[idx], nr as i32, ng as i32, nb as i32);
                    self.persist_next.push(idx);
                } else {
                    self.persist[idx] = 0;
                }
            }
            std::mem::swap(&mut self.persist_touched, &mut self.persist_next);
        }

        // Sparse-clear previous hit buffer & bloom seed buffer.
        for &idx in &self.touched {
            self.hits[idx] = 0;
        }
        self.touched.clear();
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

        // Smooth particle-scatter amount (0 = intact, 1 = dispersed).
        let sc_amt = scatter * scatter;
        let sc_px = sc_amt * (height as f32 * 0.48);

        let hits = &mut self.hits;
        let touched = &mut self.touched;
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
            let v = hits[idx];
            if v == 0 {
                hits[idx] = 1;
                touched.push(idx);
            } else if v < 6 {
                hits[idx] = v + 1;
            }
        });

        // Crisp white density ramp: faint silver-white filaments -> clean bright
        // white body -> pure white glowing cores (tiny whisper of theme tint).
        let ac = (self.theme.accent.0 as f32, self.theme.accent.1 as f32, self.theme.accent.2 as f32);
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

        let mut core_rgb = [(0i32, 0i32, 0i32); 7];
        let mut halo_rgb = [(0i32, 0i32, 0i32); 7];
        let mut bloom_rgb = [[0.0f32; 3]; 7];

        for level in 1..=6 {
            let (base_c, intensity, halo_mul, bloom_mul) = match level {
                1 => (cool_base, 0.58f32, 0.00f32, 0.06f32),
                2 => (
                    (lerp(cool_base.0, body_base.0, 0.55), lerp(cool_base.1, body_base.1, 0.55), lerp(cool_base.2, body_base.2, 0.55)),
                    0.78,
                    0.26,
                    0.18,
                ),
                3 => (body_base, 0.96, 0.34, 0.42),
                4 => (
                    (lerp(body_base.0, warm.0, 0.25), lerp(body_base.1, warm.1, 0.25), lerp(body_base.2, warm.2, 0.25)),
                    1.08,
                    0.42,
                    0.75,
                ),
                5 => (
                    (lerp(body_base.0, warm.0, 0.48), lerp(body_base.1, warm.1, 0.48), lerp(body_base.2, warm.2, 0.48)),
                    1.18,
                    0.50,
                    1.15,
                ),
                _ => (
                    (lerp(body_base.0, warm.0, 0.72), lerp(body_base.1, warm.1, 0.72), lerp(body_base.2, warm.2, 0.72)),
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

        // Scale `+` dot splat radius smoothly with output height (0 on tiny,
        // 1 on 720p-1440p, 2 on 4K+).
        let splat_radius = (height as f32 / 1080.0).round().clamp(0.0, 2.0) as usize;
        let bw = self.bloom_w;
        let bh = self.bloom_h;
        let bdiv = self.bloom_div;
        let bloom_cap = 240.0;

        // Pass 1: silky anti-aliased `+` dot splats + seed dynamic-res bloom.
        for &idx in &self.touched {
            let level = self.hits[idx] as usize;
            let (cr, cg, cb) = core_rgb[level];
            pixels[idx] = add_rgb(pixels[idx], cr, cg, cb);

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
                    pixels[idx - 1] = add_rgb(pixels[idx - 1], hr, hg, hb);
                }
                if x + 1 < width {
                    pixels[idx + 1] = add_rgb(pixels[idx + 1], hr, hg, hb);
                }
                if y > 0 {
                    pixels[idx - width] = add_rgb(pixels[idx - width], hr, hg, hb);
                }
                if y + 1 < height {
                    pixels[idx + width] = add_rgb(pixels[idx + width], hr, hg, hb);
                }
                if splat_radius >= 2 && level >= 3 {
                    let h2r = hr / 2;
                    let h2g = hg / 2;
                    let h2b = hb / 2;
                    if x > 1 {
                        pixels[idx - 2] = add_rgb(pixels[idx - 2], h2r, h2g, h2b);
                    }
                    if x + 2 < width {
                        pixels[idx + 2] = add_rgb(pixels[idx + 2], h2r, h2g, h2b);
                    }
                    if y > 1 {
                        pixels[idx - width * 2] = add_rgb(pixels[idx - width * 2], h2r, h2g, h2b);
                    }
                    if y + 2 < height {
                        pixels[idx + width * 2] = add_rgb(pixels[idx + width * 2], h2r, h2g, h2b);
                    }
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

        // Pass 2: soft quarter-resolution radial bloom halo.
        if opacity > 0.05 {
            self.apply_bloom(pixels, width, height);
        }
    }
}

struct OutputSurface {
    output: wl_output::WlOutput,
    layer: LayerSurface,
    width: u32,
    height: u32,
    configured: bool,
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

    renderer: Renderer,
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
    started_at: Instant,
    cycle_duration: Duration,
    frame_interval: Duration,
    last_pointer: Option<(f64, f64)>,
    status_file: Option<String>,
    exit: bool,
}

impl App {
    fn write_status(&self) {
        let Some(ref path) = self.status_file else {
            return;
        };
        let _ = fs::write(path, format!("{}\n", CREATURES[self.creature_idx].name));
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

    fn ensure_surface_for_output(&mut self, output: wl_output::WlOutput) {
        if self.surfaces.iter().any(|s| s.output == output) {
            return;
        }
        let surface = self.compositor_state.create_surface(&self.qh);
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
            width: 0,
            height: 0,
            configured: false,
        });
    }

    fn tick(&mut self) {
        if self.exit {
            return;
        }

        let dt_secs = self.frame_interval.as_secs_f32();
        self.renderer.advance_motes(dt_secs);

        // Auto-cycle on timer.
        if self.cycle_duration.as_secs() > 0
            && self.fading_to.is_none()
            && self.last_switch.elapsed() >= self.cycle_duration
        {
            self.next_creature();
        }

        // Particle-scatter transition: disperse outward -> swap -> coalesce inward.
        let step = (dt_secs / 0.72).max(0.05);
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

        self.phase += CREATURES[self.creature_idx].dt;

        for idx in 0..self.surfaces.len() {
            if !self.surfaces[idx].configured
                || self.surfaces[idx].width == 0
                || self.surfaces[idx].height == 0
            {
                continue;
            }
            let width = self.surfaces[idx].width as usize;
            let height = self.surfaces[idx].height as usize;
            let stride = (width * 4) as i32;
            let Ok((buffer, canvas)) = self.pool.create_buffer(
                width as i32,
                height as i32,
                stride,
                wl_shm::Format::Argb8888,
            ) else {
                continue;
            };

            let (pixels, _) = canvas.as_chunks_mut::<4>();
            let needed = width * height;
            if self.renderer.u32_buf.len() != needed {
                self.renderer.u32_buf.resize(needed, 0);
            }
            let mut u32_buf = std::mem::take(&mut self.renderer.u32_buf);
            self.renderer.draw_into(
                &mut u32_buf,
                width,
                height,
                self.creature_idx,
                &self.cache,
                self.phase,
                self.opacity,
                self.scatter,
            );
            for (dst, &src) in pixels.iter_mut().zip(u32_buf.iter()) {
                *dst = src.to_ne_bytes();
            }
            self.renderer.u32_buf = u32_buf;

            let surface = self.surfaces[idx].layer.wl_surface();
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
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: i32) {}
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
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
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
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
        if let Some(s) = self.surfaces.iter_mut().find(|s| &s.layer == layer) {
            if configure.new_size.0 > 0 && configure.new_size.1 > 0 {
                s.width = configure.new_size.0;
                s.height = configure.new_size.1;
            } else if let Some(info) = self.output_state.info(&s.output) {
                if let Some((w, h)) = info.logical_size {
                    s.width = w.max(1) as u32;
                    s.height = h.max(1) as u32;
                }
            }
            s.configured = true;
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

fn run_benchmark() {
    let theme = load_theme();
    let mut renderer = Renderer::new(theme);
    let (w, h) = (1920usize, 1080usize);
    let mut pixels = vec![0u32; w * h];
    let mut total_ms = 0.0f64;

    println!("Benchmark at {w}x{h} (always-on CRT phosphor bloom + decay):");
    for (idx, meta) in CREATURES.iter().enumerate() {
        let cache = Cache::build(idx);
        renderer.draw_into(&mut pixels, w, h, idx, &cache, 0.0, 1.0, 0.0);
        let frames = 15u32;
        let t0 = Instant::now();
        for f in 0..frames {
            renderer.advance_motes(0.05);
            renderer.draw_into(&mut pixels, w, h, idx, &cache, f as f32 * meta.dt, 1.0, 0.0);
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

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut explicit_start: Option<usize> = None;
    let mut cycle_secs = 28u64;
    let mut fps = 20u64;
    let mut status_file: Option<String> = None;
    let mut bench = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--bench" => {
                bench = true;
            }
            "--list" => {
                for c in CREATURES {
                    println!("{}", c.name);
                }
                return;
            }
            "--creature" => {
                if let Some(name) = args.get(i + 1) {
                    if let Some(idx) = creatures::index_by_name(name) {
                        explicit_start = Some(idx);
                    } else {
                        eprintln!("unknown creature: {name}");
                        std::process::exit(1);
                    }
                    i += 1;
                }
            }
            "--cycle" => {
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse().ok()) {
                    cycle_secs = v;
                    i += 1;
                }
            }
            "--fps" => {
                if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<u64>().ok()) {
                    fps = v.clamp(1, 120);
                    i += 1;
                }
            }
            "--status-file" => {
                if let Some(p) = args.get(i + 1) {
                    status_file = Some(p.clone());
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }

    if bench {
        run_benchmark();
        return;
    }

    // Build randomized playlist so every screensaver session plays a fresh order.
    let mut rng = Rng::from_clock();
    let mut playlist: Vec<usize> = (0..CREATURES.len()).collect();
    rng.shuffle(&mut playlist);
    if let Some(idx) = explicit_start {
        if let Some(pos) = playlist.iter().position(|&c| c == idx) {
            playlist.swap(0, pos);
        }
    }
    let start_idx = playlist[0];

    let conn = Connection::connect_to_env().expect("failed to connect to Wayland");
    let (globals, event_queue) = registry_queue_init(&conn).expect("failed to init registry");
    let qh = event_queue.handle();

    let compositor_state =
        CompositorState::bind(&globals, &qh).expect("wl_compositor unavailable");
    let layer_shell = LayerShell::bind(&globals, &qh).expect("wlr_layer_shell unavailable");
    let shm = Shm::bind(&globals, &qh).expect("wl_shm unavailable");
    let output_state = OutputState::new(&globals, &qh);
    let seat_state = SeatState::new(&globals, &qh);
    let registry_state = RegistryState::new(&globals);
    let pool = SlotPool::new(1920 * 1080 * 4, &shm).expect("failed to create shm pool");

    let mut event_loop: EventLoop<'static, App> =
        EventLoop::try_new().expect("failed to create event loop");
    let loop_handle = event_loop.handle();

    let theme = load_theme();
    let cache = Cache::build(start_idx);
    let frame_interval = Duration::from_micros(1_000_000 / fps);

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
        renderer: Renderer::new(theme),
        rng,
        playlist,
        playlist_pos: 0,
        creature_idx: start_idx,
        cache,
        phase: 0.0,
        opacity: 1.0,
        scatter: 0.0,
        fading_to: None,
        last_switch: Instant::now(),
        started_at: Instant::now(),
        cycle_duration: Duration::from_secs(cycle_secs),
        frame_interval,
        last_pointer: None,
        status_file,
        exit: false,
    };
    app.write_status();

    WaylandSource::new(conn, event_queue)
        .insert(loop_handle.clone())
        .expect("failed to insert wayland source");

    let signals = Signals::new(&[Signal::SIGTERM, Signal::SIGINT, Signal::SIGUSR1, Signal::SIGUSR2])
        .expect("failed to register signals");
    loop_handle
        .insert_source(signals, |event, _, app| match event.signal() {
            Signal::SIGTERM | Signal::SIGINT => app.exit = true,
            Signal::SIGUSR1 => app.next_creature(),
            Signal::SIGUSR2 => app.prev_creature(),
            _ => {}
        })
        .expect("failed to insert signals source");

    let timer = Timer::immediate();
    loop_handle
        .insert_source(timer, move |_, _, app| {
            app.tick();
            TimeoutAction::ToDuration(app.frame_interval)
        })
        .expect("failed to insert frame timer");

    while !app.exit {
        event_loop
            .dispatch(Some(Duration::from_millis(250)), &mut app)
            .expect("event loop dispatch failed");
    }
}
