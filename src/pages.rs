//! All 9 modern tabbed CT-8B settings pages (04..20) with 3-state focus
//! (0=Tab bar, 1=Row browse, 2=Edit locked with fine 1% step & hold repeat)
//! and live top-down Gyro / Light-group preview animations.
use crate::assets::*;
use crate::gfx::*;
use crate::hw::*;
use crate::settings::Config;

const SW_STR: &[u8]   = b"SWA\0SWB\0H5\0\0H6\0\0VRA\0VRB\0";
const ANG_STR: &[u8]  = b"90\0\0180\0270\0";
const TM_STR: &[u8]   = b"15S\030S\060S\0OFF\0";
const PAT_STR: &[u8]  = b"AAAA\0ABAB\0AABB\0";

#[inline(never)]
#[link_section = ".rbox_code"]
fn tbl_slice(tbl: &'static [u8], idx: usize, stride: usize) -> &'static [u8] {
    unsafe { tbl.get_unchecked(idx * stride..idx * stride + stride) }
}

#[inline(always)]
fn ch_lbl(base: u8, i: usize, out: &mut [u8; 4]) -> &[u8] {
    out[0] = b'C'; out[1] = b'H'; out[2] = base + (i as u8); out[3] = 0; out
}

#[inline(never)]
pub fn tab_count(sub: u8) -> u8 {
    ((0x0003_5AEBu32 >> ((sub as u32) << 1)) & 3) as u8 // sub 8 (系统显示) now has 3 tabs: 系统/KEY/关于
}

#[inline(never)]
pub fn row_count(sub: u8, tab: u8) -> u8 {
    const R: [u8; 27] = [
        6, 6, 6, // 0: ch_tune
        6, 6, 1, // 1: map
        3, 2, 1, // 2: mix/servo
        5, 5, 4, // 3: smart (gyro/light/cruise)
        1, 1, 1, // 4: model
        2, 3, 1, // 5: rf/fs
        3, 1, 1, // 6: batt
        1, 1, 1, // 7: calib
        6, 2, 1, // 8: sys / KEY+USB / about
    ];
    unsafe { *R.get_unchecked((sub as usize) * 3 + (tab as usize)) }
}

/// Returns true if pressing H6 on this row locks into Edit mode (sub_focus = 2)
/// for fine Left/Right adjustment (with 1% step & hold repeat).
#[inline(never)]
pub fn row_is_editable(sub: u8, tab: u8, row: u8) -> bool {
    match (sub, tab) {
        (0, 1) | (0, 2) | (1, _) | (2, _) | (6, _) => true,
        (3, 0) => row == 1 || row >= 3,
        (3, 1) => row >= 1,
        (5, 1) => row == 1,
        (8, 0) => row <= 2,
        (8, 1) => row == 0,
        _ => false,
    }
}

#[inline(always)]
fn row_state(focus: u8, sel_row: usize, idx: usize) -> u8 {
    if idx != sel_row { 0 } else { focus }
}

/// Compact dual-half EPA (L from mid->left, R from mid->right, each 50%) and TRIM progress bar.
#[inline(never)]
#[link_section = ".pages_code"]
fn draw_row_bar(y: i32, is_trim: bool, val_l: i32, val_r: i32, st: u8) {
    const MID: i32 = 60;
    fill_rect(32, y, 88, y + 3, C_BORDER);
    let y2 = y + 3;
    let (a, b) = if is_trim {
        let dx = (val_l * 72) >> 7;
        if dx < 0 { (MID + dx, MID + 1) } else { (MID, MID + dx + 1) }
    } else {
        fill_rect(MID, y, MID + ((val_r * 36) >> 7), y2, if st == 3 { C_GREEN } else { C_CYAN });
        (MID - ((val_l * 36) >> 7), MID)
    };
    fill_rect(a, y, b, y2, if st == 2 { C_AMBER } else { C_CYAN });
}

#[inline(never)]
pub fn draw_anim_if_changed(sub: u8, tab: u8, row: u8, cfg: &Config, cache: &mut u16) {
    let key: u16 = if sub == 3 && tab == 0 {
        let ch1 = read_ch_us(0) as i32;
        let s: u16 = if ch1 < 1400 { 1 } else if ch1 > 1600 { 2 } else { 0 };
        (cfg.gyro_on as u16) | ((cfg.gyro_dir as u16) << 1) | (s << 2) | ((cfg.gyro_gain as u16) << 4)
    } else if sub == 3 && tab == 1 {
        (cfg.lgt_all as u16) | ((cfg.lgt_pat as u16) << 1) | ((row as u16) << 3)
    } else if sub == 5 && tab == 0 {
        (cfg.rf_on as u16) | ((unsafe { core::ptr::read_volatile(0x2000_0DCF as *const u8) < 3 } as u16) << 1)
    } else {
        return;
    };
    if *cache != key {
        let redraw = *cache != 0xFFFF;
        *cache = key;
        if redraw { draw_subpage(sub, tab, row, 1, cfg); }
    }
}

#[inline(never)]
#[link_section = ".menu_extra"]
pub fn draw_gyro_anim(cfg: &Config) {
    draw_rbox(4, 48, 124, 88, C_CARD, C_BORDER);
    let on = cfg.gyro_on != 0;
    let ch1 = read_ch_us(0) as i32 - 1500;
    let dir: i32 = if !on { 0 } else if (ch1 < -100) ^ (cfg.gyro_dir != 0) { 1 } else { -1 };
    let bc = if on { C_CYAN } else { C_SLATE };
    draw_rbox(21, 55, 39, 81, C_BG, bc);
    fill_rect(24, 61, 36, 67, C_CYAN_BG);
    let s = dir * 2;
    let mut x = 18i32;
    while x <= 39 {
        fill_rect(x, 72, x + 3, 79, C_SLATE);
        fill_rect(x + s, 57, x + s + 3, 62, bc);
        x += 21;
    }
    let ax = if dir < 0 { 12 } else { 46 };
    fill_rect(ax, 60, ax + 2, 76, bc);
    draw_f10_str(58, 53, if on { &STR_T_GYR } else { &STR_OFF }, if on { C_WHITE } else { C_SLATE }, C_CARD);
    let mut b = [0u8; 5];
    fmt_pct3(cfg.gyro_gain, &mut b);
    draw_f10_str(94, 53, &b, C_CYAN, C_CARD);
    draw_f8_str(56, 71, if dir < 0 { b"<< L\0" } else if dir > 0 { b"R >>\0" } else { b"--\0" }, if dir != 0 { C_AMBER } else { C_SLATE }, C_CARD);
}

/// Top-down RC Light-group preview animation (card y=48..79).
/// STRICTLY lights ONLY the group matching the currently selected row!
#[inline(never)]
#[link_section = ".menu_extra"]
pub fn draw_light_anim(cfg: &Config, sel_row: u8) {
    draw_rbox(4, 48, 124, 79, C_CARD, C_BORDER);
    fill_rect(42, 56, 86, 71, C_BG);
    let all = cfg.lgt_all != 0;
    let hdc = if all && sel_row <= 1 { C_WHITE } else { C_BORDER };
    let hzc = if all && (sel_row == 0 || sel_row == 2) { C_AMBER } else { C_BORDER };
    let st_on = all && (sel_row == 0 || sel_row >= 3);
    let mut i = 0i32;
    while i < 2 {
        fill_rect(88, 57 + i * 9, 94, 61 + i * 9, hdc);
        let hy = 56 + i * 13;
        fill_rect(37, hy, 40, hy + 2, hzc);
        fill_rect(85, hy, 88, hy + 2, hzc);
        i += 1;
    }
    let pat = cfg.lgt_pat;
    for k in 0..4u8 {
        let col = if !st_on { C_BORDER }
        else if sel_row == 0 { C_CYAN }
        else if pat == 0 { C_WHITE }
        else if ((k >> (pat - 1)) & 1) == 0 { C_RED } else { C_CYAN };
        let sy = 57 + (k as i32) * 3;
        fill_rect(60, sy, 65, sy + 2, col);
    }
}

#[inline(always)]
pub fn draw_rf_anim(cfg: &Config) {
    draw_rbox(4, 49, 124, 84, C_CARD, C_BORDER);
    let pairing = unsafe { core::ptr::read_volatile(0x2000_0DCF as *const u8) < 3 };
    let (bc, txt): (u16, &[u8]) = if pairing { (C_AMBER, b"PAIR\0") }
        else if cfg.rf_on != 0 { (C_GREEN, &STR_ON) } else { (C_SLATE, &STR_OFF) };
    fill_rect(30, 69, 34, 73, bc);
    for r in 0..3i32 {
        let w = 6 + r * 6;
        let y = 64 - r * 4;
        fill_rect(32 - w, y, 32 + w, y + 2, if r == 0 || pairing { bc } else { C_CYAN });
    }
    draw_f10_str(56, 61, txt, bc, C_CARD);
}

#[inline(never)]
#[link_section = ".text"]
fn cal_x(v: u16) -> i32 {
    (64 + (((v as i32) - 1500) >> 3)).clamp(15, 113)
}

/// Compact calibration dual-bar view with min/max vertical marker ticks (y=36..104).
#[inline(never)]
#[link_section = ".pages_code"]
pub fn draw_calib_anim(full: bool, last: &mut [u16; 6]) {
    let mut b = [0u8; 5];
    let p = last.as_mut_ptr();
    for i in 0..2usize {
        let y = 36 + (i as i32) * 36;
        let v = read_ch_us(i);
        let j = 2 + i * 2;
        unsafe {
            let mn = p.add(j);
            let mx = p.add(j + 1);
            if full {
                draw_rbox(4, y, 124, y + 32, C_CARD, C_BORDER);
                draw_f8_str(12, y + 6, &[b'C', b'H', b'1' + i as u8, 0], C_SLATE, C_CARD);
                *mn = v; *mx = v;
            } else {
                if v < *mn { *mn = v; }
                if v > *mx { *mx = v; }
                if v == *p.add(i) { continue; }
            }
            *p.add(i) = v;
            fmt_u4(v, &mut b);
            draw_f8_str(96, y + 6, &b, C_WHITE, C_CARD);
            fill_rect(9, y + 16, 119, y + 27, C_CARD);
            fill_rect(12, y + 19, 116, y + 24, C_BORDER);
            let x1 = cal_x(*mn);
            let x2 = cal_x(*mx);
            fill_rect(x1, y + 16, x1 + 2, y + 27, C_AMBER);
            fill_rect(x2, y + 16, x2 + 2, y + 27, C_AMBER);
            let tx = cal_x(v);
            fill_rect(tx - 3, y + 18, tx + 3, y + 25, if i == 0 { C_CYAN } else { C_GREEN });
        }
    }
}

#[inline(never)]
#[link_section = ".pages_code"]
fn draw_sw_row(row: usize, y0: i32, st: u8, lbl: &[u8], on: bool) {
    let (s, c): (&[u8], u16) = if on { (&STR_ON, C_GREEN) } else { (&STR_OFF, C_SLATE) };
    draw_kv_row(row, y0, st, lbl, s, c);
}

#[inline(never)]
#[link_section = ".pages_code"]
pub fn draw_subpage(sub: u8, tab: u8, row: u8, focus: u8, cfg: &Config) {
    let r = row as usize;
    let tab_foc = focus == 0;
    draw_f10_str(6, 20, unsafe { &MENU_TILES.get_unchecked((sub as usize).min(8)).label }, C_WHITE, C_BG);
    match sub {
        // 04-07: 通道调校 -> reuse existing draw_kv_row
        0 => {
            draw_tabs(&[&STR_T_REV, &STR_T_EPA, &STR_T_TRIM], tab as usize, tab_foc);
            let mut b = [0u8; 5];
            let mut cl = [0u8; 4];
            for i in 0..6usize {
                let st = row_state(focus, r, i);
                let nm = ch_lbl(b'1', i, &mut cl);
                match tab {
                    0 => {
                        let rev = ((cfg.ch_rev >> i) & 1) != 0;
                        let (lbl, col): (&[u8], u16) = if rev { (&STR_REV, C_AMBER) } else { (&STR_NORM, C_GREEN) };
                        draw_kv_row(i, 49, st, nm, lbl, col);
                    }
                    _ => {
                        let is_t = tab != 1;
                        let vl = unsafe { if is_t { *cfg.ch_trim.get_unchecked(i) as i32 } else { *cfg.ch_epa.get_unchecked(i) as i32 } };
                        let vr = unsafe { *cfg.ch_epa_r.get_unchecked(i) as i32 };
                        let col = if is_t { C_WHITE } else { C_CYAN };
                        if is_t { fmt_signed(vl as i8, &mut b); }
                        else { fmt_pct3(if st == 3 { vr as u8 } else { vl as u8 }, &mut b); }
                        draw_kv_row(i, 49, st, nm, &b, col);
                        draw_row_bar(49 + (i as i32) * 18 + 6, is_t, vl, vr, st);
                    }
                }
            }
        }
        // 07-08: 按键映射 (映射 / 定义)
        1 => {
            draw_tabs(&[&STR_T_MAP, &STR_T_DEF], tab as usize, tab_foc);
            let mut cl = [0u8; 4];
            for i in 0..6usize {
                let st = row_state(focus, r, i);
                if tab == 0 {
                    let s = (unsafe { *cfg.ch_map.get_unchecked(i) } as usize).min(5);
                    draw_kv_row(i, 49, st, ch_lbl(b'3', i, &mut cl), tbl_slice(SW_STR, s, 4), C_CYAN);
                } else {
                    let v: &[u8] = match unsafe { *cfg.sw_mode.get_unchecked(i) } {
                        0 => &STR_M_MOM,
                        1 => &STR_M_2,
                        2 => &STR_M_3,
                        _ => b"CH\0",
                    };
                    draw_kv_row(i, 49, st, tbl_slice(SW_STR, i, 4), v, C_CYAN);
                }
            }
        }
        // 09-10: 混控舵机 (混控 / 舵机)
        2 => {
            draw_tabs(&[&STR_T_MIX, &STR_T_SRV], tab as usize, tab_foc);
            if tab == 0 {
                let mn: &[u8] = if cfg.mix_mode == 0 { &STR_MIX_NO }
                    else if cfg.mix_mode == 1 { &STR_MIX_TK }
                    else { tbl_slice(b"4WS\0B1\0\0B2\0\0B3\0\0", ((cfg.mix_mode - 2) as usize).min(3), 4) };
                draw_kv_row(0, 52, row_state(focus, r, 0), &STR_T_MIX, mn, C_CYAN);
                let mut i = 0usize;
                while i < 2 {
                    let src = if i == 0 { cfg.mix_src } else { cfg.mix_dst };
                    let ch = [b'C', b'H', b'1' + (src & 7), 0];
                    let lbl = [b'C', b'H', b'-', b'A' + i as u8, 0];
                    draw_kv_row(1 + i, 56, row_state(focus, r, 1 + i), &lbl, &ch, C_WHITE);
                    i += 1;
                }
            } else {
                // Stock servo freq: 50 + field*5 Hz (field 0..=66 -> 50..380 Hz); angle: 90/180/270
                let mut b = [0u8; 5];
                fmt_u4(50 + (cfg.servo_freq.min(66) as u16) * 5, &mut b);
                draw_kv_row(0, 52, row_state(focus, r, 0), &STR_SRV_FRQ, &b, C_CYAN);
                draw_kv_row(1, 52, row_state(focus, r, 1), &STR_SRV_ANG, tbl_slice(ANG_STR, (cfg.servo_ang as usize).min(2), 4), C_CYAN);
            }
        }
        // 11-12: 智能 (陀螺仪 / 灯光 / 定速)
        3 => {
            draw_tabs(&[&STR_T_GYR, &STR_T_LGT, &STR_T_CC], tab as usize, tab_foc);
            let mut b = [0u8; 5];
            if tab == 0 {
                draw_gyro_anim(cfg);
                // 2-column compact grid below the tall vertical-car preview card (y=92, 114, 136)
                let mut k = 0usize;
                while k < 2 {
                    let (lbl, s, c) = if k == 0 {
                        (&STR_T_GYR[..], if cfg.gyro_on != 0 { &STR_ON[..] } else { &STR_OFF[..] }, if cfg.gyro_on != 0 { C_GREEN } else { C_SLATE })
                    } else {
                        (&STR_G_DIR[..], if cfg.gyro_dir != 0 { &STR_REV[..] } else { &STR_NORM[..] }, if cfg.gyro_dir != 0 { C_AMBER } else { C_GREEN })
                    };
                    draw_kv_box(4, 92 + (k as i32) * 22, 62, 20, row_state(focus, r, k * 2), lbl, s, c);
                    k += 1;
                }
                let mut i = 0usize;
                while i < 3 {
                    let gv = if i == 0 { cfg.gyro_gain } else if i == 1 { cfg.gyro_pri } else { cfg.gyro_shk };
                    let lb: &[u8] = if i == 0 { &STR_G_GAIN } else if i == 1 { &STR_G_PRI } else { &STR_G_SHK };
                    fmt_pct3(gv, &mut b);
                    let x = if i == 2 { 4 } else { 66 };
                    let rr = if i == 0 { 1 } else { i + 2 };
                    draw_kv_box(x, 92 + (i as i32) * 22, 124, 20, row_state(focus, r, rr), lb, &b, C_CYAN);
                    i += 1;
                }
            } else if tab == 1 {
                draw_light_anim(cfg, row);
                let (s, c): (&[u8], u16) = if cfg.lgt_all != 0 { (&STR_ON, C_GREEN) } else { (&STR_OFF, C_SLATE) };
                draw_kv_row_h(0, 82, 13, row_state(focus, r, 0), &STR_L_ALL, s, c);
                let mut i = 0usize;
                let mut cl = [0u8; 4];
                while i < 3 {
                    let lv = unsafe { *(&cfg.lgt_hd as *const u8).add(i) };
                    let lb: &[u8] = if i == 0 { &STR_L_HD } else if i == 1 { &STR_L_HZ } else { &STR_L_ST };
                    draw_kv_row_h(1 + i, 82, 13, row_state(focus, r, 1 + i), lb, ch_lbl(b'3', (lv as usize).min(5), &mut cl), C_CYAN);
                    i += 1;
                }
                draw_kv_row_h(4, 82, 13, row_state(focus, r, 4), &STR_L_PT, tbl_slice(PAT_STR, (cfg.lgt_pat as usize).min(2), 5), C_AMBER);
            } else {
                let on = (cfg.cruise_cfg & 1) != 0;
                let tc = if on { C_GREEN } else { C_BORDER };
                draw_rbox(4, 49, 124, 81, C_CARD, tc);
                draw_f10_str(12, 53, if on { &STR_ON } else { &STR_OFF }, if on { C_GREEN } else { C_SLATE }, C_CARD);
                fill_rect(12, 66, 116, 72, C_BORDER);
                fill_rect(64, 66, if on { 96 } else { 66 }, 72, tc);
                let mut i = 0usize;
                while i < 4 {
                    let lb: &[u8] = if i == 0 { &STR_T_CC } else if i == 1 { b"EQ\0" } else if i == 2 { b"BRK\0" } else { &STR_REV };
                    draw_sw_row(i, 84, row_state(focus, r, i), lb, (cfg.cruise_cfg & (1 << i)) != 0);
                    i += 1;
                }
            }
        }
        // 13-14: 模型管理 (槽位 / 复位)
        4 => {
            draw_tabs(&[&STR_T_SLOT, &STR_T_RST], tab as usize, tab_foc);
            if tab == 0 {
                let mut i = 0usize;
                while i < 4 {
                    let x1 = 4 + ((i & 1) as i32) * 62;
                    let y1 = 56 + ((i >> 1) as i32) * 44;
                    let (bg, bd, tc) = if !tab_foc && (row as usize) == i { (C_AMBER_OV, C_AMBER, C_AMBER) }
                        else if cfg.model_slot as usize == i { (C_CYAN_BG, C_CYAN, C_CYAN) }
                        else { (C_CARD, C_BORDER, C_WHITE) };
                    draw_rbox(x1, y1, x1 + 58, y1 + 38, bg, bd);
                    draw_f10_2x(x1 + 11, y1 + 9, &[b'M', b'-', b'1' + i as u8, 0], tc, bg);
                    i += 1;
                }
            } else {
                draw_rbox(10, 62, 118, 126, C_CARD, C_RED);
                draw_f10_2x(46, 72, &[b'M', b'-', b'1' + (cfg.model_slot.min(3)), 0], C_WHITE, C_CARD);
                draw_rbox(22, 100, 106, 118, C_RED, C_RED);
                draw_f10_str(42, 104, &STR_RST_DO, C_WHITE, C_RED);
            }
        }
        // 15-16: 对码保护 (对码 / 失控) — with pulsing 2.4G RF wave icon!
        5 => {
            draw_tabs(&[&STR_T_PAIR, &STR_T_FS], tab as usize, tab_foc);
            if tab == 0 {
                draw_rf_anim(cfg);
                draw_sw_row(0, 90, row_state(focus, r, 0), &STR_RF_SW, cfg.rf_on != 0);
                draw_kv_row(1, 90, row_state(focus, r, 1), &STR_RF_PAIR, b"H6\0", C_CYAN);
            } else {
                let (m, mc): (&[u8], u16) = if cfg.fs_mode == 0 { (&STR_FS_HOLD, C_CYAN) } else { (b"VAL\0", C_AMBER) };
                draw_kv_row(0, 56, row_state(focus, r, 0), &STR_FS_MOD, m, mc);
                let mut b = [0u8; 5];
                fmt_u4(cfg.fs_val, &mut b);
                draw_kv_row(1, 56, row_state(focus, r, 1), &STR_FS_VAL, &b, C_WHITE);
                draw_kv_row(2, 56, row_state(focus, r, 2), &STR_FS_SYNC, b"H6\0", C_CYAN);
            }
        }
        // 17: 回传电池 (实时修正总压 + 单节压 + 节数 + 低压报警条 + 居中零点修正条, 不写 LiPo)
        6 => {
            draw_rbox(4, 33, 124, 71, C_CARD, C_BORDER);
            let cal_mv = read_rx_mv();
            let mut vb = [0u8; 6];
            fmt_mv(cal_mv, &mut vb);
            draw_f10_2x(8, 38, &vb, C_WHITE, C_CARD);
            let (cell_mv, _) = crate::calc_rx_batt(cal_mv, cfg.batt_cells);
            fmt_mv(cell_mv, &mut vb);
            draw_f8_str(10, 60, &vb, C_SLATE, C_CARD);
            let cb = [b'1' + cfg.batt_cells, b'S', 0];
            let cn: &[u8] = if cfg.batt_cells == 0 { &STR_B_AUTO } else { &cb };
            draw_f10_str(86, 40, cn, C_CYAN, C_CARD);
            draw_kv_row(0, 75, row_state(focus, r, 0), &STR_B_CELL, cn, C_CYAN);
            fmt_dv(cfg.batt_alarm as u16, &mut vb);
            draw_kv_row_h(0, 94, 24, row_state(focus, r, 1), &STR_B_ALM, &vb, C_AMBER);
            fill_rect(9, 113, 119, 116, C_BORDER);
            fill_rect(9, 113, 9 + (cfg.batt_alarm - 50) as i32, 116, C_AMBER);
            fmt_signed(cfg.batt_trim, unsafe { &mut *(vb.as_mut_ptr() as *mut [u8; 5]) });
            draw_kv_row_h(0, 121, 24, row_state(focus, r, 2), &STR_B_CAL, &vb, C_WHITE);
            fill_rect(9, 140, 119, 143, C_BORDER);
            let tx = 64 + (cfg.batt_trim as i32) * 5;
            let (sx, ex) = if tx < 64 { (tx, 64) } else { (64, tx) };
            fill_rect(sx, 140, ex + 2, 143, C_CYAN);
        }
        // 18: 摇杆校准 (3步交互: 1=回中采样, 4=打满范围, 5=完成)
        7 => {
            draw_calib_anim(true, &mut [1500u16; 6]);
            let col = if focus == 5 { C_GREEN } else { C_CYAN };
            draw_rbox(10, 112, 118, 136, C_CYAN_BG, col);
            let txt: &[u8] = if focus == 4 { b"2/3\0" } else if focus == 5 { b"OK!\0" } else { &STR_C_DO };
            draw_f10_str(42, 119, txt, col, C_CYAN_BG);
        }
        // 19-20: 系统显示 (系统 / KEY 快捷 / 关于)
        _ => {
            draw_tabs(&[&STR_T_SYS, b"KEY\0", &STR_T_ABT], tab as usize, tab_foc);
            if tab == 0 {
                let mut b = [0u8; 5];
                let mut i = 0usize;
                while i < 2 {
                    fmt_pct3(if i == 0 { cfg.bl_on } else { cfg.bl_slp }, &mut b);
                    draw_kv_row(i, 49, row_state(focus, r, i), if i == 0 { &STR_S_BL } else { &STR_S_SLP }, &b, C_CYAN);
                    i += 1;
                }
                draw_kv_row(2, 49, row_state(focus, r, 2), &STR_S_TM, tbl_slice(TM_STR, (cfg.bl_tm as usize).min(3), 4), C_CYAN);
                i = 0;
                while i < 3 {
                    let sv = unsafe { *(&cfg.beep as *const u8).add(i) };
                    let lb: &[u8] = if i == 0 { &STR_S_BEEP } else if i == 1 { &STR_S_APO } else { &STR_S_LOCK };
                    draw_sw_row(3 + i, 49, row_state(focus, r, 3 + i), lb, sv != 0);
                    i += 1;
                }
            } else if tab == 1 {
                let rk = cfg.right_key;
                let rl: &[u8] = if rk == 0 { &STR_MENU } else { unsafe { &MENU_TILES.get_unchecked((rk - 1) as usize).label } };
                draw_kv_row(0, 56, row_state(focus, r, 0), b"KEY\0", rl, C_AMBER);
                draw_sw_row(1, 56, row_state(focus, r, 1), b"USB\0", cfg.usb_sim != 0);
            } else {
                draw_kv_row(0, 50, 0, &STR_AB_DEV, b"CT-8B\0", C_WHITE);
                draw_kv_row(1, 50, 0, &STR_AB_FW, b"V1.18\0", C_CYAN);
                draw_rbox(10, 114, 118, 136, C_CARD, C_RED);
                draw_f10_str(42, 120, &STR_AB_RST, C_RED, C_CARD);
            }
        }
    }
}

#[inline(never)]
#[link_section = ".icon_code"]
pub fn wrap_u8(val: u8, dir: i8, count: u8) -> u8 {
    let n = val.wrapping_add(dir as u8);
    if n >= count { if dir < 0 { count - 1 } else { 0 } } else { n }
}

#[inline(never)]
#[link_section = ".text"]
fn clamp_i16(v: i16, lo: i16, hi: i16) -> i16 {
    if v < lo { lo } else if v > hi { hi } else { v }
}

/// Adjust a locked editable row by `dir` (-1 = LEFT, +1 = RIGHT) with `fast` (turbo ±5 on numeric rows).
#[inline(never)]
#[link_section = ".menu_extra"]
pub fn adjust_value(sub: u8, tab: u8, row: u8, dir: i8, fast: bool, focus: u8, cfg: &mut Config) {
    let i = (row as usize).min(5);
    let step: i16 = if fast { dir as i16 * 5 } else { dir as i16 };
    let mut cmd = 0u32;
    match (sub, tab) {
        (0, 1) => unsafe {
            let p = if focus == 3 { cfg.ch_epa_r.get_unchecked_mut(i) } else { cfg.ch_epa.get_unchecked_mut(i) };
            *p = clamp_i16(*p as i16 + step, 0, 100) as u8;
        }
        (0, 2) => unsafe {
            let p = cfg.ch_trim.get_unchecked_mut(i);
            *p = clamp_i16(*p as i16 + step, -50, 50) as i8;
        }
        (1, 0) => unsafe {
            let p = cfg.ch_map.get_unchecked_mut(i);
            *p = wrap_u8(*p, dir, 6);
        }
        (1, 1) => unsafe {
            let p = cfg.sw_mode.get_unchecked_mut(i);
            *p = wrap_u8(*p, dir, 4);
        }
        (2, 0) => unsafe {
            let p = (&mut cfg.mix_mode as *mut u8).add(row.min(2) as usize);
            *p = wrap_u8(*p, dir, if row == 0 { 6 } else { 8 });
        },
        (2, 1) => {
            if row == 0 { cfg.servo_freq = clamp_i16(cfg.servo_freq as i16 + step, 0, 66) as u8; }
            else { cfg.servo_ang = wrap_u8(cfg.servo_ang, dir, 3); }
            unsafe {
                let v = (core::ptr::read_volatile(STOCK_CFG_EC) & !((0x7F << 10) | (0x03 << 17)))
                    | ((cfg.servo_freq as u32) << 10) | ((cfg.servo_ang as u32) << 17);
                core::ptr::write_volatile(STOCK_CFG_EC, v);
            }
            cmd = 0x35;
        }
        (3, 0) => {
            match row {
                1 => cfg.gyro_gain = clamp_i16(cfg.gyro_gain as i16 + step, 0, 100) as u8,
                3 => cfg.gyro_pri  = clamp_i16(cfg.gyro_pri  as i16 + step, 0, 100) as u8,
                4 => cfg.gyro_shk  = clamp_i16(cfg.gyro_shk  as i16 + step, 0, 100) as u8,
                _ => return,
            }
            sync_gyro(cfg);
        }
        (3, 1) => if row <= 3 {
            unsafe {
                let p = (&mut cfg.lgt_hd as *mut u8).add((row - 1) as usize);
                *p = wrap_u8(*p, dir, 6);
            }
        } else {
            cfg.lgt_pat = wrap_u8(cfg.lgt_pat, dir, 3);
            cmd = 0x37;
        },
        (5, 1) => cfg.fs_val = (clamp_i16(cfg.fs_val as i16 + step * 10, 1000, 2000)) as u16,
        (6, _) => match row {
            0 => cfg.batt_cells = wrap_u8(cfg.batt_cells, dir, 4),
            1 => cfg.batt_alarm = clamp_i16(cfg.batt_alarm as i16 + step, 50, 160) as u8,
            _ => {
                let t = clamp_i16(cfg.batt_trim as i16 + dir as i16, -10, 10);
                cfg.batt_trim = t as i8;
                unsafe { core::ptr::write_volatile(RX_MV_TRIM, t * 10); }
            }
        },
        (8, 0) => match row {
            0 => cfg.bl_on = clamp_i16(cfg.bl_on as i16 + step, 10, 100) as u8,
            1 => cfg.bl_slp = clamp_i16(cfg.bl_slp as i16 + step, 5, 50) as u8,
            2 => cfg.bl_tm = wrap_u8(cfg.bl_tm, dir, 4),
            _ => {}
        },
        (8, 1) => {
            cfg.right_key = wrap_u8(cfg.right_key, dir, 10);
            save_nvm(cfg);
        }
        _ => {}
    }
    if sub == 0 { sync_ch(i, cfg); }
    if cmd != 0 { rf_cmd(cmd); }
}

/// Immediate toggle/action for non-numeric rows (switches, reset, model slot).
#[inline(never)]
#[link_section = ".menu_extra"]
pub fn toggle_row(sub: u8, tab: u8, row: u8, cfg: &mut Config) {
    let i = row as usize;
    let mut cmd = 0u32;
    match (sub, tab) {
        (0, 0) => {
            cfg.ch_rev ^= 1 << i;
            unsafe {
                let p = STOCK_CH_WORDS.add(i);
                core::ptr::write_volatile(p, core::ptr::read_volatile(p) ^ 0x4000);
            }
            cmd = 0x32;
        }
        (3, 0) => if row == 0 || row == 2 {
            if row == 0 { cfg.gyro_on ^= 1; } else { cfg.gyro_dir ^= 1; }
            sync_gyro(cfg);
        },
        (3, 1) => if row == 0 {
            cfg.lgt_all ^= 1;
            unsafe { core::ptr::write_volatile(STOCK_LGT_BYTE, cfg.lgt_all); }
            cmd = 0x37;
        },
        (3, 2) => {
            let v = cfg.cruise_cfg ^ (1 << row);
            cfg.cruise_cfg = v;
            unsafe { core::ptr::write_volatile(0x2000_1F1A as *mut u8, v); }
            save_nvm(cfg);
        }
        (4, 0) => { cfg.model_slot = row.min(3); write_stock_model_slot(cfg.model_slot); }
        (4, 1) | (8, 2) => cfg.reset_defaults(),
        (7, _) => {
            unsafe { core::ptr::write_volatile(GST_CAL_MID, core::ptr::read_volatile(DMA_TH_RAW)); }
            cmd = 0x32;
        }
        (5, 0) => if row == 0 {
            cfg.rf_on ^= 1;
        } else {
            unsafe {
                let pg = 0x2000_06AD as *mut u8;
                let f0 = 0x2000_05F0 as *mut u16;
                let dc = 0x2000_0DCF as *mut u8;
                let (op, of) = (core::ptr::read_volatile(pg), core::ptr::read_volatile(f0));
                core::ptr::write_volatile(dc, 0);
                core::ptr::write_volatile(pg, 7);
                core::ptr::write_volatile(f0, 0);
                core::mem::transmute::<usize, unsafe extern "C" fn(u32)>(0x0800_36F5)(1);
                core::mem::transmute::<usize, unsafe extern "C" fn()>(0x0800_6B1D)();
                core::ptr::write_volatile(f0, of);
                core::ptr::write_volatile(pg, op);
                core::ptr::write_volatile(dc, 4);
            }
        },
        (5, 1) => if row == 0 { cfg.fs_mode ^= 1; } else if row == 2 {
            unsafe {
                let p = STOCK_CFG_F4;
                core::ptr::write_volatile(p, (core::ptr::read_volatile(p) & !(7 << 20)) | (((cfg.fs_mode & 7) as u32) << 20));
            }
            cmd = 0x34;
        },
        (8, 0) => unsafe {
            let p = (&mut cfg.beep as *mut u8).add((row - 3) as usize);
            *p ^= 1;
            if row == 3 { beep_enable(*p as u32); }
        },
        (8, 1) => if row == 1 {
            cfg.usb_sim ^= 1;
            save_nvm(cfg);
        },
        _ => {}
    }
    if cmd != 0 { rf_cmd(cmd); }
}
