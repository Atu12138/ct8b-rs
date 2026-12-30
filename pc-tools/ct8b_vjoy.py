# -*- coding: utf-8 -*-
"""
HotRC CT-8B / CT-8A Type-C 串口 -> Windows 虚拟游戏手柄 (vJoy) 桥接工具
协议: 115200 bps, 19 字节帧 [0xAA, 0x55, CH1..CH8 (8x uint16 LE, 1000..2000us), XOR校验]
"""
import ctypes
import os
import struct
import sys
import time

try:
    import serial
    import serial.tools.list_ports
except ImportError:
    print("[错误] 未安装 pyserial，请先运行: pip install pyserial")
    sys.exit(1)

BAUD = 115200
VJOY_DEV_ID = 1

# vJoy HID Usage IDs for 8 analog axes (X, Y, Z, RX, RY, RZ, SL0, SL1)
HID_AXES = [0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37]


class VJoyBridge:
    def __init__(self, dev_id: int = VJOY_DEV_ID):
        self.dev_id = dev_id
        self.dll = None
        self.active = False
        candidates = [
            os.path.join(os.path.dirname(os.path.abspath(__file__)), "vJoyInterface.dll"),
            r"C:\Program Files\vJoy\x64\vJoyInterface.dll",
            r"C:\Program Files (x86)\vJoy\x64\vJoyInterface.dll",
            r"C:\Program Files\vJoy\x86\vJoyInterface.dll",
        ]
        dll_path = next((p for p in candidates if os.path.exists(p)), None)
        if not dll_path:
            print("[提示] 未检测到 vJoy 驱动，将以【串口实时监控模式】运行。")
            print("       如需在游戏/模拟器中识别为手柄，请安装 vJoy:")
            print("       https://github.com/jshafer817/vJoy/releases")
            return
        try:
            self.dll = ctypes.WinDLL(dll_path)
            if not self.dll.vJoyEnabled():
                print("[提示] vJoy 驱动未启用（请在 Configure vJoy 中勾选 Enable vJoy）。进入监控模式。")
                return
            if not self.dll.AcquireVJD(self.dev_id):
                print(f"[提示] 无法占用 vJoy 设备 #{self.dev_id}（可能被其他程序占用）。进入监控模式。")
                return
            self.dll.ResetVJD(self.dev_id)
            self.active = True
            print(f"[OK] 已成功连接 vJoy 虚拟手柄 #{self.dev_id} ({dll_path})")
        except Exception as e:
            print(f"[提示] 加载 vJoy 失败 ({e})，进入串口监控模式。")

    def update(self, ch_us):
        if not self.active:
            return
        for idx, us in enumerate(ch_us):
            # 1000..2000 us -> 1..32768 (vJoy standard axis range)
            clamped = max(1000, min(2000, us))
            val = int((clamped - 1000) * 32767 / 1000) + 1
            self.dll.SetAxis(val, self.dev_id, HID_AXES[idx])
        # 同时把 CH3..CH8 映射为按钮 1..6（超过 1650us 触发按下），方便模拟器按键映射
        for i in range(6):
            pressed = 1 if ch_us[2 + i] > 1650 else 0
            self.dll.SetBtn(pressed, self.dev_id, i + 1)

    def close(self):
        if self.active and self.dll:
            try:
                self.dll.RelinquishVJD(self.dev_id)
            except Exception:
                pass
            self.active = False


def pick_port():
    ports = list(serial.tools.list_ports.comports())
    if not ports:
        print("[错误] 未检测到任何 COM 串口！请插入 CT-8B Type-C 数据线并开机。")
        return None
    # 优先自动匹配 CH340 / USB-SERIAL / CP210 / FTDI
    preferred = [
        p for p in ports
        if any(k in (p.description or "").upper() for k in ("CH340", "CH341", "USB-SERIAL", "USB SERIAL", "CP210", "UART"))
    ]
    if len(preferred) == 1:
        print(f"[OK] 自动选择串口: {preferred[0].device} ({preferred[0].description})")
        return preferred[0].device
    if len(ports) == 1:
        print(f"[OK] 自动选择串口: {ports[0].device} ({ports[0].description})")
        return ports[0].device

    print("\n检测到多个串口，请输入编号选择:")
    for i, p in enumerate(ports, 1):
        print(f"  [{i}] {p.device} - {p.description}")
    while True:
        s = input("请选择编号 (默认 1): ").strip()
        if not s:
            return ports[0].device
        if s.isdigit() and 1 <= int(s) <= len(ports):
            return ports[int(s) - 1].device


def main():
    print("============================================================")
    print("   HotRC CT-8B Type-C 串口模拟器虚拟手柄桥接工具 (115200bps)")
    print("   遥控器开启路径: 系统显示 -> KEY 栏 -> USB 设为【开】")
    print("============================================================")

    port = sys.argv[1] if len(sys.argv) > 1 else pick_port()
    if not port:
        return

    vjoy = VJoyBridge(VJOY_DEV_ID)
    buf = bytearray()
    frames = 0
    t0 = time.time()
    last_print = 0.0

    try:
        with serial.Serial(port, BAUD, timeout=0.05) as ser:
            print(f"[运行中] 正在监听 {port} @ {BAUD} bps ... (按 Ctrl+C 退出)\n")
            while True:
                chunk = ser.read(64)
                if chunk:
                    buf.extend(chunk)
                # 解析 19 字节帧: 0xAA 0x55 + 16B payload + 1B XOR
                while len(buf) >= 19:
                    idx = buf.find(b"\xAA\x55")
                    if idx == -1:
                        del buf[:-1]
                        break
                    if idx > 0:
                        del buf[:idx]
                    if len(buf) < 19:
                        break
                    payload = buf[2:18]
                    ck = buf[18]
                    calc = 0
                    for b in payload:
                        calc ^= b
                    if calc != ck:
                        del buf[:2]
                        continue
                    ch = struct.unpack("<8H", payload)
                    del buf[:19]
                    if not all(800 <= v <= 2200 for v in ch):
                        continue

                    vjoy.update(ch)
                    frames += 1
                    now = time.time()
                    if now - last_print >= 0.08:
                        hz = frames / max(now - t0, 0.001)
                        if now - t0 >= 2.0:
                            frames = 0
                            t0 = now
                        mode = "vJoy已输出" if vjoy.active else "仅监控"
                        line = (
                            f"\r[{mode} {hz:4.1f}Hz] "
                            f"CH1:{ch[0]:4d} CH2:{ch[1]:4d} CH3:{ch[2]:4d} CH4:{ch[3]:4d} "
                            f"CH5:{ch[4]:4d} CH6:{ch[5]:4d} CH7:{ch[6]:4d} CH8:{ch[7]:4d}  "
                        )
                        sys.stdout.write(line)
                        sys.stdout.flush()
                        last_print = now
    except KeyboardInterrupt:
        print("\n\n已停止。")
    except Exception as e:
        print(f"\n[串口错误] {e}")
    finally:
        vjoy.close()


if __name__ == "__main__":
    main()
