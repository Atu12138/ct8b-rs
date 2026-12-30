//! Stock CT-8B firmware API & hardware MMIO addresses (verified by disassembly).
#![allow(dead_code)]

// ---------------------------------------------------------------------------
// Stock Firmware Function Pointers
// ---------------------------------------------------------------------------
pub type FnFillRect = unsafe extern "C" fn(x1: u32, y1: u32, x2: u32, y2: u32, color: u32);
pub type FnSetWin   = unsafe extern "C" fn(x1: u32, y1: u32, x2: u32, y2: u32);
pub type FnWrPixel  = unsafe extern "C" fn(color16: u32);
pub type FnDrawText = unsafe extern "C" fn(
    x: u32, y: u32, s: *const u8, fg: u32, bg: u32, size: u32, mode: u32,
);
pub type FnGetTxMv  = unsafe extern "C" fn() -> u32;
pub type FnTxFilt   = unsafe extern "C" fn();
pub type FnTxPct    = unsafe extern "C" fn() -> u32;
pub type FnGstInit  = unsafe extern "C" fn();
pub type FnRfCmd    = unsafe extern "C" fn(cmd: u32);
pub type FnBeepPlay = unsafe extern "C" fn(note: u32, on_ms: u32, off_ms: u32, count: u32, prio: u32);
pub type FnBeepEn   = unsafe extern "C" fn(en: u32);

// Thumb function addresses (bit 0 = 1)
pub const FN_FILL_RECT: usize = 0x0800_55DC | 1;
pub const FN_SET_WIN:   usize = 0x0800_541C | 1;
pub const FN_WR_PIXEL:  usize = 0x0800_6028 | 1;
pub const FN_DRAW_TEXT: usize = 0x0800_49B0 | 1;
pub const FN_GET_TX_MV:  usize = 0x0800_3610 | 1; // real TX battery mV (from filtered 0x20000D44+0x12)
pub const FN_TX_FILT:    usize = 0x0800_3658 | 1; // stock IIR update for TX batt ADC
pub const FN_TX_PCT:     usize = 0x0800_4AFA | 1; // stock 11-point TX Li-ion % curve (0..100)
pub const FN_GST_INIT:  usize = 0x0801_6F1C | 1;
pub const FN_RF_CMD:    usize = 0x0800_6CA8 | 1;
pub const FN_BEEP_PLAY: usize = 0x0800_3684 | 1;
pub const FN_BEEP_EN:   usize = 0x0800_36F4 | 1;
pub const FN_FLASH_ER:  usize = 0x0800_46C4 | 1; // stock flash_erase_page(addr)
pub const FN_FLASH_WR:  usize = 0x0800_47D6 | 1; // stock flash_write(dst, src, len)
pub const FN_UDIVMOD:   usize = 0x0800_2530 | 1;

/// Dedicated unused 1KB Flash page near top of 128KB Flash (app ends at 0x080182E0).
pub const CRUISE_NVM_ADDR:  u32 = 0x0801_F800;
pub const CRUISE_NVM_MAGIC: u32 = 0xC5A5_0000;

// ---------------------------------------------------------------------------
// Hardware & Telemetry Addresses
// ---------------------------------------------------------------------------
pub const GPIOC_IDR: *const u32 = 0x4800_0810 as *const u32;
pub const GPIOF_IDR: *const u32 = 0x4800_1410 as *const u32;

pub const KEY_UP_MASK:    u32 = 1 << 13; // PC13 (active-low)
pub const KEY_DOWN_MASK:  u32 = 1 << 14; // PC14 (active-low)
pub const KEY_RIGHT_MASK: u32 = 1 << 15; // PC15 (active-low)
pub const KEY_LEFT_MASK:  u32 = 1 << 0;  // PF0  (active-low)
pub const KEY_H5_MASK:    u32 = 1 << 6;  // PF6  (active-low)
pub const KEY_H6_MASK:    u32 = 1 << 7;  // PF7  (active-low)

/// Stock UI state struct (g_ui)
pub const GUI_INITED:  *mut u8 = (0x2000_0690 + 0x15) as *mut u8;
pub const GUI_PAGE_ID: *mut u8 = (0x2000_0690 + 0x1D) as *mut u8;

/// Calibrated RF channel outputs: ((word << 8) >> 20) + 400 => 1000..2000 us
pub const RF_CH_WORDS: *const u32 = 0x2000_0DEC as *const u32;
/// Untouched hardware DMA throttle (for anti-runaway unlock check)
pub const DMA_TH_RAW: *const u16 = 0x2000_0D48 as *const u16;
/// RX telemetry raw mV & trim offset
pub const RX_MV_RAW:  *const u16 = 0x2000_0DBC as *const u16;
pub const RX_MV_TRIM: *mut i16   = 0x2000_05E4 as *mut i16;
/// Stock model/RF param struct (0x200005B8)
pub const STOCK_CH_WORDS: *mut u16 = 0x2000_05B8 as *mut u16; // bit 14 = CH reverse
pub const STOCK_GYRO_G:   *mut u8  = 0x2000_05D8 as *mut u8;  // gyro gain
pub const STOCK_LGT_BYTE: *mut u8  = 0x2000_05D9 as *mut u8;  // light byte (rf_cmd 0x37)
pub const STOCK_CFG_EC:   *mut u32 = 0x2000_05EC as *mut u32; // freq[16:10], ang[18:17], gyro[26]
pub const STOCK_CFG_F0:   *mut u32 = 0x2000_05F0 as *mut u32; // gyro_dir[7]
pub const STOCK_CFG_F4:   *mut u32 = 0x2000_05F4 as *mut u32; // fs_mode[22:20]
/// Stock persistent model slot byte (low nibble 0..3 => M-1..M-4).
pub const STOCK_MODEL_BYTE: *mut u8 = (0x2000_0608 + 0x14) as *mut u8;

/// Signal percentage (0..100)
pub const SIG_PCT:    *const u8  = 0x2000_0DC0 as *const u8;

/// Shared lock & safety state (0x20001E80, owned with TIM16 ADC hook)
pub const GST_MAGIC_VAL:  u32 = 0x5A5A_A5A5;
pub const GST_MAGIC_PTR:  *const u32 = 0x2000_1E80 as *const u32;
pub const GST_LOCK_PTR:   *const u8  = 0x2000_1E8E as *const u8;
pub const GST_CAL_MID:    *mut u16   = 0x2000_1F14 as *mut u16;
pub const GST_TOAST_REQ:  *mut u8    = 0x2000_1E9A as *mut u8;

// ---------------------------------------------------------------------------
// RGB565 Modern Dark Theme Palette
// ---------------------------------------------------------------------------
pub const C_BG:       u16 = 0x0000;
pub const C_TOPBAR:   u16 = 0x0841;
pub const C_CARD:     u16 = 0x1083;
pub const C_BORDER:   u16 = 0x2126;
pub const C_CYAN_BG:  u16 = 0x09A8;
pub const C_AMBER_BG: u16 = 0x41C0;
pub const C_AMBER_OV: u16 = 0x31A3;
pub const C_AMBER:    u16 = 0xFDE4;
pub const C_CYAN:     u16 = 0x35FF;
pub const C_GREEN:    u16 = 0x262B;
pub const C_RED:      u16 = 0xEA28;
pub const C_PURPLE:   u16 = 0xA51F;
pub const C_WHITE:    u16 = 0xFFFF;
pub const C_SLATE:    u16 = 0x8C71;

// ---------------------------------------------------------------------------
// Safe-ish inline wrappers
// ---------------------------------------------------------------------------
#[inline(never)]
pub fn fill_rect(x1: i32, y1: i32, x2: i32, y2: i32, color: u16) {
    unsafe {
        let f: FnFillRect = core::mem::transmute(FN_FILL_RECT);
        f(x1 as u32, y1 as u32, x2 as u32, y2 as u32, color as u32);
    }
}

#[inline(always)]
pub fn set_win(x1: i32, y1: i32, x2: i32, y2: i32) {
    unsafe {
        let f: FnSetWin = core::mem::transmute(FN_SET_WIN);
        f(x1 as u32, y1 as u32, x2 as u32, y2 as u32);
    }
}

#[inline(always)]
pub fn wr_pixel(color: u16) {
    unsafe {
        let f: FnWrPixel = core::mem::transmute(FN_WR_PIXEL);
        f(color as u32);
    }
}

#[inline(always)]
pub fn draw_text_16(x: i32, y: i32, s: *const u8, fg: u16, bg: u16) {
    unsafe {
        let f: FnDrawText = core::mem::transmute(FN_DRAW_TEXT);
        f(x as u32, y as u32, s, fg as u32, bg as u32, 16, 0);
    }
}

#[inline(always)]
pub fn get_tx_mv() -> u32 {
    unsafe {
        let f: FnGetTxMv = core::mem::transmute(FN_GET_TX_MV);
        f()
    }
}

#[inline(always)]
pub fn tx_batt_filt() {
    unsafe {
        let f: FnTxFilt = core::mem::transmute(FN_TX_FILT);
        f();
    }
}

#[inline(always)]
pub fn tx_batt_pct() -> u32 {
    unsafe {
        let f: FnTxPct = core::mem::transmute(FN_TX_PCT);
        f()
    }
}

/// Calls stock __aeabi_uidivmod at 0x08002530 -> returns (quotient, remainder).
#[inline(always)]
pub fn udivmod(n: u32, d: u32) -> (u32, u32) {
    let q: u32;
    let r: u32;
    unsafe {
        core::arch::asm!(
            "blx {f}",
            f = in(reg) FN_UDIVMOD,
            inout("r0") n => q,
            inout("r1") d => r,
            clobber_abi("C"),
        );
    }
    (q, r)
}

#[inline(always)]
pub fn rf_cmd(cmd: u32) {
    unsafe {
        let f: FnRfCmd = core::mem::transmute(FN_RF_CMD);
        f(cmd);
    }
}

#[inline(always)]
pub fn beep_play(note: u32, on_ms: u32, off_ms: u32, count: u32, prio: u32) {
    unsafe {
        let f: FnBeepPlay = core::mem::transmute(FN_BEEP_PLAY);
        f(note, on_ms, off_ms, count, prio);
    }
}

#[inline(always)]
pub fn beep_enable(en: u32) {
    unsafe {
        let f: FnBeepEn = core::mem::transmute(FN_BEEP_EN);
        f(en);
    }
}

/// Sync CH1..CH6 EPA & Trim directly into stock 0x200005B8 / 0x200005D8.
#[inline(never)]
#[link_section = ".text"]
pub fn sync_ch(i: usize, c: &crate::settings::Config) {
    unsafe {
        let base = STOCK_CH_WORDS as *mut u8;
        let sp = STOCK_CH_WORDS.add(i);
        let w = ((core::ptr::read_volatile(sp) >> 14) << 14)
            | (*c.ch_epa_r.get_unchecked(i) as u16)
            | ((*c.ch_epa.get_unchecked(i) as u16) << 7);
        core::ptr::write_volatile(sp, w);
        core::ptr::write_volatile(base.add(0x20 + i) as *mut i8, *c.ch_trim.get_unchecked(i));
    }
}

/// Sync all 5 real stock Gyro bitfields (verified at 0x08006CEA..0x08006D30) and send rf_cmd(0x36).
#[inline(never)]
#[link_section = ".text"]
pub fn sync_gyro(c: &crate::settings::Config) {
    unsafe {
        let p = STOCK_CFG_EC;
        let ec = (core::ptr::read_volatile(p) & !0x07F8_0000)
            | ((c.gyro_on as u32) << 26) | ((c.gyro_pri as u32) << 19);
        core::ptr::write_volatile(p, ec);
        let f0 = (core::ptr::read_volatile(p.add(1)) & !0x7FFF)
            | (c.gyro_gain as u32) | ((c.gyro_dir as u32) << 7) | ((c.gyro_shk as u32) << 8);
        core::ptr::write_volatile(p.add(1), f0);
    }
    rf_cmd(0x36);
}

#[inline(always)]
pub fn load_nvm_word() -> u16 {
    let w = unsafe { core::ptr::read_volatile(CRUISE_NVM_ADDR as *const u32) };
    if (w & 0xFFFF_0000) == CRUISE_NVM_MAGIC { (w & 0xFFFF) as u16 } else { 0x0006 }
}

#[inline(never)]
#[link_section = ".text"]
pub fn save_nvm(c: &crate::settings::Config) {
    let w: u32 = CRUISE_NVM_MAGIC
        | ((c.cruise_cfg & 0x0F) as u32)
        | (((c.right_key & 0x0F) as u32) << 4)
        | (((c.usb_sim & 1) as u32) << 8);
    unsafe {
        core::ptr::write_volatile(0x2000_1F1C as *mut u32, 0);
        core::arch::asm!("cpsid i", options(nomem, nostack));
        core::mem::transmute::<usize, unsafe extern "C" fn(u32)>(FN_FLASH_ER)(CRUISE_NVM_ADDR);
        core::mem::transmute::<usize, unsafe extern "C" fn(u32, *const u32, u32)>(FN_FLASH_WR)(CRUISE_NVM_ADDR, &w, 4);
        core::arch::asm!("cpsie i", options(nomem, nostack));
    }
}

#[inline(always)]
unsafe fn usart1_putc(b: u8) {
    core::mem::transmute::<usize, unsafe extern "C" fn(u32) -> u32>(0x0800_964D)(b as u32);
}

/// Send 19-byte CH1..CH8 simulator frame over USART1 (Type-C COM) at 115200 bps:
/// [0xAA, 0x55, ch1_lo, ch1_hi, ..., ch8_lo, ch8_hi, xor_sum]
#[inline(never)]
#[link_section = ".menu_extra"]
pub fn send_usb_sim_frame() {
    unsafe {
        let brr = core::ptr::read_volatile(0x4001_380C as *const u32) & 0xFFFF;
        if brr < 100 {
            let cr1 = core::ptr::read_volatile(0x4001_3800 as *const u32);
            core::ptr::write_volatile(0x4001_3800 as *mut u32, cr1 & !1);
            core::ptr::write_volatile(0x4001_380C as *mut u32, brr * 17 + (brr >> 1));
            core::ptr::write_volatile(0x4001_3800 as *mut u32, cr1 | 1);
        }
        usart1_putc(0xAA);
        usart1_putc(0x55);
        let mut x = 0u8;
        let mut i = 0usize;
        while i < 8 {
            let v = read_ch_us(i);
            let lo = v as u8;
            let hi = (v >> 8) as u8;
            usart1_putc(lo);
            usart1_putc(hi);
            x ^= lo ^ hi;
            i += 1;
        }
        usart1_putc(x);
    }
}

#[inline(always)]
pub fn gst_init() {
    unsafe {
        let f: FnGstInit = core::mem::transmute(FN_GST_INIT);
        f();
    }
}

#[inline(always)]
pub fn read_ch_us(ch_idx: usize) -> u16 {
    let w = unsafe { core::ptr::read_volatile(RF_CH_WORDS.add(ch_idx)) };
    (((w << 8) >> 20) + 400) as u16
}

#[inline(always)]
pub fn read_rx_mv() -> u16 {
    let raw = unsafe { core::ptr::read_volatile(RX_MV_RAW) } as i32;
    let trim = unsafe { core::ptr::read_volatile(RX_MV_TRIM) } as i32;
    let mv = raw + trim * 10;
    if mv <= 3000 { 0 } else { mv as u16 }
}

#[inline(always)]
pub fn read_stock_model_slot() -> u8 {
    unsafe { (core::ptr::read_volatile(STOCK_MODEL_BYTE) & 0x0F).min(3) }
}

#[inline(always)]
pub fn write_stock_model_slot(slot: u8) {
    unsafe {
        let cur = core::ptr::read_volatile(STOCK_MODEL_BYTE);
        core::ptr::write_volatile(STOCK_MODEL_BYTE, (cur & 0xF0) | (slot & 0x03));
    }
}

#[inline(always)]
pub fn read_sig_pct() -> u8 {
    let s = unsafe { core::ptr::read_volatile(SIG_PCT) };
    if s > 99 { 99 } else { s }
}
