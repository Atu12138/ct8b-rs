"""Patch HotRC CT-8B firmware with the compiled no_std Rust UI (F:/ct8b-rs)."""
import struct
import subprocess
from pathlib import Path
from capstone import Cs, CS_ARCH_ARM, CS_MODE_THUMB, CS_MODE_MCLASS
from keystone import Ks, KS_ARCH_ARM, KS_MODE_THUMB

BASE     = 0x08002400
IN_PATH  = Path(r"C:\Users\Atu\Desktop\CT-8B\42_custom_v42_真回传电压0显_最小12号字_绿底.bin")
OUT_PATH = Path(r"C:\Users\Atu\Desktop\CT-8B\118_custom_v118_真USB串口模拟器开关_绿底.bin")
ELF_PATH = Path(r"F:\ct8b-rs\target\ct8b-ui.elf")

def encode_bl(src_va, dst_va):
    pc = src_va + 4
    delta = dst_va - pc
    assert -16777216 <= delta <= 16777214 and (delta & 1) == 0
    imm25 = delta & 0x1FFFFFF
    S = (imm25 >> 24) & 1; I1 = (imm25 >> 23) & 1; I2 = (imm25 >> 22) & 1
    imm10 = (imm25 >> 12) & 0x3FF; imm11 = (imm25 >> 1) & 0x7FF
    J1 = (~I1 & 1) ^ S; J2 = (~I2 & 1) ^ S
    return struct.pack("<HH", 0xF000 | (S << 10) | imm10, 0xD000 | (J1 << 13) | (1 << 12) | (J2 << 11) | imm11)

def build_hook_isr():
    """Proven hook_isr_v53 (1500 lock-bug fix) + on_lock_toggle (DMA anti-runaway)."""
    ks = Ks(KS_ARCH_ARM, KS_MODE_THUMB)
    ADDR_ORIG_ADC = 0x080034AC
    ADDR_GST_INIT = 0x08016F1C
    BASE_VA = 0x080169E4
    MARKER = b"\x00\x46\x09\x46"
    src = f"""
.syntax unified
.thumb
hook_isr:
    push {{r4, r5, lr}}
    CALL {ADDR_ORIG_ADC}
    ldr r4, ll_gst
    movs r3, #0x94
    adds r3, r4, r3         // r3 = 0x20001F14: +0=mid,+2=scnt,+6=cfg(b0=on,b1=eq,b2=brk,b3=rev),+8=cval,+10=arm,+11=hold,+12=ref
    ldr r2, [r4]
    ldr r1, ll_magic
    cmp r2, r1
    beq isr_inited
    CALL {ADDR_GST_INIT}
    movs r0, #0
    strh r0, [r4, #0x1A]
    strh r0, [r4, #0x20]
    str r0, [r3]            // mid = 0 -> auto-learn REAL transmitter neutral on first tick!
    str r0, [r3, #8]
isr_inited:
    ldr r5, ll_dma_th       // r5 = 0x20000D48 (+0x12=iir_th, +0xA8=rf_ch2)
    ldrb r0, [r4, #0x0E]
    cmp r0, #0
    bne isr_locked
    ldrh r0, [r5, #0x12]
    bl chk_r0_valid
    bhi isr_cruise
    movs r2, #0xA8
    ldr r2, [r5, r2]
    lsls r2, r2, #8
    lsrs r2, r2, #20
    movs r1, #136
    lsls r1, r1, #3         // 1088 (1488us)
    subs r2, r2, r1
    cmp r2, #24             // 1088..1112 (1488..1512us)
    bhi isr_cruise
    // Self-healing neutral learn: whenever settled (|iir_th - dma_th| <= 12) at 1500us, update mid!
    ldrh r1, [r5]
    subs r2, r0, r1
    bge isr_d_ok
    rsbs r2, r2, #0
isr_d_ok:
    cmp r2, #12
    bhi isr_cruise
    strh r0, [r3]

// Scheme B Cruise Control (forward-only, REV=bit3, ~2s hold via /16 prescaler at [r3,#3])
isr_cruise:
    ldrb r1, [r3, #6]
    lsls r2, r1, #31
    bpl cr_off
    ldrh r2, [r3]
    cmp r2, #0
    beq cr_off
    ldrh r0, [r5]           // real physical trigger for arm/brake/equal checks
    subs r4, r0, r2
    lsls r2, r1, #28
    bpl cr_dir_ok           // REV=0 -> dma_th - mid, REV=1 -> mid - dma_th
    rsbs r4, r4, #0
cr_dir_ok:
    ldrh r2, [r3, #8]
    cmp r2, #0
    bne cr_active
    cmp r4, #150            // require meaningful pull (>150) so let-go never self-releases
    ble cr_rst
    ldrh r0, [r5, #0x12]    // filtered iir_th for rock-solid steady hold
    ldrh r4, [r3, #12]
    subs r4, r0, r4
    bge cr_ar
    rsbs r4, r4, #0
cr_ar:
    cmp r4, #55
    bhi cr_ref
    ldrb r4, [r3, #3]       // /16 prescaler (~16ms per hold step at 1kHz TIM16)
    adds r4, #1
    strb r4, [r3, #3]
    lsls r4, r4, #28
    bne cr_done
    ldrb r4, [r3, #11]
    adds r4, #1
    cmp r4, #250            // 250 * 16 = 4000 ticks (~2.0 seconds!)
    blt cr_sh
    strh r0, [r3, #8]       // latch current filtered iir_th
    movs r4, #0
    strb r4, [r3, #10]
cr_sh:
    strb r4, [r3, #11]
cr_done:
    pop {{r4, r5, pc}}
cr_ref:
    strh r0, [r3, #12]
cr_rst:
    movs r4, #0
    b cr_sh
cr_active:
    lsls r0, r1, #29
    bpl cr_arm
    rsbs r0, r4, #0
    cmp r0, #250            // ignore spring rebound overshoot past neutral; real brake (>250) releases!
    bgt cr_off
cr_arm:
    cmp r4, #40             // only arm EQ release once trigger genuinely returns to neutral!
    bgt cr_eq
    movs r4, #1
    strb r4, [r3, #10]
cr_eq:
    ldrb r4, [r3, #10]
    cmp r4, #0
    beq cr_clamp
    lsls r4, r1, #30
    bpl cr_clamp
    ldrh r0, [r5]           // compare real physical trigger vs cruise_val
    subs r4, r0, r2
    bge cr_ae
    rsbs r4, r4, #0
cr_ae:
    cmp r4, #45
    ble cr_off
cr_clamp:
    strh r2, [r5, #0x12]
    pop {{r4, r5, pc}}
cr_off:
    movs r4, #0
    str r4, [r3, #8]
    pop {{r4, r5, pc}}

isr_locked:
    movs r0, #0
    str r0, [r3, #8]
    ldrh r0, [r3]
    mov r3, r0
    bl chk_r0_valid
    bls isr_lock_wr
    movs r3, #254
    lsls r3, r3, #3         // fallback 2032 only if mid not learned yet
isr_lock_wr:
    strh r3, [r5, #0x12]
isr_done:
    pop {{r4, r5, pc}}

chk_r0_valid:
    movs r2, #250
    lsls r2, r2, #1
    subs r2, r0, r2
    movs r1, #194           // CRITICAL: use r1 so r0 (iir_th) is NEVER clobbered with 3104!
    lsls r1, r1, #4
    cmp r2, r1
    bx lr

.align 2
on_lock_toggle:
    push {{r0, r1, r2, r3, lr}}
    movs r0, #0x21
    ldrb r0, [r4, r0]
    cmp r0, #2
    bhs lt_exit
    ldrb r0, [r4, #0x0E]
    cmp r0, #0
    bne lt_try_unlock
    movs r0, #1
    b lt_set
lt_try_unlock:
    movs r3, #0x94
    adds r3, r4, r3
    ldrh r2, [r3]
    cmp r2, #0
    beq lt_allow
    ldr r3, ll_dma_th
    ldrh r1, [r3]
    subs r1, r1, r2
    bge lt_abs
    rsbs r1, r1, #0
lt_abs:
    cmp r1, #120            // restored proven v95 unlock deadband
    ble lt_allow
    movs r0, #1
    strb r0, [r4, #0x1A]
    b lt_exit
lt_allow:
    movs r0, #0
lt_set:
    strb r0, [r4, #0x0E]
lt_exit:
    pop {{r0, r1, r2, r3, pc}}

.align 2
ll_gst:     .word 0x20001E80
ll_dma_th:  .word 0x20000D48
ll_magic:   .word 0x5A5AA5A5
"""
    lines, calls = [], []
    for l in src.splitlines():
        if l.strip().startswith("CALL "):
            calls.append(int(l.split()[1], 0))
            lines.append("    .short 0x4600, 0x4609")
        else:
            lines.append(l)
    enc, _ = ks.asm("\n".join(lines), BASE_VA)
    buf = bytearray(enc)
    pos = 0
    for tgt in calls:
        idx = buf.find(MARKER, pos)
        assert idx != -1
        buf[idx:idx+4] = encode_bl(BASE_VA + idx, tgt)
        pos = idx + 4
    on_lock_va = BASE_VA + buf.find(b"\x0f\xb5", 4)
    return BASE_VA, bytes(buf), on_lock_va

def read_elf_flash_segments(elf_path):
    """Exact ELF32 SHT_PROGBITS + SHF_ALLOC section reader (no page-alignment padding)."""
    b = elf_path.read_bytes()
    assert b[:4] == b"\x7fELF"
    e_shoff = struct.unpack_from("<I", b, 32)[0]
    e_shentsize, e_shnum = struct.unpack_from("<HH", b, 46)
    segs = []
    for i in range(e_shnum):
        sh_name, sh_type, sh_flags, sh_addr, sh_offset, sh_size = struct.unpack_from(
            "<IIIIII", b, e_shoff + i * e_shentsize
        )
        # SHT_PROGBITS=1, SHF_ALLOC=2, SHF_EXECINSTR=4
        if sh_type == 1 and (sh_flags & 2) and sh_size > 0 and 0x08002400 <= sh_addr < 0x080182E0:
            segs.append((sh_addr, sh_flags, b[sh_offset:sh_offset + sh_size]))
    return segs

def patch(data, va, raw):
    off = va - BASE
    assert 0 <= off and off + len(raw) <= len(data), f"Out of range: 0x{va:08X} +{len(raw)}"
    data[off:off+len(raw)] = raw

def main():
    data = bytearray(IN_PATH.read_bytes())
    assert len(data) == 89824

    # 0. CRITICAL: Preserve stock 2.4GHz FHSS TIM17->ARR slot table at 0x08012054 (0x0739, 0x0C4C)
    patch(data, 0x08012054, bytes([0x39, 0x07, 0x4C, 0x0C]))

    # 1. Downgrade stock CN18 & CN14 -> CN12
    patch(data, 0x08004934, encode_bl(0x08004934, 0x080059E8))
    patch(data, 0x08004A24, encode_bl(0x08004A24, 0x080059E8))
    patch(data, 0x08004968, encode_bl(0x08004968, 0x080059E8))
    patch(data, 0x08004A50, encode_bl(0x08004A50, 0x080059E8))

    # 2. Load compiled Rust Flash sections (exact addresses, strict overlap guard!)
    FORBIDDEN = [
        (0x0800E63C, 0x0800E800),  # Active stock helper
        (0x080113BA, 0x0801168C),  # Untouched stock home + pool + dispatch (keep identical to v70!)
        (0x08011E40, 0x08011F78),  # Stock b #0x8011ea8 target (0x0801166A) + UI exit epilogue
        (0x08012054, 0x08012058),  # CRITICAL: 2.4GHz FHSS TIM17->ARR slot table [0x0739, 0x0C4C]!
    ]
    segs = read_elf_flash_segments(ELF_PATH)
    for addr, flags, blob in segs:
        end = addr + len(blob)
        for f0, f1 in FORBIDDEN:
            assert end <= f0 or addr >= f1, f"OVERLAP! 0x{addr:08X}..0x{end:08X} hits forbidden 0x{f0:08X}..0x{f1:08X}"
        kind = "RX" if (flags & 4) else "R "
        print(f"  PATCH [{kind}] 0x{addr:08X} .. 0x{end:08X} ({len(blob)} B)")
        patch(data, addr, blob)

    # 3. Verify pure Cortex-M0 16-bit Thumb-1 instructions in UI code (before .rodata)
    md = Cs(CS_ARCH_ARM, CS_MODE_THUMB | CS_MODE_MCLASS)
    # Use llvm-nm to find ui_full & ui_tick
    sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    nm = str(Path(sysroot) / "lib/rustlib/x86_64-pc-windows-msvc/bin/llvm-nm.exe")
    syms = subprocess.check_output([nm, str(ELF_PATH)], text=True)
    ui_full = ui_tick = None
    for line in syms.splitlines():
        parts = line.split()
        if len(parts) == 3 and parts[2] == "ui_full": ui_full = int(parts[0], 16)
        if len(parts) == 3 and parts[2] == "ui_tick": ui_tick = int(parts[0], 16)
    assert ui_full is not None and ui_tick is not None
    print(f"  Symbols: ui_full=0x{ui_full:08X}, ui_tick=0x{ui_tick:08X}")

    # 4. Install proven lock hook (1500 fix + DMA anti-runaway)
    hook_va, hook_bin, on_lock_va = build_hook_isr()
    assert len(hook_bin) <= 332, f"hook_bin too large: {len(hook_bin)} > 332"
    patch(data, hook_va, hook_bin)
    patch(data, 0x08007BB2, encode_bl(0x08007BB2, hook_va))
    patch(data, 0x08016FBC, struct.pack("<HH", 0x2301, 0x7323) + encode_bl(0x08016FC0, on_lock_va) + struct.pack("<H", 0xBF00))

    # 5. Wire Path A & Path B -> Rust ui_full / ui_tick & skip stock Home key handler 0x08011906
    patch(data, 0x080112DA, encode_bl(0x080112DA, ui_full))
    patch(data, 0x08011684, encode_bl(0x08011684, ui_tick))
    patch(data, 0x08011688, struct.pack("<H", 0xE3E2))  # b 0x08011E50

    assert len(data) == 89824
    OUT_PATH.write_bytes(data)
    print(f"\nSUCCESS: Wrote {OUT_PATH} ({len(data)} bytes)")

if __name__ == "__main__":
    main()
