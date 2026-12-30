# -*- coding: utf-8 -*-
"""
Pixel-accurate 128x160 RGB565 renderer for HotRC CT-8B Rust UI (ct8b-rs).
Parses real font & icon bitmaps directly from src/assets.rs and outputs
2x nearest-neighbor PNG showcase strips (zero external dependencies).
"""
import os
import re
import struct
import zlib
from pathlib import Path

ROOT = Path(r"F:\ct8b-rs")
OUT_DIR = ROOT / "docs" / "screenshots"
OUT_DIR.mkdir(parents=True, exist_ok=True)

# Exact RGB565 palette from src/hw.rs
C_BG       = 0x0000
C_TOPBAR   = 0x0841
C_CARD     = 0x1083
C_BORDER   = 0x2126
C_CYAN_BG  = 0x09A8
C_AMBER_BG = 0x41C0
C_AMBER_OV = 0x31A3
C_AMBER    = 0xFDE4
C_CYAN     = 0x35FF
C_GREEN    = 0x262B
C_RED      = 0xEA28
C_PURPLE   = 0xA51F
C_WHITE    = 0xFFFF
C_SLATE    = 0x8C71


def rgb565_to_rgb888(c):
    r = ((c >> 11) & 0x1F) * 255 // 31
    g = ((c >> 5) & 0x3F) * 255 // 63
    b = (c & 0x1F) * 255 // 31
    return (r, g, b)


# Parse arrays & strings directly from src/assets.rs
ASSETS_TXT = (ROOT / "src" / "assets.rs").read_text(encoding="utf-8")


def parse_array(name):
    m = re.search(rf"pub (?:static|const) {name}:\s*\[u(?:8|16);\s*\d+\]\s*=\s*\[(.*?)\];", ASSETS_TXT, re.S)
    assert m, f"Missing {name} in assets.rs"
    return [int(x, 0) for x in re.findall(r"0x[0-9A-Fa-f]+|\d+", m.group(1))]


ASCII8  = parse_array("ASCII8")
ASCII10 = parse_array("ASCII10")
CN10    = parse_array("CN10")
ICONS12 = parse_array("ICONS12")

STR = {}
for m in re.finditer(r"pub static (STR_[A-Z0-9_]+):\s*\[u8;\s*\d+\]\s*=\s*\[(.*?)\];", ASSETS_TXT, re.S):
    STR[m.group(1)] = bytes(int(x, 0) for x in re.findall(r"0x[0-9A-Fa-f]+|\d+", m.group(2)))

MENU_TILES = []
for m in re.finditer(r"MenuTile\s*\{\s*color:\s*(0x[0-9A-Fa-f]+),\s*label:\s*\[(.*?)\]\s*\}", ASSETS_TXT):
    col = int(m.group(1), 16)
    lbl = bytes(int(x, 0) for x in re.findall(r"0x[0-9A-Fa-f]+|\d+", m.group(2)))
    MENU_TILES.append((col, lbl))


class LCD:
    def __init__(self):
        self.w = 128
        self.h = 160
        self.fb = [0] * (128 * 160)

    def px(self, x, y, c):
        if 0 <= x < 128 and 0 <= y < 160:
            self.fb[y * 128 + x] = c

    def fill_rect(self, x1, y1, x2, y2, c):
        x1, x2 = max(0, x1), min(128, x2)
        y1, y2 = max(0, y1), min(160, y2)
        for y in range(y1, y2):
            row = y * 128
            for x in range(x1, x2):
                self.fb[row + x] = c

    def draw_rbox(self, x1, y1, x2, y2, fill, border):
        self.fill_rect(x1 + 2, y1 + 1, x2 - 2, y2 - 1, fill)
        self.fill_rect(x1 + 1, y1 + 2, x2 - 1, y2 - 2, fill)
        self.fill_rect(x1 + 2, y1,     x2 - 2, y1 + 1, border)
        self.fill_rect(x1 + 2, y2 - 1, x2 - 2, y2,     border)
        self.fill_rect(x1,     y1 + 2, x1 + 1, y2 - 2, border)
        self.fill_rect(x2 - 1, y1 + 2, x2,     y2 - 2, border)
        self.fill_rect(x1 + 1, y1 + 1, x1 + 2, y1 + 2, border)
        self.fill_rect(x2 - 2, y1 + 1, x2 - 1, y1 + 2, border)
        self.fill_rect(x1 + 1, y2 - 2, x1 + 2, y2 - 1, border)
        self.fill_rect(x2 - 2, y2 - 2, x2 - 1, y2 - 1, border)

    def str_w(self, s):
        w = 0
        for b in s:
            if b == 0:
                break
            w += 11 if b >= 0x80 else 6
        return w

    def draw_f10(self, x, y, s, fg, bg):
        for b in s:
            if b == 0:
                break
            if b >= 0x80:
                idx = b - 0x80
                base = idx * 10 if idx * 10 + 10 <= len(CN10) else 0
                for r in range(10):
                    bits = CN10[base + r]
                    for c in range(11):
                        self.px(x + c, y + r, fg if (bits & (0x8000 >> c)) else bg)
                x += 11
            else:
                ch = (b - 0x20) if 0x20 <= b <= 0x5F else 0
                base = ch * 10
                for r in range(10):
                    bits = ASCII10[base + r]
                    for c in range(6):
                        self.px(x + c, y + r, fg if (bits & (0x80 >> c)) else bg)
                x += 6

    def draw_f10_2x(self, x, y, s, fg, bg):
        for b in s:
            if b == 0:
                break
            ch = (b - 0x20) if 0x20 <= b <= 0x5F else 0
            base = ch * 10
            for r in range(10):
                bits = ASCII10[base + r]
                for c in range(6):
                    col = fg if (bits & (0x80 >> c)) else bg
                    self.fill_rect(x + c * 2, y + r * 2, x + c * 2 + 2, y + r * 2 + 2, col)
            x += 12

    def draw_f8(self, x, y, s, fg, bg):
        for b in s:
            if b == 0:
                break
            ch = (b - 0x20) if 0x20 <= b <= 0x5A else 0
            base = ch * 8
            for r in range(8):
                bits = ASCII8[base + r]
                for c in range(5):
                    self.px(x + c, y + r, fg if (bits & (0x80 >> c)) else bg)
            x += 5

    def draw_icon12(self, x, y, idx, fg, bg):
        base = idx * 12
        for r in range(12):
            bits = ICONS12[base + r]
            for c in range(12):
                self.px(x + c, y + r, fg if (bits & (0x8000 >> c)) else bg)

    def draw_header(self, slot=0, tx_pct=84, sig=96, locked=False):
        self.fill_rect(0, 0, 128, 160, C_BG)
        self.fill_rect(0, 2, 128, 17, C_TOPBAR)
        self.fill_rect(0, 17, 128, 18, C_BORDER)
        self.draw_rbox(4, 3, 27, 16, C_CYAN_BG, C_CYAN)
        self.draw_f8(8, 6, f"M-{slot+1}\0".encode(), C_CYAN, C_CYAN_BG)
        # Top 2px TX battery bar
        w = min(128, (tx_pct * 164) >> 7)
        self.fill_rect(0, 0, 128, 2, C_BORDER)
        self.fill_rect(0, 0, w, 2, C_GREEN if tx_pct > 30 else C_AMBER)
        # Signal
        lit = min(4, (sig + 24) // 25) if sig > 0 else 0
        scol = C_GREEN if lit >= 3 else (C_AMBER if lit == 2 else C_SLATE)
        self.draw_f8(90, 6, f"{sig:2d}%\0".encode(), scol, C_TOPBAR)
        for i in range(4):
            x1 = 109 + i * 4
            y1 = 12 - i * 2
            self.fill_rect(x1, y1, x1 + 2, 15, scol if i < lit else C_BORDER)
        if locked:
            self.draw_rbox(44, 3, 84, 16, C_AMBER_BG, C_AMBER)
            self.draw_f10(48, 5, STR["STR_LOCK"], C_AMBER, C_AMBER_BG)

    def draw_tabs(self, tabs, active, focused=False):
        w = 38 if len(tabs) >= 3 else 58
        for i, lbl in enumerate(tabs):
            x1 = 4 + i * (w + 3)
            on = (i == active)
            bg = C_CYAN_BG if (on and focused) else C_CARD
            fg = C_SLATE if not on else (C_WHITE if focused else C_CYAN)
            self.draw_rbox(x1, 33, x1 + w, 46, bg, C_CYAN if on else C_BORDER)
            self.draw_f10(x1 + max(2, (w - self.str_w(lbl)) >> 1), 35, lbl, fg, bg)

    def draw_kv_box(self, x1, y1, x2, h, state, lbl, val, val_col):
        if state == 3:
            bg, bd, vc = C_CARD, C_GREEN, C_GREEN
        elif state == 2:
            bg, bd, vc = C_AMBER_OV, C_AMBER, C_AMBER
        elif state == 1:
            bg, bd, vc = C_CYAN_BG, C_CYAN, val_col
        else:
            bg, bd, vc = C_CARD, C_BORDER, val_col
        self.draw_rbox(x1, y1, x2, y1 + h, bg, bd)
        ty = y1 + ((h - 10) >> 1)
        self.draw_f10(x1 + 4, ty, lbl, C_WHITE, bg)
        vx = max(x1 + 24, x2 - 4 - self.str_w(val))
        self.draw_f10(vx, ty, val, vc, bg)

    def draw_kv_row(self, row, y0, state, lbl, val, val_col, h=16):
        self.draw_kv_box(4, y0 + row * (h + 2), 124, h, state, lbl, val, val_col)

    def draw_sw_row(self, row, y0, state, lbl, on, h=16):
        self.draw_kv_row(row, y0, state, lbl, STR["STR_ON"] if on else STR["STR_OFF"], C_GREEN if on else C_SLATE, h=h)

    def draw_bidir_ch(self, val_us, y_card, bar_col, num_col, card_bg):
        self.draw_f10(95, y_card + 2, f"{val_us:4d}\0".encode(), num_col, card_bg)
        off = max(0, min(1000, val_us - 1000))
        cx = min(122, 6 + ((off * 119) >> 10))
        y = y_card + 15
        sx, ex = (cx, 65) if cx < 62 else ((63, cx) if cx > 66 else (62, 66))
        self.fill_rect(6, y, 122, y + 5, C_BORDER)
        self.fill_rect(sx, y, ex, y + 5, bar_col)

    def draw_row_bar(self, y, is_trim, vl, vr, st):
        MID = 60
        self.fill_rect(32, y, 88, y + 3, C_BORDER)
        if is_trim:
            dx = (vl * 72) >> 7
            a, b = (MID + dx, MID + 1) if dx < 0 else (MID, MID + dx + 1)
            self.fill_rect(a, y, b, y + 3, C_AMBER if st == 2 else C_CYAN)
        else:
            self.fill_rect(MID, y, MID + ((vr * 36) >> 7), y + 3, C_GREEN if st == 3 else C_CYAN)
            self.fill_rect(MID - ((vl * 36) >> 7), y, MID, y + 3, C_AMBER if st == 2 else C_CYAN)


# ---- Page Builders ----
def mk_home1(locked=False, cc=True):
    d = LCD()
    d.draw_header(slot=0, tx_pct=84, sig=96, locked=locked)
    d.draw_rbox(4, 20, 124, 104, C_CARD, C_BORDER)
    d.draw_f10(10, 23, STR["STR_VOLT"], C_SLATE, C_CARD)
    d.draw_f10(96, 23, b" 82%\0", C_CYAN, C_CARD)
    d.draw_f10_2x(10, 34, b"7.92V\0", C_WHITE, C_CARD)
    # Waveform
    hist = [16, 17, 15, 19, 21, 18, 12, 14, 20, 22, 19, 15, 17, 21, 20, 18]
    for seg in range(15):
        y0, y1 = 83 - hist[seg], 83 - hist[seg + 1]
        dy, x0 = y1 - y0, 10 + seg * 7
        for px in range(7):
            y = y0 + ((px * dy) >> 3)
            d.fill_rect(x0 + px, y, x0 + px + 1, y + 2, C_CYAN)
    d.draw_f10(8, 90, STR["STR_LO"], C_SLATE, C_CARD)
    d.draw_f10(32, 90, b"7.84V\0", C_AMBER, C_CARD)
    d.draw_f10(66, 90, STR["STR_HI"], C_SLATE, C_CARD)
    d.draw_f10(90, 90, b"7.98V\0", C_GREEN, C_CARD)
    # CH1
    d.draw_rbox(4, 108, 124, 131, C_CARD, C_BORDER)
    d.draw_f10(10, 110, STR["STR_CH1"][4:], C_WHITE, C_CARD)
    d.draw_icon12(58, 109, 3, C_CYAN, C_CARD)
    d.draw_bidir_ch(1620, 108, C_CYAN, C_WHITE, C_CARD)
    # CH2
    if not locked:
        d.draw_rbox(4, 135, 124, 158, C_CARD, C_BORDER)
        d.draw_f10(10, 137, STR["STR_CH2"][4:], C_WHITE, C_CARD)
        if cc:
            d.draw_f8(58, 138, b"CC\0", C_GREEN, C_CARD)
        d.draw_bidir_ch(1720, 135, C_CYAN, C_WHITE, C_CARD)
    else:
        d.draw_rbox(4, 135, 124, 158, C_AMBER_OV, C_AMBER)
        d.draw_f10(10, 137, STR["STR_CH2_LOCK"][4:], C_AMBER, C_AMBER_OV)
        d.draw_bidir_ch(1500, 135, C_AMBER, C_AMBER, C_AMBER_OV)
    return d


def mk_home2():
    d = LCD()
    d.draw_header(slot=0, tx_pct=84, sig=96)
    d.draw_f8(8, 23, b"CH3-CH8\0", C_CYAN, C_BG)
    vals = [1000, 2000, 1500, 1500, 1780, 1240]
    for i, v in enumerate(vals):
        y = 36 + i * 20
        d.draw_rbox(4, y, 124, y + 18, C_CARD, C_BORDER)
        d.draw_f10(8, y + 1, f"CH{3+i}\0".encode(), C_WHITE, C_CARD)
        d.draw_f10(97, y + 1, f"{v:4d}\0".encode(), C_WHITE, C_CARD)
        w = min(112, ((v - 1000) * 115) >> 10)
        d.fill_rect(8, y + 12, 120, y + 16, C_BORDER)
        d.fill_rect(8, y + 12, 8 + w, y + 16, C_CYAN)
    return d


def mk_menu():
    d = LCD()
    d.draw_header(slot=0, tx_pct=84, sig=96)
    d.draw_f10(6, 20, STR["STR_MENU"], C_WHITE, C_BG)
    sel = 3
    for i in range(9):
        r, c = divmod(i, 3)
        x1, y1 = 4 + c * 41, 32 + r * 43
        bg = C_CYAN_BG if i == sel else C_CARD
        d.draw_rbox(x1, y1, x1 + 38, y1 + 40, bg, C_CYAN if i == sel else C_BORDER)
        col, lbl = MENU_TILES[i]
        d.draw_icon12(x1 + 13, y1 + 7, i, col, bg)
        d.draw_f10(x1 + 8, y1 + 24, lbl, C_WHITE, bg)
    return d


def mk_sub_hdr(sub):
    d = LCD()
    d.draw_header(slot=0, tx_pct=84, sig=96)
    d.draw_f10(6, 20, MENU_TILES[sub][1], C_WHITE, C_BG)
    return d


def mk_ch_rev():
    d = mk_sub_hdr(0)
    d.draw_tabs([STR["STR_T_REV"], STR["STR_T_EPA"], STR["STR_T_TRIM"]], 0)
    revs = [False, True, False, False, False, False]
    for i, rv in enumerate(revs):
        d.draw_kv_row(i, 49, 1 if i == 1 else 0, f"CH{i+1}\0".encode(),
                      STR["STR_REV"] if rv else STR["STR_NORM"], C_AMBER if rv else C_GREEN)
    return d


def mk_ch_epa():
    d = mk_sub_hdr(0)
    d.draw_tabs([STR["STR_T_REV"], STR["STR_T_EPA"], STR["STR_T_TRIM"]], 1)
    vals = [(95, 95), (80, 100), (100, 100), (100, 100), (70, 70), (100, 100)]
    for i, (vl, vr) in enumerate(vals):
        st = 3 if i == 1 else (2 if i == 0 else 0)
        d.draw_kv_row(i, 49, st, f"CH{i+1}\0".encode(), f"{vr if st==3 else vl:3d}%\0".encode(), C_CYAN)
        d.draw_row_bar(49 + i * 18 + 6, False, vl, vr, st)
    return d


def mk_ch_trim():
    d = mk_sub_hdr(0)
    d.draw_tabs([STR["STR_T_REV"], STR["STR_T_EPA"], STR["STR_T_TRIM"]], 2)
    vals = [12, -8, 0, 5, 0, -15]
    for i, v in enumerate(vals):
        st = 2 if i == 0 else 0
        s = f"+{v:2d}\0" if v > 0 else (f"-{-v:2d}\0" if v < 0 else "  0\0")
        d.draw_kv_row(i, 49, st, f"CH{i+1}\0".encode(), s.encode(), C_WHITE)
        d.draw_row_bar(49 + i * 18 + 6, True, v, 0, st)
    return d


def mk_map(tab):
    d = mk_sub_hdr(1)
    d.draw_tabs([STR["STR_T_MAP"], STR["STR_T_DEF"]], tab)
    sws = [b"SWA\0", b"SWB\0", b"H5\0", b"H6\0", b"VRA\0", b"VRB\0"]
    modes = [STR["STR_M_MOM"], STR["STR_M_2"], STR["STR_M_2"], STR["STR_M_3"], b"CH\0", b"CH\0"]
    for i in range(6):
        if tab == 0:
            d.draw_kv_row(i, 49, 1 if i == 0 else 0, f"CH{3+i}\0".encode(), sws[i], C_CYAN)
        else:
            d.draw_kv_row(i, 49, 1 if i == 1 else 0, sws[i], modes[i], C_CYAN)
    return d


def mk_mix(tab):
    d = mk_sub_hdr(2)
    d.draw_tabs([STR["STR_T_MIX"], STR["STR_T_SRV"]], tab)
    if tab == 0:
        d.draw_kv_row(0, 52, 1, STR["STR_T_MIX"], STR["STR_MIX_TK"], C_CYAN)
        d.draw_kv_row(1, 56, 0, b"CH-A\0", b"CH1\0", C_WHITE)
        d.draw_kv_row(2, 56, 0, b"CH-B\0", b"CH2\0", C_WHITE)
    else:
        d.draw_kv_row(0, 52, 2, STR["STR_SRV_FRQ"], b" 125\0", C_CYAN)
        d.draw_kv_row(1, 52, 0, STR["STR_SRV_ANG"], b"180\0", C_CYAN)
    return d


def mk_smart_gyro():
    d = mk_sub_hdr(3)
    d.draw_tabs([STR["STR_T_GYR"], STR["STR_T_LGT"], STR["STR_T_CC"]], 0)
    # Gyro vertical car preview
    d.draw_rbox(4, 48, 124, 88, C_CARD, C_BORDER)
    d.draw_rbox(21, 55, 39, 81, C_BG, C_CYAN)
    d.fill_rect(24, 61, 36, 67, C_CYAN_BG)
    for x in (18, 39):
        d.fill_rect(x, 72, x + 3, 79, C_SLATE)
        d.fill_rect(x + 2, 57, x + 5, 62, C_CYAN)
    d.fill_rect(46, 60, 48, 76, C_CYAN)
    d.draw_f10(58, 53, STR["STR_T_GYR"], C_WHITE, C_CARD)
    d.draw_f10(94, 53, b" 35%\0", C_CYAN, C_CARD)
    d.draw_f8(56, 71, b"R >>\0", C_AMBER, C_CARD)
    d.draw_kv_box(4, 92, 62, 20, 1, STR["STR_T_GYR"], STR["STR_ON"], C_GREEN)
    d.draw_kv_box(66, 92, 124, 20, 0, STR["STR_G_GAIN"], b" 35%\0", C_CYAN)
    d.draw_kv_box(4, 114, 62, 20, 0, STR["STR_G_DIR"], STR["STR_NORM"], C_GREEN)
    d.draw_kv_box(66, 114, 124, 20, 0, STR["STR_G_PRI"], b"100%\0", C_CYAN)
    d.draw_kv_box(4, 136, 124, 20, 0, STR["STR_G_SHK"], b"  0%\0", C_CYAN)
    return d


def mk_smart_lgt():
    d = mk_sub_hdr(3)
    d.draw_tabs([STR["STR_T_GYR"], STR["STR_T_LGT"], STR["STR_T_CC"]], 1)
    d.draw_rbox(4, 48, 124, 79, C_CARD, C_BORDER)
    d.fill_rect(42, 56, 86, 71, C_BG)
    for i in range(2):
        d.fill_rect(88, 57 + i * 9, 94, 61 + i * 9, C_WHITE)
        hy = 56 + i * 13
        d.fill_rect(37, hy, 40, hy + 2, C_AMBER)
        d.fill_rect(85, hy, 88, hy + 2, C_AMBER)
    for k in range(4):
        d.fill_rect(60, 57 + k * 3, 65, 59 + k * 3, C_CYAN)
    d.draw_sw_row(0, 82, 1, STR["STR_L_ALL"], True, h=13)
    d.draw_kv_row(1, 82, 0, STR["STR_L_HD"], b"CH3\0", C_CYAN, h=13)
    d.draw_kv_row(2, 82, 0, STR["STR_L_HZ"], b"CH4\0", C_CYAN, h=13)
    d.draw_kv_row(3, 82, 0, STR["STR_L_ST"], b"CH5\0", C_CYAN, h=13)
    d.draw_kv_row(4, 82, 0, STR["STR_L_PT"], b"ABAB\0", C_AMBER, h=13)
    return d


def mk_smart_cc():
    d = mk_sub_hdr(3)
    d.draw_tabs([STR["STR_T_GYR"], STR["STR_T_LGT"], STR["STR_T_CC"]], 2)
    d.draw_rbox(4, 49, 124, 81, C_CARD, C_GREEN)
    d.draw_f10(12, 53, STR["STR_ON"], C_GREEN, C_CARD)
    d.fill_rect(12, 66, 116, 72, C_BORDER)
    d.fill_rect(64, 66, 96, 72, C_GREEN)
    d.draw_sw_row(0, 84, 1, STR["STR_T_CC"], True)
    d.draw_sw_row(1, 84, 0, b"EQ\0", True)
    d.draw_sw_row(2, 84, 0, b"BRK\0", True)
    d.draw_sw_row(3, 84, 0, STR["STR_REV"], False)
    return d


def mk_model():
    d = mk_sub_hdr(4)
    d.draw_tabs([STR["STR_T_SLOT"], STR["STR_T_RST"]], 0)
    for i in range(4):
        x1, y1 = 4 + (i & 1) * 62, 56 + (i >> 1) * 44
        if i == 0:
            bg, bd, tc = C_CYAN_BG, C_CYAN, C_CYAN
        elif i == 1:
            bg, bd, tc = C_AMBER_OV, C_AMBER, C_AMBER
        else:
            bg, bd, tc = C_CARD, C_BORDER, C_WHITE
        d.draw_rbox(x1, y1, x1 + 58, y1 + 38, bg, bd)
        d.draw_f10_2x(x1 + 11, y1 + 9, f"M-{i+1}\0".encode(), tc, bg)
    return d


def mk_rf():
    d = mk_sub_hdr(5)
    d.draw_tabs([STR["STR_T_PAIR"], STR["STR_T_FS"]], 0)
    d.draw_rbox(4, 49, 124, 84, C_CARD, C_BORDER)
    d.fill_rect(30, 69, 34, 73, C_GREEN)
    for r in range(3):
        w, y = 6 + r * 6, 64 - r * 4
        d.fill_rect(32 - w, y, 32 + w, y + 2, C_GREEN if r == 0 else C_CYAN)
    d.draw_f10(56, 61, STR["STR_ON"], C_GREEN, C_CARD)
    d.draw_sw_row(0, 90, 0, STR["STR_RF_SW"], True)
    d.draw_kv_row(1, 90, 1, STR["STR_RF_PAIR"], b"H6\0", C_CYAN)
    return d


def mk_batt():
    d = mk_sub_hdr(6)
    d.draw_rbox(4, 33, 124, 71, C_CARD, C_BORDER)
    d.draw_f10_2x(8, 38, b"7.92V\0", C_WHITE, C_CARD)
    d.draw_f8(10, 60, b"3.96V\0", C_SLATE, C_CARD)
    d.draw_f10(86, 40, b"2S\0", C_CYAN, C_CARD)
    d.draw_kv_row(0, 75, 1, STR["STR_B_CELL"], b"2S\0", C_CYAN)
    d.draw_kv_row(0, 94, 0, STR["STR_B_ALM"], b" 7.0V\0", C_AMBER, h=24)
    d.fill_rect(9, 113, 119, 116, C_BORDER)
    d.fill_rect(9, 113, 9 + 20, 116, C_AMBER)
    d.draw_kv_row(0, 121, 0, STR["STR_B_CAL"], b" +0\0", C_WHITE, h=24)
    d.fill_rect(9, 140, 119, 143, C_BORDER)
    d.fill_rect(64, 140, 66, 143, C_CYAN)
    return d


def mk_calib():
    d = mk_sub_hdr(7)
    for i, (v, mn, mx, col) in enumerate([(1500, 1020, 1980, C_CYAN), (1500, 1030, 1970, C_GREEN)]):
        y = 36 + i * 36
        d.draw_rbox(4, y, 124, y + 32, C_CARD, C_BORDER)
        d.draw_f8(12, y + 6, f"CH{i+1}\0".encode(), C_SLATE, C_CARD)
        d.draw_f8(96, y + 6, f"{v:4d}\0".encode(), C_WHITE, C_CARD)
        d.fill_rect(12, y + 19, 116, y + 24, C_BORDER)
        x1 = max(15, min(113, 64 + ((mn - 1500) >> 3)))
        x2 = max(15, min(113, 64 + ((mx - 1500) >> 3)))
        d.fill_rect(x1, y + 16, x1 + 2, y + 27, C_AMBER)
        d.fill_rect(x2, y + 16, x2 + 2, y + 27, C_AMBER)
        d.fill_rect(61, y + 18, 67, y + 25, col)
    d.draw_rbox(10, 112, 118, 136, C_CYAN_BG, C_CYAN)
    d.draw_f10(42, 119, b"2/3\0", C_CYAN, C_CYAN_BG)
    return d


def mk_sys(tab):
    d = mk_sub_hdr(8)
    d.draw_tabs([STR["STR_T_SYS"], b"KEY\0", STR["STR_T_ABT"]], tab)
    if tab == 0:
        d.draw_kv_row(0, 49, 1, STR["STR_S_BL"], b" 70%\0", C_CYAN)
        d.draw_kv_row(1, 49, 0, STR["STR_S_SLP"], b" 10%\0", C_CYAN)
        d.draw_kv_row(2, 49, 0, STR["STR_S_TM"], b"30S\0", C_CYAN)
        d.draw_sw_row(3, 49, 0, STR["STR_S_BEEP"], True)
        d.draw_sw_row(4, 49, 0, STR["STR_S_APO"], True)
        d.draw_sw_row(5, 49, 0, STR["STR_S_LOCK"], False)
    elif tab == 1:
        d.draw_kv_row(0, 56, 0, b"KEY\0", MENU_TILES[3][1], C_AMBER)
        d.draw_sw_row(1, 56, 1, b"USB\0", True)
    else:
        d.draw_kv_row(0, 50, 0, STR["STR_AB_DEV"], b"CT-8B\0", C_WHITE)
        d.draw_kv_row(1, 50, 0, STR["STR_AB_FW"], b"V1.18\0", C_CYAN)
        d.draw_rbox(10, 114, 118, 136, C_CARD, C_RED)
        d.draw_f10(42, 120, STR["STR_AB_RST"], C_RED, C_CARD)
    return d


# ---- Zero-dependency PNG Writer + Multi-screen Strip Composer ----
def write_png(path, width, height, rgb_bytes):
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    raw = bytearray()
    stride = width * 3
    for y in range(height):
        raw.append(0)
        raw.extend(rgb_bytes[y * stride : (y + 1) * stride])
    png = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )
    Path(path).write_bytes(png)


def save_strip(filename, screens, scale=2):
    pad = 12
    bezel = 4
    sw = 128 * scale + bezel * 2
    sh = 160 * scale + bezel * 2
    W = pad + len(screens) * (sw + pad)
    H = pad * 2 + sh
    bg = (13, 17, 23)        # GitHub dark canvas #0D1117
    bz = (48, 54, 61)        # Subtle bezel #30363D
    buf = bytearray(bytes(bg) * (W * H))

    def set_px(x, y, col):
        idx = (y * W + x) * 3
        buf[idx] = col[0]
        buf[idx + 1] = col[1]
        buf[idx + 2] = col[2]

    for si, scr in enumerate(screens):
        ox = pad + si * (sw + pad)
        oy = pad
        # Bezel
        for y in range(oy, oy + sh):
            for x in range(ox, ox + sw):
                if x < ox + bezel or x >= ox + sw - bezel or y < oy + bezel or y >= oy + sh - bezel:
                    set_px(x, y, bz)
        # Upscaled 128x160 nearest-neighbor pixels
        for y in range(160):
            row = y * 128
            for x in range(128):
                col = rgb565_to_rgb888(scr.fb[row + x])
                px0 = ox + bezel + x * scale
                py0 = oy + bezel + y * scale
                for dy in range(scale):
                    for dx in range(scale):
                        set_px(px0 + dx, py0 + dy, col)

    out = OUT_DIR / filename
    write_png(out, W, H, buf)
    print(f"Wrote {out} ({W}x{H})")


if __name__ == "__main__":
    save_strip("01_home_and_menu.png", [mk_home1(False, True), mk_home1(True, False), mk_home2(), mk_menu()])
    save_strip("02_ch_tune.png", [mk_ch_rev(), mk_ch_epa(), mk_ch_trim()])
    save_strip("03_map_and_mix.png", [mk_map(0), mk_map(1), mk_mix(0), mk_mix(1)])
    save_strip("04_smart.png", [mk_smart_gyro(), mk_smart_lgt(), mk_smart_cc()])
    save_strip("05_model_rf_batt_calib.png", [mk_model(), mk_rf(), mk_batt(), mk_calib()])
    save_strip("06_system_key_about.png", [mk_sys(0), mk_sys(1), mk_sys(2)])
