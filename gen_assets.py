"""Generate F:/ct8b-rs/src/assets.rs with full CN10 font set for all 12 views."""
from pathlib import Path

ARK10_PATH = Path(r"C:\Users\Atu\.gemini\antigravity\brain\ca0efa97-ddca-4fc6-85c0-ee41699bcb4d\scratch\fonts\ark-pixel-10px-monospaced-zh_hans.bdf")
FP10_PATH  = Path(r"C:\Users\Atu\.gemini\antigravity\brain\ca0efa97-ddca-4fc6-85c0-ee41699bcb4d\scratch\fonts\fusion-pixel-10px-monospaced-zh_hans.bdf")
BDF8_PATH  = Path(r"C:\Users\Atu\.gemini\antigravity\brain\ca0efa97-ddca-4fc6-85c0-ee41699bcb4d\scratch\fonts\fusion-pixel-8px-monospaced-zh_hans.bdf")
OUT_RS     = Path(r"F:\ct8b-rs\src\assets.rs")

# Dynamically collect ALL unique CN chars from STRINGS & MENU_LABELS after they're defined
CN10_CHARS = ""

def parse_bdf(path, needed_cps):
    glyphs = {}
    cur_cp = None; bbx = None; in_bm = False; bm_rows = []
    with open(path, "r", encoding="utf-8", errors="ignore") as f:
        for line in f:
            line = line.strip()
            if line.startswith("ENCODING "):
                cp = int(line.split()[1])
                cur_cp = cp if cp in needed_cps else None
                bbx = None; bm_rows = []; in_bm = False
            elif cur_cp is not None:
                if line.startswith("BBX "):
                    bbx = [int(x) for x in line.split()[1:5]]
                elif line == "BITMAP":
                    in_bm = True
                elif line == "ENDCHAR":
                    if bbx is not None:
                        glyphs[cur_cp] = (bbx, bm_rows)
                    cur_cp = None; in_bm = False
                elif in_bm:
                    bm_rows.append(line)
    return glyphs

def rasterize_bdf(bbx, bm_rows, box_w, box_h, baseline_top):
    w, h, xoff, yoff = bbx
    grid = [[0]*box_w for _ in range(box_h)]
    top_y = baseline_top - (yoff + h)
    for r_idx, hex_row in enumerate(bm_rows):
        sy = top_y + r_idx
        if 0 <= sy < box_h:
            val = int(hex_row, 16)
            nbits = len(hex_row) * 4
            for c_idx in range(w):
                bit = (val >> (nbits - 1 - c_idx)) & 1
                sx = xoff + c_idx
                if bit and 0 <= sx < box_w:
                    grid[sy][sx] = 1
    return grid

def enc_s10(text):
    out = bytearray()
    for ch in text:
        if 0x20 <= ord(ch) < 0x60: out.append(ord(ch))
        elif ch in CN10_CHARS: out.append(0x80 + CN10_CHARS.index(ch))
        else: raise ValueError(f"Unsupported char: {ch}")
    out.append(0)
    return bytes(out)

# remove old eager parsing block
pass

ICON12_ARTS = [
    ["010001000100","010001001110","111001000100","010001000100","010011100100","010001000100","010001000100","010001001110","111001000100","010001000100","010001000100","000000000000"],
    ["000000000000","000000001000","000000001100","011111111110","000000001100","000000001000","001000000000","011000000000","111111111100","011000000000","001000000000","000000000000"],
    ["000000000000","110000001110","001000000110","000100010010","000010100000","000001000000","000010100000","000100010010","001000000110","110000001110","000000000000","000000000000"],
    ["000001000000","000011100000","001111111000","011001001100","001011101000","011110111100","001011101000","011001001100","001111111000","000011100000","000001000000","000000000000"],
    ["000011110000","011111111110","011011110110","000100001000","000111111000","000111111000","000100001000","000111111000","011011110110","011111111110","000011110000","000000000000"],
    ["000111111000","011000000110","100000000001","000011110000","001100001100","010000000010","000001100000","000100001000","000001100000","000001100000","000000000000","000000000000"],
    ["000011110000","001111111100","001000000100","001011110100","001000000100","001011110100","001000000100","001011110100","001011110100","001000000100","001111111100","000000000000"],
    ["000111110000","001000001000","010001000100","010001000100","100001000010","111111111110","100001000010","010001000100","010000000100","001000001000","000111110000","000000000000"],
    ["000011100000","001011101000","011111111100","001100011000","111000001110","111001001110","111000001110","001100011000","011111111100","001011101000","000011100000","000000000000"],
]
icons_u16 = []
for art in ICON12_ARTS:
    for row in art:
        v = 0
        for x, c in enumerate(row):
            if c == '1': v |= (1 << (15 - x))
        icons_u16.append(v)

def fmt_bytes(bs, per_line=16):
    return "\n".join("    " + ", ".join(f"0x{b:02X}" for b in bs[i:i+per_line]) + "," for i in range(0, len(bs), per_line))

def fmt_u16s(vals, per_line=10):
    return "\n".join("    " + ", ".join(f"0x{v:04X}" for v in vals[i:i+per_line]) + "," for i in range(0, len(vals), per_line))

def gen_all():
    global CN10_CHARS
    all_text = "".join(STRINGS.values()) + "".join(lbl for lbl, _ in MENU_LABELS) + "中文"
    CN10_CHARS = "".join(dict.fromkeys(ch for ch in all_text if ord(ch) >= 0x80))
    assert len(CN10_CHARS) <= 128, f"Too many CN chars: {len(CN10_CHARS)}"
    g10_a = parse_bdf(ARK10_PATH, set(range(0x20, 0x60)))
    ascii10 = bytearray()
    for cp in range(0x20, 0x60):
        for row in rasterize_bdf(*g10_a[cp], 5, 10, 8):
            b = 0
            for x in range(5):
                if row[x]: b |= (1 << (7 - x))
            ascii10.append(b)
    g10_c = parse_bdf(FP10_PATH, {ord(c) for c in CN10_CHARS})
    missing = [c for c in CN10_CHARS if ord(c) not in g10_c]
    assert not missing, f"Missing glyphs: {missing}"
    cn10_u16 = []
    for ch in CN10_CHARS:
        for row in rasterize_bdf(*g10_c[ord(ch)], 10, 10, 8):
            v = 0
            for x in range(10):
                if row[x]: v |= (1 << (15 - x))
            cn10_u16.append(v)
    g8 = parse_bdf(BDF8_PATH, set(range(0x20, 0x5B)))
    ascii8 = bytearray()
    for cp in range(0x20, 0x5B):
        for row in rasterize_bdf(*g8[cp], 4, 8, 7):
            b = 0
            for x in range(4):
                if row[x]: b |= (1 << (7 - x))
            ascii8.append(b)
    return ascii10, cn10_u16, ascii8

STRINGS = {
    "STR_VOLT":     "回传电压",
    "STR_LO":       "最低",
    "STR_HI":       "最高",
    "STR_CH1":      "CH1 转向",
    "STR_CH2":      "CH2 油门",
    "STR_CH2_LOCK": "CH2 已锁死",
    "STR_LOCK":     "油门锁",
    "STR_TOAST":    "松开油门后解锁",
    "STR_MENU":     "全部设置",
    # Page titles & tabs
    "STR_P_CH":     "通道调校",
    "STR_T_REV":    "正反",
    "STR_T_EPA":    "行程",
    "STR_T_TRIM":   "微调",
    "STR_NORM":     "正向",
    "STR_REV":      "反向",
    "STR_P_MAP":    "按键映射",
    "STR_T_MAP":    "映射",
    "STR_T_DEF":    "定义",
    "STR_M_MOM":    "点动",
    "STR_M_2":      "两档",
    "STR_M_3":      "三档",
    "STR_P_MIX":    "混控舵机",
    "STR_T_MIX":    "混控",
    "STR_T_SRV":    "舵机",
    "STR_MIX_NO":   "无混控",
    "STR_MIX_TK":   "坦克",
    "STR_SRV_FRQ":  "频率",
    "STR_SRV_ANG":  "角度",
    "STR_P_SMT":    "智能",
    "STR_T_GYR":    "陀螺仪",
    "STR_T_LGT":    "灯光",
    "STR_T_CC":     "定速",
    "STR_ON":       "开",
    "STR_OFF":      "关",
    "STR_G_GAIN":   "力度",
    "STR_G_DIR":    "方向",
    "STR_G_PRI":    "优先",
    "STR_G_SHK":    "防抖",
    "STR_L_ALL":    "总控",
    "STR_L_HD":     "前灯",
    "STR_L_HZ":     "双闪",
    "STR_L_ST":     "爆闪",
    "STR_L_PT":     "花样",
    "STR_P_MOD":    "模型管理",
    "STR_T_SLOT":   "槽位",
    "STR_T_RST":    "复位",
    "STR_RST_DO":   "确认复位",
    "STR_P_RF":     "对码保护",
    "STR_T_PAIR":   "对码",
    "STR_T_FS":     "失控",
    "STR_RF_SW":    "射频",
    "STR_RF_PAIR":  "开始对码",
    "STR_FS_MOD":   "保护",
    "STR_FS_HOLD":  "保持",
    "STR_FS_VAL":   "油门",
    "STR_FS_SYNC":  "失控同步",
    "STR_P_BATT":   "回传电池",
    "STR_B_CELL":   "节数",
    "STR_B_AUTO":   "自动",
    "STR_B_ALM":    "低压",
    "STR_B_CAL":    "修正",
    "STR_P_CAL":    "摇杆校准",
    "STR_C_DO":     "开始校准",
    "STR_P_SYS":    "系统显示",
    "STR_T_SYS":    "系统",
    "STR_T_ABT":    "关于",
    "STR_S_BL":     "待机",
    "STR_S_SLP":    "休眠",
    "STR_S_TM":     "时间",
    "STR_S_BEEP":   "按键音",
    "STR_S_APO":    "关机",
    "STR_S_LOCK":   "锁键",
    "STR_S_LANG":   "语言",
    "STR_CN":       "中文",
    "STR_AB_DEV":   "设备",
    "STR_AB_FW":    "固件",
    "STR_AB_RST":   "恢复出厂",
}

MENU_LABELS = [
    ("通道", "0x35FF"),
    ("映射", "0x35FF"),
    ("混控", "0xA51F"),
    ("智能", "0x262B"),
    ("模型", "0x35FF"),
    ("对码", "0xFDE4"),
    ("电池", "0x262B"),
    ("校准", "0xFDE4"),
    ("系统", "0x8C71"),
]

ascii10, cn10_u16, ascii8 = gen_all()
rs = [
    "//! Auto-generated bitmap fonts, icons, and encoded UI strings for all 12 views.",
    "",
    f"pub const ASCII10: [u8; {len(ascii10)}] = [",
    fmt_bytes(ascii10),
    "];",
    "",
    f"pub const CN10: [u16; {len(cn10_u16)}] = [",
    fmt_u16s(cn10_u16),
    "];",
    "",
    f"#[link_section = \".rodata_b1\"]\npub static ASCII8: [u8; {len(ascii8)}] = [",
    fmt_bytes(ascii8),
    "];",
    "",
    f"#[link_section = \".rodata_icon\"]\npub static ICONS12: [u16; {len(icons_u16)}] = [",
    fmt_u16s(icons_u16, 12),
    "];",
    "",
]
for k, v in STRINGS.items():
    bs = enc_s10(v)
    sec = (
        "#[link_section = \".rodata_ff2\"]\n"
        if k in ("STR_VOLT","STR_LO","STR_HI","STR_CH1","STR_CH2","STR_CH2_LOCK","STR_LOCK","STR_TOAST","STR_MENU")
        else "#[link_section = \".rodata_icon\"]\n"
        if k in ("STR_P_CH","STR_T_REV","STR_T_EPA","STR_T_TRIM","STR_NORM","STR_REV","STR_ON","STR_OFF","STR_T_GYR","STR_T_LGT","STR_G_GAIN","STR_G_DIR","STR_G_PRI","STR_G_SHK","STR_L_ALL","STR_L_HD","STR_L_HZ","STR_L_ST","STR_L_PT")
        else ""
    )
    rs.append(f"{sec}pub static {k}: [u8; {len(bs)}] = [{', '.join(f'0x{b:02X}' for b in bs)}];")

rs.append("")
rs.append("pub struct MenuTile { pub color: u16, pub label: [u8; 3] }")
rs.append("#[link_section = \".rodata_icon\"]\npub static MENU_TILES: [MenuTile; 9] = [")
for lbl, col in MENU_LABELS:
    bs = enc_s10(lbl)
    rs.append(f"    MenuTile {{ color: {col}, label: [0x{bs[0]:02X}, 0x{bs[1]:02X}, 0x{bs[2]:02X}] }},")
rs.append("];")
rs.append("")

OUT_RS.write_text("\n".join(rs), encoding="utf-8")
print(f"Generated {OUT_RS}: ASCII10={len(ascii10)}B, CN10={len(cn10_u16)*2}B ({len(CN10_CHARS)} chars), ASCII8={len(ascii8)}B, ICONS12={len(icons_u16)*2}B, STRS={len(STRINGS)}")
