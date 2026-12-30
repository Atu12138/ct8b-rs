//! HotRC CT-8B complete modern UI rewritten in no_std Rust (thumbv6m-none-eabi).
//! All 12 views (01..20) implemented in Rust; stock RF/ADC/DMA/failsafe untouched.
#![no_std]

mod assets;
mod gfx;
mod hw;
mod pages;
mod settings;

use core::panic::PanicInfo;
use assets::*;
use gfx::*;
use hw::*;
use pages::*;
use settings::*;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[derive(Copy, Clone, PartialEq, Eq)]
#[repr(u8)]
enum Page {
    Home1 = 0,
    Home2 = 1,
    Menu3x3 = 2,
    Sub = 3,
}

const KEY_UP:    u8 = 1 << 0;
const KEY_DOWN:  u8 = 1 << 1;
const KEY_RIGHT: u8 = 1 << 2;
const KEY_LEFT:  u8 = 1 << 3;
const KEY_H5:    u8 = 1 << 4;
const KEY_H6:    u8 = 1 << 5;

const UI_MAGIC: u8 = 0xA5;

#[repr(C)]
struct UiState {
    inited: u8,     // MUST stay at offset 0 (0x20001EA0)
    page: Page,
    prev_keys: u8,
    key_cd: u8,
    menu_sel: u8,   // 0..8
    sub_id: u8,     // 0..8
    sub_tab: u8,    // 0..2
    sub_row: u8,    // 0..5
    sub_focus: u8,  // 0=Tab, 1=Row, 2=Edit locked
    lr_hold: u8,    // hold-repeat counter for LEFT/RIGHT in Edit mode
    last_lock: u8,
    toast_shown: bool,
    tick: u8,
    h6_hold: u8,
    last_ch: [u16; 8],
    rx_min: u16,
    rx_max: u16,
    hist: [u8; 16],
    hist_init: bool,
}

impl UiState {
    const fn new() -> Self {
        Self {
            inited: 0,
            page: Page::Home1,
            prev_keys: 0x3F,
            key_cd: 30,
            menu_sel: 0,
            sub_id: 0,
            sub_tab: 0,
            sub_row: 0,
            sub_focus: 0,
            lr_hold: 0,
            last_lock: 0xFF,
            toast_shown: false,
            tick: 0,
            h6_hold: 0,
            last_ch: [0xFFFF; 8],
            rx_min: 0xFFFF,
            rx_max: 0,
            hist: [0; 16],
            hist_init: false,
        }
    }

    fn reset_boot(&mut self) {
        self.inited = UI_MAGIC;
        self.page = Page::Home1;
        self.prev_keys = 0x3F;
        self.key_cd = 30;
        self.menu_sel = 0;
        self.sub_id = 0;
        self.sub_tab = 0;
        self.sub_row = 0;
        self.sub_focus = 0;
        self.lr_hold = 0;
        self.h6_hold = 0;
        self.invalidate();
    }

    fn invalidate(&mut self) {
        let mut i = 0;
        while i < 16 {
            if i < 8 { self.last_ch[i] = 0xFFFF; }
            self.hist[i] = 0;
            i += 1;
        }
        self.last_lock = 0xFF;
        self.toast_shown = false;
        self.tick = 0;
        self.rx_min = 0xFFFF;
        self.rx_max = 0;
        self.hist_init = false;
    }
}

static mut UI: UiState = UiState::new();

#[inline(never)]
fn ensure_boot_init(st: &mut UiState, cfg: &mut Config) {
    unsafe {
        let cold = core::ptr::read_volatile(GST_MAGIC_PTR) != GST_MAGIC_VAL;
        if cold || st.inited != UI_MAGIC {
            if cold {
                gst_init();
                core::ptr::write_volatile(GST_TOAST_REQ, 0);
            }
            core::ptr::write_volatile(GST_CAL_MID, 0);
            core::ptr::write_volatile(0x2000_1F1C as *mut u32, 0);
            st.reset_boot();
            cfg.model_slot = read_stock_model_slot();
            cfg.reset_defaults();
            let nv = load_nvm_word();
            cfg.cruise_cfg = (nv & 0x0F) as u8;
            cfg.right_key = (((nv >> 4) & 0x0F) as u8).min(9);
            cfg.usb_sim = ((nv >> 8) & 1) as u8;
            core::ptr::write_volatile(0x2000_1F1A as *mut u8, cfg.cruise_cfg);
        }
    }
}

#[inline(always)]
fn read_keys_mask() -> u8 {
    let mut m = 0u8;
    let c = unsafe { core::ptr::read_volatile(GPIOC_IDR) };
    let f = unsafe { core::ptr::read_volatile(GPIOF_IDR) };
    if (c & KEY_UP_MASK) == 0    { m |= KEY_UP; }
    if (c & KEY_DOWN_MASK) == 0  { m |= KEY_DOWN; }
    if (c & KEY_RIGHT_MASK) == 0 { m |= KEY_RIGHT; }
    if (f & KEY_LEFT_MASK) == 0  { m |= KEY_LEFT; }
    if (f & KEY_H5_MASK) == 0    { m |= KEY_H5; }
    if (f & KEY_H6_MASK) == 0    { m |= KEY_H6; }
    m
}

// ---------------------------------------------------------------------------
// Shared Topbar & Components
// ---------------------------------------------------------------------------
fn draw_shared_header(cfg: &Config) {
    fill_rect(0, 0, 128, 160, C_BG);
    fill_rect(0, 2, 128, 17, C_TOPBAR);
    fill_rect(0, 17, 128, 18, C_BORDER);
    draw_rbox(4, 3, 27, 16, C_CYAN_BG, C_CYAN);
    draw_f8_str(8, 6, &[b'M', b'-', b'1' + cfg.model_slot.min(3), 0], C_CYAN, C_CYAN_BG);
}

fn draw_topbar_lock(locked: u8) {
    if locked == 0 {
        fill_rect(42, 2, 86, 17, C_TOPBAR);
    } else {
        draw_rbox(44, 3, 84, 16, C_AMBER_BG, C_AMBER);
        draw_f10_str(48, 5, &STR_LOCK, C_AMBER, C_AMBER_BG);
    }
}

fn draw_topbar_status() {
    tx_batt_filt();
    let pct = tx_batt_pct().min(100);
    let bar_col = if pct > 30 { C_GREEN } else if pct > 10 { C_AMBER } else { C_RED };
    let w = ((pct * 164) >> 7).min(128) as i32;
    fill_rect(0, 0, 128, 2, C_BORDER);
    fill_rect(0, 0, w, 2, bar_col);

    let sig = read_sig_pct();
    let lit = if sig == 0 { 0u32 } else { udivmod(sig as u32 + 24, 25).0.min(4) };
    let scol = match lit { 0 => C_SLATE, 1 => C_RED, 2 => C_AMBER, _ => C_GREEN };
    let mut buf = [0u8; 4];
    fmt_pct2(sig, &mut buf);
    draw_f8_str(90, 6, &buf, scol, C_TOPBAR);
    for i in 0..4u32 {
        let x1 = 109 + (i as i32) * 4;
        let y1 = 12 - (i as i32) * 2;
        fill_rect(x1, y1, x1 + 2, 15, if i < lit { scol } else { C_BORDER });
    }
}

fn draw_bidir_ch(val_us: u16, y_card: i32, bar_col: u16, num_col: u16, card_bg: u16) {
    let mut buf = [0u8; 5];
    fmt_u4(val_us, &mut buf);
    draw_f10_str(95, y_card + 2, &buf, num_col, card_bg);

    let off = (val_us.saturating_sub(1000)).min(1000) as u32;
    let cx = (6 + ((off * 119) >> 10) as i32).min(122);
    let y = y_card + 15;
    let (sx, ex) = if cx < 62 { (cx, 65) } else if cx > 66 { (63, cx) } else { (62, 66) };
    fill_rect(6, y, 122, y + 5, C_BORDER);
    fill_rect(sx, y, ex, y + 5, bar_col);
}

fn draw_ch2_lock_card(locked: u8) {
    draw_topbar_lock(locked);
    if locked == 0 {
        draw_rbox(4, 135, 124, 158, C_CARD, C_BORDER);
        draw_f10_str(10, 137, unsafe { STR_CH2.get_unchecked(4..) }, C_WHITE, C_CARD);
    } else {
        draw_rbox(4, 135, 124, 158, C_AMBER_OV, C_AMBER);
        draw_f10_str(10, 137, unsafe { STR_CH2_LOCK.get_unchecked(4..) }, C_AMBER, C_AMBER_OV);
    }
}

#[inline(never)]
pub fn calc_rx_batt(mv: u16, cfg_cells: u8) -> (u16, u8) {
    if mv == 0 { return (0, 0); }
    let c: u32 = if cfg_cells != 0 { (cfg_cells & 3) as u32 + 1 }
        else if mv > 13000 { 4 } else if mv > 9000 { 3 } else { 2 };
    let cmv = udivmod(mv as u32, c).0;
    let pct = if cmv > 3300 { (((cmv - 3300) * 114) >> 10).min(100) as u8 } else { 0 };
    (cmv as u16, pct)
}

fn draw_polyline(st: &mut UiState, mv: u16) {
    let sp = st.rx_max.saturating_sub(st.rx_min);
    let h = if mv == 0 || sp == 0 {
        0u8
    } else {
        (udivmod(mv.saturating_sub(st.rx_min) as u32 * 26, sp.max(100) as u32).0 as u8).min(26)
    };
    if !st.hist_init {
        let mut i = 0;
        while i < 16 { unsafe { *st.hist.get_unchecked_mut(i) = h; } i += 1; }
        st.hist_init = true;
    } else {
        let mut i = 0;
        while i < 15 { st.hist[i] = st.hist[i + 1]; i += 1; }
        st.hist[15] = h;
    }
    fill_rect(8, 55, 120, 86, C_CARD);
    for seg in 0..15usize {
        let y0 = 83 - st.hist[seg] as i32;
        let y1 = 83 - st.hist[seg + 1] as i32;
        let dy = y1 - y0;
        let x0 = 10 + (seg as i32) * 7;
        for px in 0..7i32 {
            let y = y0 + ((px * dy) >> 3);
            fill_rect(x0 + px, y, x0 + px + 1, y + 2, C_CYAN);
        }
    }
}

fn draw_aux_row(idx: usize, val_us: u16) {
    let y_top = 36 + (idx as i32) * 20;
    let mut buf = [0u8; 5];
    fmt_u4(val_us, &mut buf);
    draw_f10_str(97, y_top + 1, &buf, C_WHITE, C_CARD);

    let off = (val_us.saturating_sub(1000)).min(1000) as u32;
    let w = (((off * 115) >> 10) as i32).min(112);
    fill_rect(8, y_top + 12, 120, y_top + 16, C_BORDER);
    fill_rect(8, y_top + 12, 8 + w, y_top + 16, C_CYAN);
}

fn draw_menu_tile(idx: usize, selected: bool) {
    let safe = if idx < 9 { idx } else { 0 };
    let (row_u, col_u) = udivmod(safe as u32, 3);
    let x1 = 4 + (col_u as i32) * 41;
    let y1 = 32 + (row_u as i32) * 43;
    let bg = if selected { C_CYAN_BG } else { C_CARD };
    draw_rbox(x1, y1, x1 + 38, y1 + 40, bg, if selected { C_CYAN } else { C_BORDER });
    let tile = unsafe { MENU_TILES.get_unchecked(safe) };
    draw_icon12(x1 + 13, y1 + 7, safe, tile.color, bg);
    draw_f10_str(x1 + 8, y1 + 24, &tile.label, C_WHITE, bg);
}

// ---------------------------------------------------------------------------
// Full Page Renderers
// ---------------------------------------------------------------------------
fn render_current_page(st: &mut UiState, cfg: &Config) {
    draw_shared_header(cfg);
    unsafe { core::ptr::write_volatile(GST_TOAST_REQ, 0); }
    st.invalidate();

    match st.page {
        Page::Home1 => {
            draw_rbox(4, 20, 124, 104, C_CARD, C_BORDER);
            draw_f10_str(10, 23, &STR_VOLT, C_SLATE, C_CARD);
            draw_f10_str(8, 90, &STR_LO, C_SLATE, C_CARD);
            draw_f10_str(66, 90, &STR_HI, C_SLATE, C_CARD);
            draw_rbox(4, 108, 124, 131, C_CARD, C_BORDER);
            draw_f10_str(10, 110, unsafe { STR_CH1.get_unchecked(4..) }, C_WHITE, C_CARD);
            if cfg.gyro_on != 0 {
                draw_icon12(58, 109, 3, C_CYAN, C_CARD);
            }
        }
        Page::Home2 => {
            draw_f8_str(8, 23, b"CH3-CH8\0", C_CYAN, C_BG);
            for i in 0..6usize {
                let y = 36 + (i as i32) * 20;
                draw_rbox(4, y, 124, y + 18, C_CARD, C_BORDER);
                let lbl = [b'C', b'H', b'3' + i as u8, 0];
                draw_f10_str(8, y + 1, &lbl, C_WHITE, C_CARD);
            }
        }
        Page::Menu3x3 => {
            draw_f10_str(6, 20, &STR_MENU, C_WHITE, C_BG);
            let sel = (st.menu_sel as usize).min(8);
            st.menu_sel = sel as u8;
            let mut i = 0usize;
            while i < 9 { draw_menu_tile(i, i == sel); i += 1; }
            draw_topbar_status();
            return;
        }
        Page::Sub => {
            draw_subpage(st.sub_id, st.sub_tab, st.sub_row, st.sub_focus, cfg);
            draw_topbar_status();
            return;
        }
    }
    tick_page(st, cfg);
}

fn tick_page(st: &mut UiState, cfg: &Config) {
    // Cruise control feedback: 2 beeps + CC badge on engage, 1 beep + clear on release
    let locked = unsafe { core::ptr::read_volatile(GST_LOCK_PTR) };
    unsafe {
        let cr_on = (core::ptr::read_volatile(0x2000_1F1C as *const u16) != 0) as u8;
        let lp = 0x2000_1F22 as *mut u8;
        if cr_on != core::ptr::read_volatile(lp) {
            core::ptr::write_volatile(lp, cr_on);
            beep_play(14, 70, 60, if cr_on != 0 { 2 } else { 1 }, 1);
            if st.page == Page::Home1 && locked == 0 {
                draw_f8_str(58, 138, if cr_on != 0 { b"CC\0" } else { b"  \0" }, C_GREEN, C_CARD);
            }
        }
    }
    if st.page != Page::Home1 && locked != st.last_lock {
        st.last_lock = locked;
        draw_topbar_lock(locked);
    }
    st.tick = st.tick.wrapping_add(1);
    let slow = (st.tick & 0x0F) == 0;
    match st.page {
        Page::Menu3x3 => {}
        Page::Sub => {
            if (st.tick & 0x03) == 0 {
                if (st.sub_id == 3) || (st.sub_id == 5 && st.sub_tab == 0) {
                    draw_anim_if_changed(st.sub_id, st.sub_tab, st.sub_row, cfg, &mut st.last_ch[0]);
                } else if st.sub_id == 7 && st.sub_focus == 4 {
                    draw_calib_anim(false, unsafe { &mut *(st.last_ch.as_mut_ptr() as *mut [u16; 6]) });
                }
            }
        }
        Page::Home2 => {
            for i in 0..6usize {
                let v = read_ch_us(i + 2);
                let slot = unsafe { st.last_ch.get_unchecked_mut(i + 2) };
                if v != *slot {
                    *slot = v;
                    draw_aux_row(i, v);
                }
            }
        }
        Page::Home1 => {
            let req = unsafe { core::ptr::read_volatile(GST_TOAST_REQ) };
            if req != 0 {
                unsafe { core::ptr::write_volatile(GST_TOAST_REQ, 0); }
                st.toast_shown = true;
                draw_rbox(16, 56, 112, 84, C_AMBER_BG, C_AMBER);
                draw_f10_str(26, 65, &STR_TOAST, C_AMBER, C_AMBER_BG);
                return;
            }
            if st.toast_shown {
                let raw = unsafe { core::ptr::read_volatile(DMA_TH_RAW) } as i32;
                let mid = unsafe { core::ptr::read_volatile(GST_CAL_MID) } as i32;
                if (raw - mid).abs() > 120 { return; }
                st.toast_shown = false;
                let mv = read_rx_mv();
                draw_polyline(st, mv);
            }

            if locked != st.last_lock {
                st.last_lock = locked;
                draw_ch2_lock_card(locked);
                st.last_ch[1] = 0xFFFF;
            }
            let ch1 = read_ch_us(0);
            if ch1 != st.last_ch[0] {
                st.last_ch[0] = ch1;
                draw_bidir_ch(ch1, 108, C_CYAN, C_WHITE, C_CARD);
            }
            let ch2 = read_ch_us(1);
            if ch2 != st.last_ch[1] {
                st.last_ch[1] = ch2;
                if locked == 0 {
                    draw_bidir_ch(ch2, 135, C_CYAN, C_WHITE, C_CARD);
                } else {
                    draw_bidir_ch(ch2, 135, C_AMBER, C_AMBER, C_AMBER_OV);
                }
            }

            if !slow {
                return;
            }
            draw_topbar_status();
            let mv = read_rx_mv();
            let (_, batt_pct) = calc_rx_batt(mv, cfg.batt_cells);
            let mut pbuf = [0u8; 5];
            fmt_pct3(batt_pct, &mut pbuf);
            draw_f10_str(96, 23, &pbuf, C_CYAN, C_CARD);

            let mut vbuf = [0u8; 6];
            fmt_mv(mv, &mut vbuf);
            draw_f10_2x(10, 34, &vbuf, C_WHITE, C_CARD);

            if mv == 0 {
                st.rx_max = 0;
            } else {
                if mv < st.rx_min { st.rx_min = mv; }
                if mv > st.rx_max { st.rx_max = mv; }
            }
            draw_polyline(st, mv);

            let min_show = if st.rx_max == 0 { 0 } else { st.rx_min };
            fmt_mv(min_show, &mut vbuf);
            draw_f10_str(32, 90, &vbuf, C_AMBER, C_CARD);
            fmt_mv(st.rx_max, &mut vbuf);
            draw_f10_str(90, 90, &vbuf, C_GREEN, C_CARD);
            return;
        }
    }
    if slow {
        draw_topbar_status();
    }
}

// ---------------------------------------------------------------------------
// Exported Firmware Entry Points (called by Path A & Path B hooks)
// ---------------------------------------------------------------------------
#[no_mangle]
#[link_section = ".text.ui_full"]
pub extern "C" fn ui_full() {
    let st = unsafe { &mut *(&raw mut UI) };
    let cfg = unsafe { &mut *(&raw mut CFG) };
    ensure_boot_init(st, cfg);
    render_current_page(st, cfg);
}

#[inline(never)]
fn enter_sub(st: &mut UiState, cfg: &Config, id: u8) {
    st.sub_id = id.min(8);
    st.sub_tab = 0;
    st.sub_row = if st.sub_id == 4 { cfg.model_slot.min(3) } else { 0 };
    st.sub_focus = 1;
    st.lr_hold = 0;
    st.page = Page::Sub;
}

#[no_mangle]
#[link_section = ".text.ui_tick"]
pub extern "C" fn ui_tick() {
    let st = unsafe { &mut *(&raw mut UI) };
    let cfg = unsafe { &mut *(&raw mut CFG) };
    ensure_boot_init(st, cfg);
    if cfg.usb_sim != 0 {
        send_usb_sim_frame();
    }

    if st.key_cd > 0 {
        st.key_cd -= 1;
    } else {
        let cur = read_keys_mask();
        let edge = cur & !st.prev_keys;
        st.prev_keys = cur;

        if matches!(st.page, Page::Home1 | Page::Home2) {
            if (cur & KEY_H6) != 0 {
                st.h6_hold = st.h6_hold.saturating_add(1);
                if st.h6_hold >= 40 {
                    st.h6_hold = 0;
                    st.page = Page::Menu3x3;
                    st.key_cd = 25;
                    render_current_page(st, cfg);
                    return;
                }
            } else {
                st.h6_hold = 0;
            }
        } else {
            st.h6_hold = 0;
        }

        // Hold-repeat acceleration for ALL 4 D-pad keys when locked in Edit mode (RIGHT/UP=+, LEFT/DOWN=-)
        const DEC_KEYS: u8 = KEY_LEFT | KEY_DOWN;
        const INC_KEYS: u8 = KEY_RIGHT | KEY_UP;
        const ADJ_KEYS: u8 = DEC_KEYS | INC_KEYS;
        if st.page == Page::Sub && st.sub_focus >= 2 && st.sub_id != 7 && (cur & ADJ_KEYS) != 0 {
            let dir: i8 = if (cur & INC_KEYS) != 0 { 1 } else { -1 };
            let is_edge = (edge & ADJ_KEYS) != 0;
            if is_edge {
                st.lr_hold = 0;
            } else {
                st.lr_hold = st.lr_hold.saturating_add(1);
            }
            if is_edge || (st.lr_hold >= 8 && (st.lr_hold >= 22 || (st.lr_hold & 0x01) == 0)) {
                adjust_value(st.sub_id, st.sub_tab, st.sub_row, dir, !is_edge && st.lr_hold >= 22, st.sub_focus, cfg);
                draw_subpage(st.sub_id, st.sub_tab, st.sub_row, st.sub_focus, cfg);
                return;
            }
        } else {
            st.lr_hold = 0;
        }

        if edge != 0 {
            let mut full = false;
            match st.page {
                Page::Home1 | Page::Home2 => {
                    if (edge & KEY_RIGHT) != 0 {
                        if cfg.right_key == 0 { st.page = Page::Menu3x3; }
                        else { enter_sub(st, cfg, cfg.right_key - 1); }
                        st.key_cd = 20;
                        full = true;
                    } else if (edge & (KEY_UP | KEY_DOWN)) != 0 {
                        st.page = if st.page == Page::Home1 { Page::Home2 } else { Page::Home1 };
                        st.key_cd = 20;
                        full = true;
                    }
                }
                Page::Menu3x3 => {
                    if (edge & KEY_H5) != 0 {
                        st.page = Page::Home1;
                        st.key_cd = 20;
                        full = true;
                    } else if (edge & KEY_H6) != 0 {
                        enter_sub(st, cfg, st.menu_sel);
                        st.key_cd = 20;
                        full = true;
                    } else {
                        let old = (st.menu_sel as usize).min(8);
                        let new = if (edge & (KEY_RIGHT | KEY_LEFT)) != 0 {
                            wrap_u8(old as u8, if (edge & KEY_RIGHT) != 0 { 1 } else { -1 }, 9) as usize
                        } else if (edge & KEY_UP) != 0 {
                            if old >= 3 { old - 3 } else { old + 6 }
                        } else if (edge & KEY_DOWN) != 0 {
                            if old < 6 { old + 3 } else { old - 6 }
                        } else {
                            old
                        };
                        if new != old {
                            st.menu_sel = new as u8;
                            st.key_cd = 12;
                            draw_menu_tile(old, false);
                            draw_menu_tile(new, true);
                            return;
                        }
                    }
                }
                Page::Sub => {
                    let mut redraw = false;
                    let tc = tab_count(st.sub_id);
                    let rc = row_count(st.sub_id, st.sub_tab);
                    let is_slot = st.sub_id == 4 && st.sub_tab == 0;
                    if st.sub_focus >= 2 && st.sub_id != 7 {
                        if (edge & (KEY_H5 | KEY_H6)) != 0 {
                            st.sub_focus = if (edge & KEY_H6) != 0 && st.sub_focus == 2 && st.sub_id == 0 && st.sub_tab == 1 { 3 } else { 1 };
                            st.lr_hold = 0;
                            st.key_cd = 14;
                            redraw = true;
                        }
                    } else if st.sub_focus == 0 && (edge & (KEY_LEFT | KEY_RIGHT)) != 0 && tc > 1 {
                        st.sub_tab = wrap_u8(st.sub_tab, if (edge & KEY_RIGHT) != 0 { 1 } else { -1 }, tc);
                        st.sub_row = 0;
                        st.key_cd = 14;
                        full = true;
                    } else if st.sub_focus == 0 {
                        if (edge & KEY_H5) != 0 {
                            st.page = Page::Menu3x3;
                            st.key_cd = 18;
                            full = true;
                        } else if (edge & (KEY_DOWN | KEY_UP | KEY_H6)) != 0 {
                            st.sub_focus = 1;
                            st.sub_row = if (edge & KEY_UP) != 0 { rc - 1 } else { 0 };
                            st.key_cd = 14;
                            redraw = true;
                        }
                    } else if (edge & KEY_H5) != 0 {
                        if tc > 1 {
                            st.sub_focus = 0;
                            st.key_cd = 14;
                            redraw = true;
                        } else {
                            st.page = Page::Menu3x3;
                            st.key_cd = 18;
                            full = true;
                        }
                    } else if (edge & 0x0F) != 0 {
                        let r = st.sub_row;
                        if is_slot {
                            st.sub_row = (r & 3) ^ (if (edge & (KEY_LEFT | KEY_RIGHT)) != 0 { 1 } else { 2 });
                        } else if st.sub_id == 3 && st.sub_tab == 0 {
                            if (edge & KEY_UP) != 0 {
                                if r < 2 { st.sub_focus = 0; } else { st.sub_row = r - 2; }
                            } else if (edge & KEY_DOWN) != 0 {
                                st.sub_row = if r < 2 { r + 2 } else if r < 4 { 4 } else { 0 };
                            } else if r < 4 {
                                st.sub_row = r ^ 1;
                            }
                        } else if (edge & (KEY_UP | KEY_LEFT)) != 0 {
                            if r == 0 && tc > 1 { st.sub_focus = 0; }
                            else { st.sub_row = wrap_u8(r, -1, rc); }
                        } else {
                            st.sub_row = wrap_u8(r, 1, rc);
                        }
                        st.key_cd = 10;
                        redraw = true;
                    } else if (edge & KEY_H6) != 0 {
                        if row_is_editable(st.sub_id, st.sub_tab, st.sub_row) {
                            st.sub_focus = 2;
                            st.lr_hold = 0;
                        } else {
                            toggle_row(st.sub_id, st.sub_tab, st.sub_row, cfg);
                            if is_slot {
                                st.key_cd = 14;
                                full = true;
                            } else if st.sub_id == 7 {
                                st.sub_focus = if st.sub_focus == 1 {
                                    let mut k = 2;
                                    while k < 6 { st.last_ch[k] = 1500; k += 1; }
                                    4
                                } else if st.sub_focus == 4 { 5 } else { 1 };
                                draw_subpage(7, 0, 0, st.sub_focus, cfg);
                                st.key_cd = 20;
                                return;
                            }
                        }
                        if !full {
                            st.key_cd = 14;
                            redraw = true;
                        }
                    }
                    if redraw {
                        draw_subpage(st.sub_id, st.sub_tab, st.sub_row, st.sub_focus, cfg);
                        return;
                    }
                }
            }
            if full {
                render_current_page(st, cfg);
                return;
            }
        }
    }

    tick_page(st, cfg);
}
