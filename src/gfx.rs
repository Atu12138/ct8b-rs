//! Compact, zero-allocation rendering primitives for 128x160 RGB565 LCD.
use crate::assets::{ASCII10, ASCII8, CN10, ICONS12};
use crate::hw::{fill_rect, set_win, udivmod, wr_pixel, C_BORDER, C_CARD, C_CYAN, C_CYAN_BG, C_SLATE, C_WHITE};

#[inline(never)]
#[link_section = ".rbox_code"]
pub fn draw_rbox(x1: i32, y1: i32, x2: i32, y2: i32, fill: u16, border: u16) {
    fill_rect(x1 + 2, y1 + 1, x2 - 2, y2 - 1, fill);
    fill_rect(x1 + 1, y1 + 2, x2 - 1, y2 - 2, fill);
    fill_rect(x1 + 2, y1,     x2 - 2, y1 + 1, border);
    fill_rect(x1 + 2, y2 - 1, x2 - 2, y2,     border);
    fill_rect(x1,     y1 + 2, x1 + 1, y2 - 2, border);
    fill_rect(x2 - 1, y1 + 2, x2,     y2 - 2, border);
    fill_rect(x1 + 1, y1 + 1, x1 + 2, y1 + 2, border);
    fill_rect(x2 - 2, y1 + 1, x2 - 1, y1 + 2, border);
    fill_rect(x1 + 1, y2 - 2, x1 + 2, y2 - 1, border);
    fill_rect(x2 - 2, y2 - 2, x2 - 1, y2 - 1, border);
}

#[inline(never)]
pub fn draw_f10_str(mut x: i32, y: i32, s: &[u8], fg: u16, bg: u16) {
    for &b in s {
        if b == 0 {
            break;
        }
        if b >= 0x80 {
            let idx = (b - 0x80) as usize;
            let base = if idx * 10 + 10 <= CN10.len() { idx * 10 } else { 0 };
            set_win(x, y, x + 10, y + 9);
            for r in 0..10 {
                let mut bits = unsafe { *CN10.get_unchecked(base + r) };
                for _ in 0..11 {
                    wr_pixel(if (bits & 0x8000) != 0 { fg } else { bg });
                    bits <<= 1;
                }
            }
            x += 11;
        } else {
            let ch = if (0x20..=0x5F).contains(&b) { (b - 0x20) as usize } else { 0 };
            let base = ch * 10;
            set_win(x, y, x + 5, y + 9);
            for r in 0..10 {
                let mut bits = unsafe { *ASCII10.get_unchecked(base + r) };
                for _ in 0..6 {
                    wr_pixel(if (bits & 0x80) != 0 { fg } else { bg });
                    bits <<= 1;
                }
            }
            x += 6;
        }
    }
}

/// Draw 2x scaled ASCII10 digits (10x20 px)
#[inline(never)]
pub fn draw_f10_2x(mut x: i32, y: i32, s: &[u8], fg: u16, bg: u16) {
    for &b in s {
        if b == 0 { break; }
        let ch = if (0x20..=0x5F).contains(&b) { (b - 0x20) as usize } else { 0 };
        set_win(x, y, x + 11, y + 19);
        for r in 0..10 {
            let bits = unsafe { *ASCII10.get_unchecked(ch * 10 + r) };
            for _ in 0..2 {
                let mut m = bits;
                for _ in 0..6 {
                    let c = if (m & 0x80) != 0 { fg } else { bg };
                    wr_pixel(c); wr_pixel(c); m <<= 1;
                }
            }
        }
        x += 12;
    }
}

#[inline(never)]
#[link_section = ".icon_code"]
pub fn draw_f8_str(mut x: i32, y: i32, s: &[u8], fg: u16, bg: u16) {
    for &b in s {
        if b == 0 {
            break;
        }
        let ch = if (0x20..=0x5A).contains(&b) { (b - 0x20) as usize } else { 0 };
        let base = ch * 8;
        set_win(x, y, x + 4, y + 7);
        for r in 0..8 {
            let mut bits = unsafe { *ASCII8.get_unchecked(base + r) };
            for _ in 0..5 {
                wr_pixel(if (bits & 0x80) != 0 { fg } else { bg });
                bits <<= 1;
            }
        }
        x += 5;
    }
}

#[inline(never)]
#[link_section = ".icon_code"]
pub fn draw_icon12(x: i32, y: i32, idx: usize, fg: u16, bg: u16) {
    let safe = if idx < 9 { idx } else { 0 };
    let base = safe * 12;
    set_win(x, y, x + 11, y + 11);
    for r in 0..12 {
        let mut bits = unsafe { *ICONS12.get_unchecked(base + r) };
        for _ in 0..12 {
            wr_pixel(if (bits & 0x8000) != 0 { fg } else { bg });
            bits <<= 1;
        }
    }
}

/// Draw 2 or 3 tab pills at y=33..46 across x=4..124.
/// `focused` = true when cursor is on the Tab bar (bright fill + border).
#[inline(never)]
pub fn draw_tabs(tabs: &[&[u8]], active: usize, focused: bool) {
    let w: i32 = if tabs.len() >= 3 { 38 } else { 58 };
    for (i, label) in tabs.iter().enumerate() {
        let x1 = 4 + (i as i32) * (w + 3);
        let on = i == active;
        let bg = if on && focused { C_CYAN_BG } else { C_CARD };
        let fg = if !on { C_SLATE } else if focused { C_WHITE } else { C_CYAN };
        draw_rbox(x1, 33, x1 + w, 46, bg, if on { C_CYAN } else { C_BORDER });
        draw_f10_str(x1 + ((w - str_w(label)) >> 1).max(2), 35, label, fg, bg);
    }
}

#[inline(never)]
#[link_section = ".rbox_code"]
pub fn str_w(s: &[u8]) -> i32 {
    let mut w = 0i32;
    for &b in s {
        if b == 0 { break; }
        w += if b >= 0x80 { 11 } else { 6 };
    }
    w
}

/// Draw one rounded settings row card in arbitrary [x1..x2] width (reused for 2-col Gyro grid!).
#[inline(never)]
pub fn draw_kv_box(x1: i32, y1: i32, x2: i32, h: i32, state: u8, label: &[u8], val: &[u8], val_col: u16) {
    let (bg, bd, vc) = match state {
        3 => (C_CARD, crate::hw::C_GREEN, crate::hw::C_GREEN),
        2 => (crate::hw::C_AMBER_OV, crate::hw::C_AMBER, crate::hw::C_AMBER),
        1 => (C_CYAN_BG, C_CYAN, val_col),
        _ => (C_CARD, C_BORDER, val_col),
    };
    draw_rbox(x1, y1, x2, y1 + h, bg, bd);
    let ty = y1 + ((h - 10) >> 1);
    draw_f10_str(x1 + 4, ty, label, C_WHITE, bg);
    let vx = (x2 - 4 - str_w(val)).max(x1 + 24);
    draw_f10_str(vx, ty, val, vc, bg);
}

#[inline(never)]
pub fn draw_kv_row_h(row: usize, y0: i32, h: i32, state: u8, label: &[u8], val: &[u8], val_col: u16) {
    draw_kv_box(4, y0 + (row as i32) * (h + 2), 124, h, state, label, val, val_col);
}

#[inline(never)]
#[link_section = ".menu_extra"]
pub fn draw_kv_row(row: usize, y0: i32, state: u8, label: &[u8], val: &[u8], val_col: u16) {
    draw_kv_row_h(row, y0, 16, state, label, val, val_col);
}

#[inline(never)]
pub fn fmt_mv(mv: u16, out: &mut [u8; 6]) {
    let (v, rem) = udivmod(mv as u32, 1000);
    let (q10, _) = udivmod(rem, 10);
    let (d1, d2) = udivmod(q10, 10);
    out[4] = b'V';
    out[5] = 0;
    if v >= 10 {
        let (vt, vo) = udivmod(v, 10);
        out[0] = b'0' + vt as u8;
        out[1] = b'0' + vo as u8;
        out[2] = b'.';
        out[3] = b'0' + d1 as u8;
    } else {
        out[0] = b'0' + v as u8;
        out[1] = b'.';
        out[2] = b'0' + d1 as u8;
        out[3] = b'0' + d2 as u8;
    }
}

#[inline(never)]
pub fn fmt_dv(dv: u16, out: &mut [u8; 6]) {
    let (v, d) = udivmod(dv as u32, 10);
    let (vt, vo) = udivmod(v, 10);
    out[0] = if vt == 0 { b' ' } else { b'0' + vt as u8 };
    out[1] = b'0' + vo as u8;
    out[2] = b'.';
    out[3] = b'0' + d as u8;
    out[4] = b'V';
    out[5] = 0;
}

#[inline(never)]
pub fn fmt_u4(v: u16, out: &mut [u8; 5]) {
    let n = v.min(9999) as u32;
    let (d0, r) = udivmod(n, 1000);
    let (d1, r) = udivmod(r, 100);
    let (d2, d3) = udivmod(r, 10);
    out[0] = if d0 == 0 { b' ' } else { b'0' + d0 as u8 };
    out[1] = if (d0 | d1) == 0 { b' ' } else { b'0' + d1 as u8 };
    out[2] = if (d0 | d1 | d2) == 0 { b' ' } else { b'0' + d2 as u8 };
    out[3] = b'0' + d3 as u8;
    out[4] = 0;
}

#[inline(never)]
pub fn fmt_pct2(p: u8, out: &mut [u8; 4]) {
    let (t, o) = udivmod(p.min(99) as u32, 10);
    out[0] = if t == 0 { b' ' } else { b'0' + t as u8 };
    out[1] = b'0' + o as u8;
    out[2] = b'%';
    out[3] = 0;
}

#[inline(never)]
pub fn fmt_pct3(p: u8, out: &mut [u8; 5]) {
    let (h, r) = udivmod(p.min(100) as u32, 100);
    let (t, o) = udivmod(r, 10);
    out[0] = if h == 0 { b' ' } else { b'0' + h as u8 };
    out[1] = if (h | t) == 0 { b' ' } else { b'0' + t as u8 };
    out[2] = b'0' + o as u8;
    out[3] = b'%';
    out[4] = 0;
}

#[inline(never)]
pub fn fmt_signed(v: i8, out: &mut [u8; 5]) {
    out[0] = if v >= 0 { b'+' } else { b'-' };
    let (t, o) = udivmod((v as i32).unsigned_abs(), 10);
    out[1] = b'0' + t as u8;
    out[2] = b'0' + o as u8;
    out[3] = 0;
}
