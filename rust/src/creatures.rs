use std::f32::consts::PI;

pub struct CreatureMeta {
    pub name: &'static str,
    pub dt: f32,
    pub cx: f32,
    pub cy: f32,
    pub bw: f32,
    pub bh: f32,
    pub scale: f32,
    #[allow(dead_code)]
    pub tint: f32,
    pub rotate90: bool,
}

pub const CREATURES: &[CreatureMeta] = &[
    CreatureMeta { name: "Sea Feather",     dt: PI / 60.0,  cx: 200.0, cy: 200.0, bw: 280.0, bh: 192.0, scale: 1.55, tint: 0.12, rotate90: false },
    CreatureMeta { name: "Jellyfish",       dt: PI / 90.0,  cx: 200.0, cy: 195.0, bw: 164.0, bh: 379.0, scale: 1.72, tint: 0.65, rotate90: true  },
    CreatureMeta { name: "Shrimp",          dt: PI / 120.0, cx: 200.0, cy: 200.0, bw: 150.0, bh: 296.0, scale: 1.65, tint: 0.25, rotate90: true  },
    CreatureMeta { name: "Scarab",          dt: PI / 90.0,  cx: 200.0, cy: 208.0, bw: 154.0, bh: 285.0, scale: 1.88, tint: 0.40, rotate90: true  },
    CreatureMeta { name: "Plume",           dt: PI / 240.0, cx: 200.0, cy: 205.0, bw: 197.0, bh: 301.0, scale: 1.30, tint: 0.85, rotate90: false },
    CreatureMeta { name: "Ribbon Veil",     dt: PI / 45.0,  cx: 200.0, cy: 215.0, bw: 281.0, bh: 231.0, scale: 1.55, tint: 0.55, rotate90: false },
    CreatureMeta { name: "Manta",           dt: PI / 30.0,  cx: 200.0, cy: 200.0, bw: 315.0, bh: 310.0, scale: 1.25, tint: 0.20, rotate90: false },
    CreatureMeta { name: "Kraken",          dt: PI / 30.0,  cx: 200.0, cy: 165.0, bw: 287.0, bh: 435.0, scale: 0.94, tint: 0.78, rotate90: false },
    CreatureMeta { name: "Ouroboros",       dt: PI / 360.0, cx: 200.0, cy: 200.0, bw: 252.0, bh: 336.0, scale: 1.52, tint: 0.45, rotate90: true  },
    CreatureMeta { name: "Gargoyle",        dt: PI / 90.0,  cx: 200.0, cy: 205.0, bw: 135.0, bh: 294.0, scale: 1.88, tint: 0.08, rotate90: true  },
    CreatureMeta { name: "Spine Jelly",     dt: PI / 240.0, cx: 200.0, cy: 205.0, bw: 151.0, bh: 277.0, scale: 1.35, tint: 0.90, rotate90: false },
    CreatureMeta { name: "Twin Centipedes", dt: PI / 40.0,  cx: 130.0, cy: 200.0, bw: 339.0, bh: 325.0, scale: 1.20, tint: 0.60, rotate90: false },
    CreatureMeta { name: "Leviathan",       dt: PI / 30.0,  cx: 200.0, cy: 190.0, bw: 365.0, bh: 684.0, scale: 0.98, tint: 0.30, rotate90: true  },
    CreatureMeta { name: "Lorenz Butterfly",dt: 3.0,        cx: 200.0, cy: 200.0, bw: 280.0, bh: 322.0, scale: 1.25, tint: 0.50, rotate90: false },
    CreatureMeta { name: "Anemone",         dt: PI / 480.0, cx: 198.0, cy: 210.0, bw: 364.0, bh: 363.0, scale: 1.05, tint: 0.40, rotate90: false },
    CreatureMeta { name: "Kelp Leaf",       dt: PI / 120.0, cx: 195.0, cy: 199.0, bw: 306.0, bh: 312.0, scale: 1.15, tint: 0.60, rotate90: false },
];

pub fn index_by_name(name: &str) -> Option<usize> {
    let wanted = name.trim().to_ascii_lowercase();
    CREATURES
        .iter()
        .position(|c| c.name.to_ascii_lowercase() == wanted)
}

pub enum Cache {
    SeaFeather {
        q_base: Vec<f32>,
        amp: Vec<f32>,
        o4: Vec<f32>,
        oe: Vec<f32>,
        y19: Vec<f32>,
    },
    Jellyfish {
        x: Vec<f32>,
        dk: Vec<f32>,
        d2: Vec<f32>,
        sy: Vec<f32>,
        base_y: Vec<f32>,
        d: Vec<f32>,
    },
    Shrimp {
        q: Vec<f32>,
        d: Vec<f32>,
        d8: Vec<f32>,
        d7: Vec<f32>,
    },
    Scarab {
        base_x: Vec<f32>,
        base_y: Vec<f32>,
        e: Vec<f32>,
        d: Vec<f32>,
        dk: Vec<f32>,
        de: Vec<f32>,
        ko: Vec<f32>,
    },
    Plume {
        y: Vec<f32>,
        x11: Vec<f32>,
        cx14: Vec<f32>,
        e2: Vec<f32>,
        y9: Vec<f32>,
        sy17: Vec<f32>,
    },
    RibbonVeil {
        d_base: Vec<f32>,
        es: Vec<f32>,
        k: Vec<f32>,
        e69: Vec<f32>,
    },
    Manta {
        q_base: Vec<f32>,
        ky: Vec<f32>,
        ed4: Vec<f32>,
        c0: Vec<f32>,
        e3: Vec<f32>,
        d9: Vec<f32>,
    },
    Kraken {
        y7: Vec<f32>,
        y9: Vec<f32>,
        cy: Vec<f32>,
        e: Vec<f32>,
        e6: Vec<f32>,
        e9: Vec<f32>,
        c1: Vec<f32>,
        low: Vec<bool>,
    },
    Ouroboros {
        y: Vec<f32>,
        y19: Vec<f32>,
        cy2: Vec<f32>,
        ky9: Vec<f32>,
        e2: Vec<f32>,
        e96: Vec<f32>,
        c1: Vec<f32>,
        low: Vec<bool>,
    },
    Gargoyle {
        base_x: Vec<f32>,
        base_y: Vec<f32>,
        e: Vec<f32>,
        d: Vec<f32>,
        dk: Vec<f32>,
        de: Vec<f32>,
        ko: Vec<f32>,
        eo: Vec<f32>,
    },
    SpineJelly {
        s_atan: Vec<f32>,
        d: Vec<f32>,
        kd: Vec<f32>,
        d9: Vec<f32>,
        cc: Vec<f32>,
        y_base: Vec<f32>,
    },
    TwinCentipedes {
        q_base: Vec<f32>,
        ks: Vec<f32>,
        oe: Vec<f32>,
        c0: Vec<f32>,
    },
    Leviathan {
        y7: Vec<f32>,
        y8: Vec<f32>,
        cy: Vec<f32>,
        e2: Vec<f32>,
        e6: Vec<f32>,
        e9: Vec<f32>,
        c1: Vec<f32>,
        low: Vec<bool>,
    },
    Lorenz {
        x37: Vec<f32>,
        ang0: Vec<f32>,
        z4: Vec<f32>,
        y_base: Vec<f32>,
    },
    Anemone {
        k: Vec<f32>,
        e2: Vec<f32>,
        k29: Vec<f32>,
        q_base: Vec<f32>,
        e6: Vec<f32>,
    },
    KelpLeaf {
        d: Vec<f32>,
        q_base: Vec<f32>,
        ky18: Vec<f32>,
        c0: Vec<f32>,
        e3d2: Vec<f32>,
    },
}

impl Cache {
    pub fn build(index: usize) -> Self {
        match index % CREATURES.len() {
            0 => {
                let n = 20_000usize;
                let (mut q_base, mut amp, mut o4, mut oe, mut y19) = (
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                );
                for i in (0..n).rev() {
                    let x = (i % 100) as f32;
                    let y = i as f32 / 100.0;
                    let k = x * 0.25 - 12.5;
                    if k.abs() < 1e-4 {
                        continue;
                    }
                    let e = y / 9.0 + 5.0;
                    let o = (k * k + e * e).sqrt() / 9.0;
                    q_base.push(x + 99.0 + (1.0 / k).tan());
                    amp.push(o * k * ((e * 9.0).cos() * 0.25 + (y * 0.5).cos()));
                    o4.push(o * 4.0);
                    oe.push(o * e / 30.0);
                    y19.push(y / 19.0);
                }
                Cache::SeaFeather { q_base, amp, o4, oe, y19 }
            }
            1 => {
                // Full original 40,000 samples!
                let n = 40_000usize;
                let (mut x_v, mut dk, mut d2, mut sy, mut base_y, mut d_v) = (
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                );
                for i in (0..n).rev() {
                    let x = (i % 200) as f32;
                    let y = i as f32 / 200.0;
                    let k = x * 0.125 - 12.5;
                    let e = y * 0.125 - 12.5;
                    let o = (k * k + e * e).sqrt() / 12.0 * ((k * 0.5).sin() * (e * 0.5).cos()).cos();
                    let d = 5.0 * o.cos();
                    x_v.push(x);
                    dk.push(d * k);
                    d2.push(d * 2.0);
                    sy.push((y * o * o).sin() / 9.0);
                    base_y.push(y / 3.0 - d * 40.0);
                    d_v.push(d);
                }
                Cache::Jellyfish { x: x_v, dk, d2, sy, base_y, d: d_v }
            }
            2 => {
                let n = 10_000usize;
                let (mut q, mut d_v, mut d8, mut d7) = (
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                );
                for i in (0..n).rev() {
                    let x = i as f32;
                    let y = i as f32 / 235.0;
                    let k = (4.0 + y.cos()) * (x * 0.25).cos();
                    let e = y * 0.125 - 20.0;
                    let d = (k * k + e * e).sqrt();
                    q.push((k * 3.0).sin() + (y / 19.0 + 9.0).sin() * k * (6.0 + (e * 14.0 - d).sin()));
                    d_v.push(d);
                    d8.push(d * 0.125);
                    d7.push(d * 7.0);
                }
                Cache::Shrimp { q, d: d_v, d8, d7 }
            }
            3 => {
                // Full original 40,000 samples!
                let n = 40_000usize;
                let (mut base_x, mut base_y, mut e_v, mut d_v, mut dk, mut de, mut ko) = (
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                );
                for i in (0..n).rev() {
                    let x = (i % 200) as f32;
                    let y = i as f32 / 200.0;
                    let k = x * 0.125 - 12.5;
                    let e = y * 0.125 - 12.0;
                    let o = 3.0 - (k * k + e * e).sqrt() / 3.0;
                    let d = -4.0 * ((k * 0.5).sin() * e.cos());
                    base_x.push(x);
                    base_y.push(y - d * 19.0);
                    e_v.push(e);
                    d_v.push(d);
                    dk.push(d * k);
                    de.push(d * e);
                    ko.push(k * o + 130.0);
                }
                Cache::Scarab { base_x, base_y, e: e_v, d: d_v, dk, de, ko }
            }
            4 => {
                let n = 10_000usize;
                let (mut y_v, mut x11, mut cx14, mut e2, mut y9, mut sy17) = (
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                );
                for i in (0..n).rev() {
                    let x = i as f32;
                    let y = i as f32 / 235.0;
                    let e = y * 0.125 - 19.0;
                    y_v.push(y);
                    x11.push(x / 11.0);
                    cx14.push((x / 14.0).cos());
                    e2.push(e * e);
                    y9.push(y / 9.0);
                    sy17.push((y / 17.0).sin());
                }
                Cache::Plume { y: y_v, x11, cx14, e2, y9, sy17 }
            }
            5 => {
                let n = 10_000usize;
                let (mut d_base, mut es, mut k_v, mut e69) = (
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                );
                for i in (0..n).rev() {
                    let x = (i % 200) as f32;
                    let y = i as f32 / 55.0;
                    let k = 9.0 * (x * 0.125).cos();
                    let e = y * 0.125 - 12.5;
                    d_base.push((k * k + e * e) / 99.0 + 0.5);
                    es.push(e * (k.atan2(e) * 7.0).sin());
                    k_v.push(k);
                    e69.push(e / 69.0);
                }
                Cache::RibbonVeil { d_base, es, k: k_v, e69 }
            }
            6 => {
                let n = 20_000usize;
                let (mut q_base, mut ky, mut ed4, mut c0, mut e3, mut d9) = (
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                );
                for i in (0..n).rev() {
                    let x = i as f32;
                    let y = i as f32 / 1000.0;
                    let k = (5.0 + y.sin()) * (x * 2.0).cos();
                    let e = y / 6.0 - 13.0;
                    let d = (k * k + e * e).sqrt() - 3.0;
                    let k19y = k / 19.0 * y;
                    q_base.push(3.0 * (k * 2.0).sin() + k19y * e + 99.0);
                    ky.push(k19y * (d / 3.0));
                    ed4.push(e - d * 4.0);
                    c0.push(d + ((i & 1) as f32) * 8.0);
                    e3.push(e / 3.0);
                    d9.push(d / 9.0);
                }
                Cache::Manta { q_base, ky, ed4, c0, e3, d9 }
            }
            7 => {
                let n = 20_000usize;
                let (mut y7, mut y9, mut cy, mut e_v, mut e6, mut e9, mut c1, mut low) = (
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                );
                for i in (0..n).rev() {
                    let y = i as f32 / 600.0;
                    let e = y * 0.125 - 13.0;
                    if e.abs() < 1e-4 {
                        continue;
                    }
                    y7.push((y * 7.0).cos());
                    y9.push(y * 9.0);
                    cy.push(y.cos());
                    e_v.push(e);
                    e6.push(e / 6.0);
                    e9.push(e * 9.0);
                    c1.push(((i & 1) as f32) * 3.0);
                    low.push(y < 19.0);
                }
                Cache::Kraken { y7, y9, cy, e: e_v, e6, e9, c1, low }
            }
            8 => {
                let n = 20_000usize;
                let (mut y_v, mut y19, mut cy2, mut ky9, mut e2, mut e96, mut c1, mut low) = (
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                );
                for i in (0..n).rev() {
                    let y = i as f32 / 500.0;
                    let e = y * 0.125 - 13.0;
                    y_v.push(y);
                    y19.push(y / 19.0);
                    cy2.push(y.cos() * 2.0);
                    ky9.push((y * 9.0).cos());
                    e2.push(e * e);
                    e96.push(e / 96.0);
                    c1.push(((i & 1) as f32) * 9.0);
                    low.push(y < 9.0);
                }
                Cache::Ouroboros { y: y_v, y19, cy2, ky9, e2, e96, c1, low }
            }
            9 => {
                // Full original 40,000 samples!
                let n = 40_000usize;
                let (mut base_x, mut base_y, mut e_v, mut d_v, mut dk, mut de, mut ko, mut eo) = (
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                );
                for i in (0..n).rev() {
                    let x = (i % 200) as f32;
                    let y = i as f32 / 200.0;
                    let k = x * 0.125 - 12.5;
                    let e = y * 0.125 - 12.0;
                    let o = 2.0 - (k * k + e * e).sqrt() / 3.0;
                    let d = -5.0 * ((k * 0.5).sin() * (e * 0.6).cos()).abs();
                    base_x.push(x);
                    base_y.push(y - d * o * 9.0 + y * e / 19.0);
                    e_v.push(e);
                    d_v.push(d);
                    dk.push(d * k);
                    de.push(d * e);
                    ko.push(k * o + 130.0);
                    eo.push(e * o + 150.0);
                }
                Cache::Gargoyle { base_x, base_y, e: e_v, d: d_v, dk, de, ko, eo }
            }
            10 => {
                let n = 10_000usize;
                let (mut s_atan, mut d_v, mut kd, mut d9, mut cc, mut y_base) = (
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                );
                for i in (0..n).rev() {
                    let x = i as f32;
                    let y = i as f32 / 41.0;
                    let k = 5.0 * (x / 19.0).cos() * (y / 30.0).cos();
                    let e = y * 0.125 - 12.0;
                    let d = (k * k + e * e) / 59.0 + 2.0;
                    s_atan.push(4.0 * (k.atan2(e) * 9.0).sin());
                    d_v.push(d);
                    kd.push(k / d);
                    d9.push(d * 9.0);
                    cc.push(d * d / 7.0);
                    y_base.push(d * 45.0 - 9.0);
                }
                Cache::SpineJelly { s_atan, d: d_v, kd, d9, cc, y_base }
            }
            11 => {
                let n = 20_000usize;
                let (mut q_base, mut ks, mut oe, mut c0) = (
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                );
                for i in (0..n).rev() {
                    let y = i as f32 / 500.0;
                    let k = (y * 99.0).cos() * if y < 9.0 { 20.0 + y.sin() * 8.0 } else { 11.0 };
                    let e = y * 0.125 - 13.0;
                    let o = (k * k + e * e).sqrt() / 6.0;
                    q_base.push(k * y / 19.0 + 59.0);
                    ks.push(k * y.sin());
                    oe.push(o * 2.0 - e / 3.0);
                    c0.push(o / 3.0 - e * 0.2 + ((i & 3) as f32) * 8.0);
                }
                Cache::TwinCentipedes { q_base, ks, oe, c0 }
            }
            12 => {
                let n = 20_000usize;
                let (mut y7, mut y8, mut cy, mut e2, mut e6, mut e9, mut c1, mut low) = (
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                );
                for i in (0..n).rev() {
                    let y = i as f32 / 600.0;
                    let e = y * 0.125 - 13.0;
                    y7.push((y * 7.0).cos());
                    y8.push(y * 8.0);
                    cy.push(y.cos());
                    e2.push(e * e);
                    e6.push(e / 6.0);
                    e9.push(e * 9.0);
                    c1.push(((i & 1) as f32) * 8.0);
                    low.push(y < 19.0);
                }
                Cache::Leviathan { y7, y8, cy, e2, e6, e9, c1, low }
            }
            13 => {
                // Full original 40,000-step Lorenz trajectory (integrated in f64
                // to avoid chaotic Euler drift seen in f32).
                let n = 40_000usize;
                let (mut x37, mut ang0, mut z4, mut y_base) = (
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                );
                let (mut x, mut y, mut z) = (6.0f64, 6.0f64, 6.0f64);
                let (a, b, c, d) = (9.0f64, 28.0f64, 2.0f64, 1e-3f64);
                for i in (0..n).rev() {
                    let sign = if (i & 1) != 0 { -1.0f64 } else { 1.0f64 };
                    x37.push((x * 3.7) as f32);
                    ang0.push((-(x * x) / 139.0 + z / 39.0 + ((i & 1) as f64) * 5.8) as f32);
                    z4.push((z * 0.25) as f32);
                    y_base.push((200.0 + (79.0 - z * 5.0) * sign) as f32);
                    let nx = x + a * (y - x) * d;
                    let ny = y + (x * (b - z) - y) * d;
                    let nz = z + (x * y - c * z) * d;
                    x = nx;
                    y = ny;
                    z = nz;
                }
                Cache::Lorenz { x37, ang0, z4, y_base }
            }
            14 => {
                // a=(y,d=mag(k=(5+4*sin(y+4))*cos(i/7),e=y/5-8)-sin(t*2-k*k/9))=>
                //   point((q=3*sin(k*2)+19*sin(t*3-d)+k*y/12*(5+sin(e*6-d*5))+90)*sin(c=d/2-t)+200,q*cos(c)+d*9+150)
                let n = 20_000usize;
                let (mut k_v, mut e2, mut k29, mut q_base, mut e6) = (
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                );
                for i in (0..n).rev() {
                    let y = i as f32 / 885.0;
                    let k = (5.0 + 4.0 * (y + 4.0).sin()) * (i as f32 / 7.0).cos();
                    let e = y / 5.0 - 8.0;
                    k_v.push(k);
                    e2.push(e * e);
                    k29.push(k * k / 9.0);
                    q_base.push(3.0 * (k * 2.0).sin() + 90.0);
                    e6.push(e * 6.0);
                }
                Cache::Anemone { k: k_v, e2, k29, q_base, e6 }
            }
            _ => {
                // a=(y,d=mag(k=(4+sin(y*2))*cos(i/7),e=y/5-11))=>
                //   point((q=99+3*sin(3*k)+y/18*k*(e+2*sin(t*3-d)+sin(e*9)))*sin(c=d/6-e/9-t/3+sin(t*3-e*3-d*2)/9)+200,q*cos(c)+200)
                let n = 20_000usize;
                let (mut d_v, mut q_base, mut ky18, mut c0, mut e3d2) = (
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                    Vec::with_capacity(n),
                );
                for i in (0..n).rev() {
                    let y = i as f32 / 598.0;
                    let k = (4.0 + (y * 2.0).sin()) * (i as f32 / 7.0).cos();
                    let e = y / 5.0 - 11.0;
                    let d = (k * k + e * e).sqrt();
                    let ky = y / 18.0 * k;
                    d_v.push(d);
                    q_base.push(99.0 + 3.0 * (3.0 * k).sin() + ky * (e + (e * 9.0).sin()));
                    ky18.push(ky * 2.0);
                    c0.push(d / 6.0 - e / 9.0);
                    e3d2.push(e * 3.0 + d * 2.0);
                }
                Cache::KelpLeaf { d: d_v, q_base, ky18, c0, e3d2 }
            }
        }
    }

    /// Evaluates every point of the creature at phase `t` and invokes `emit(px, py)`.
    #[inline]
    pub fn render<F: FnMut(f32, f32)>(&self, t: f32, mut emit: F) {
        match self {
            Cache::SeaFeather { q_base, amp, o4, oe, y19 } => {
                let t8 = t * 0.125;
                for i in 0..q_base.len() {
                    let q = q_base[i] + amp[i] * (o4[i] - t).sin();
                    let ang = oe[i] - t8;
                    emit(q * 0.7 * ang.sin() + 9.0 * (y19[i] + t).cos() + 200.0, 200.0 + q * 0.5 * ang.cos());
                }
            }
            Cache::Jellyfish { x, dk, d2, sy, base_y, d } => {
                for i in 0..x.len() {
                    emit(
                        (x[i] + dk[i] * ((d2[i] + t).sin() + sy[i])) / 1.5 + 133.0,
                        (base_y[i] + 19.0 * (d[i] + t).cos()) * 1.5 + 300.0,
                    );
                }
            }
            Cache::Shrimp { q, d, d8, d7 } => {
                let t4 = t * 0.25;
                for i in 0..q.len() {
                    let qv = q[i];
                    let ang = d[i] - t;
                    emit(
                        qv * (d8[i] + t4).cos() + 50.0 * ang.cos() + 200.0,
                        qv * ang.sin() + d7[i] * (ang * 0.25).sin() + 200.0,
                    );
                }
            }
            Cache::Scarab { base_x, base_y, e, d, dk, de, ko } => {
                let ct = t.cos();
                for i in 0..base_x.len() {
                    let ang = d[i] + t;
                    emit(
                        (base_x[i] + e[i] * ct + dk[i] * ang.sin()) * 0.7 + ko[i],
                        (base_y[i] + de[i] * ang.cos()) * 0.7 + 130.0,
                    );
                }
            }
            Cache::Plume { y, x11, cx14, e2, y9, sy17 } => {
                let t8 = t * 8.0;
                let t2 = t * 2.0;
                for i in 0..y.len() {
                    let k = (4.0 + (x11[i] + t8).sin()) * cx14[i];
                    let d = (k * k + e2[i]).sqrt() + (y9[i] + t2).sin();
                    let q = 2.0 * (k * 2.0).sin() + sy17[i] * k * (9.0 + 2.0 * (y[i] - d * 3.0).sin());
                    let ang = d * d / 49.0 - t;
                    emit(q + 50.0 * ang.cos() + 200.0, q * ang.sin() + d * 39.0 - 440.0);
                }
            }
            Cache::RibbonVeil { d_base, es, k, e69 } => {
                let st6 = t.sin() / 6.0;
                let t16 = t / 16.0;
                for i in 0..d_base.len() {
                    let d = d_base[i] + st6;
                    let kv = k[i];
                    let q = 99.0 - es[i] / d + kv * (3.0 + (d * d - t).cos() * 2.0);
                    let ang = d * 0.5 + e69[i] - t16;
                    emit(q * ang.sin() + 200.0, (q + 19.0 * d) * ang.cos() + 200.0);
                }
            }
            Cache::Manta { q_base, ky, ed4, c0, e3, d9 } => {
                let t4 = t * 0.25;
                for i in 0..q_base.len() {
                    let q = q_base[i] + ky[i] * (ed4[i] + t).sin();
                    let ang = c0[i] - t4;
                    emit(
                        q * ang.sin() * (ang * 0.25 + e3[i]).cos() + 200.0,
                        q * d9[i] * (ang * 0.5 + 7.0).cos() + 200.0,
                    );
                }
            }
            Cache::Kraken { y7, y9, cy, e, e6, e9, c1, low } => {
                let t8 = t * 0.125;
                for i in 0..y7.len() {
                    let k = y7[i] * if low[i] { (t8 + y9[i]).sin() * 31.0 } else { 9.0 };
                    let ev = e[i];
                    let o = (k * k + ev * ev).sqrt() / 6.0;
                    if k.abs() < 1e-4 || o.abs() < 1e-4 {
                        continue;
                    }
                    let q = 59.0 + cy[i] / k + k / o * 4.0 * (45.0 / (o * ev) + (o * 3.0 - e9[i] - t).sin());
                    let ang = o * 0.5 - e6[i] - t8 + c1[i];
                    emit(q * ang.sin() + 200.0, 200.0 + (q + 70.0) * ang.cos());
                }
            }
            Cache::Ouroboros { y, y19, cy2, ky9, e2, e96, c1, low } => {
                let t8 = t * 8.0;
                for i in 0..y.len() {
                    let k = ky9[i] * if low[i] { (t + y[i]).sin() * 19.0 } else { 9.0 };
                    let o = (k * k + e2[i]).sqrt();
                    let q = y19[i] * k + 69.0 + k * cy2[i] * (o - t8).sin();
                    let ang = o * e96[i] + t + c1[i];
                    emit(q * ang.sin() + 40.0 * (ang * 0.5).sin() + 200.0, 200.0 + (q + 70.0) * ang.cos());
                }
            }
            Cache::Gargoyle { base_x, base_y, e, d, dk, de, ko, eo } => {
                let ct = t.cos();
                for i in 0..base_x.len() {
                    let ang = d[i] + t;
                    emit(
                        (base_x[i] + e[i] * ct + dk[i] * ang.sin()) * 0.7 + ko[i],
                        (base_y[i] + de[i] * ang.cos()) * 0.7 + eo[i],
                    );
                }
            }
            Cache::SpineJelly { s_atan, d, kd, d9, cc, y_base } => {
                let t16 = t * 16.0;
                for i in 0..s_atan.len() {
                    let q = s_atan[i] + 9.0 * (d[i] - t).sin() - kd[i] * (9.0 + (d9[i] - t16).sin() * 3.0);
                    let ang = cc[i] - t;
                    emit(q + 50.0 * ang.cos() + 200.0, q * ang.sin() + y_base[i]);
                }
            }
            Cache::TwinCentipedes { q_base, ks, oe, c0 } => {
                let t8 = t * 0.125;
                for i in 0..q_base.len() {
                    let q = q_base[i] + ks[i] * (oe[i] - t).sin();
                    let ang = c0[i] - t8;
                    emit(q * ang.sin() - 89.0 * (ang / 3.0).cos() + 200.0, 200.0 + (q + 70.0) * ang.cos());
                }
            }
            Cache::Leviathan { y7, y8, cy, e2, e6, e9, c1, low } => {
                let t8 = t * 0.125;
                for i in 0..y7.len() {
                    let k = y7[i] * if low[i] { (t8 + y8[i]).sin() * 31.0 } else { 9.0 };
                    let o = (k * k + e2[i]).sqrt() / 5.0;
                    if k.abs() < 1e-4 || o.abs() < 1e-4 {
                        continue;
                    }
                    let q = 59.0 + cy[i] / k + k / o * 3.0 * (2.0 + (o * 3.0 - e9[i] - t).sin());
                    let ang = o * 0.5 - e6[i] - t8 + c1[i];
                    emit(q * ang.sin() + 200.0, 200.0 + q * ang.cos() - 99.0 * (ang / 3.0).sin());
                }
            }
            Cache::Lorenz { x37, ang0, z4, y_base } => {
                let ph = t * PI / 60.0;
                let sp = ph.sin();
                for i in 0..x37.len() {
                    emit(x37[i] * ((ph + ang0[i]).sin() + 1.2) + 200.0, y_base[i] + sp * z4[i]);
                }
            }
            Cache::Anemone { k, e2, k29, q_base, e6 } => {
                let t2 = t * 2.0;
                let t3 = t * 3.0;
                for i in 0..k.len() {
                    let kv = k[i];
                    let y = (k.len() - 1 - i) as f32 / 885.0;
                    let d = (kv * kv + e2[i]).sqrt() - (t2 - k29[i]).sin();
                    let q = q_base[i] + 19.0 * (t3 - d).sin() + kv * y / 12.0 * (5.0 + (e6[i] - d * 5.0).sin());
                    let c = d * 0.5 - t;
                    emit(q * c.sin() + 200.0, q * c.cos() + d * 9.0 + 150.0);
                }
            }
            Cache::KelpLeaf { d, q_base, ky18, c0, e3d2 } => {
                let t3 = t * 3.0;
                let td3 = t / 3.0;
                for i in 0..d.len() {
                    let dv = d[i];
                    let q = q_base[i] + ky18[i] * (t3 - dv).sin();
                    let c = c0[i] - td3 + (t3 - e3d2[i]).sin() / 9.0;
                    emit(q * c.sin() + 200.0, q * c.cos() + 200.0);
                }
            }
        }
    }
}
