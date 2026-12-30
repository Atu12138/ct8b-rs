//! Persistent typed settings state for all 9 CT-8B settings pages.
//! Lives in clean high RAM (0x20001ED4..0x20001EFA) outside g_st & UI.

pub const CFG_MAGIC: u8 = 0x5C;

#[repr(C)]
pub struct Config {
    pub magic: u8,
    pub model_slot: u8,     // 0..3 -> M-1..M-4
    pub ch_rev: u8,         // bits 0..5 -> CH1..CH6 reverse
    pub ch_epa: [u8; 6],    // 0..100 (%) Left travel (50% half)
    pub ch_epa_r: [u8; 6],  // 0..100 (%) Right travel (50% half)
    pub ch_trim: [i8; 6],   // -50..+50
    pub ch_map: [u8; 6],    // CH3..CH8 -> 0..5 (SWA,SWB,H5,H6,VRA,VRB)
    pub sw_mode: [u8; 6],   // 0=点动 1=两档 2=三档 3=CH
    pub mix_mode: u8,       // 0..5 -> NONE/TANK/4WS/BT1/BT2/BT3
    pub mix_src: u8,        // 0..7 -> CH1..CH8
    pub mix_dst: u8,        // 0..7 -> CH1..CH8
    pub servo_freq: u8,     // 0=50 1=125 2=250 3=333 Hz
    pub servo_ang: u8,      // 0=90 1=120 2=180 deg
    pub gyro_on: u8,        // 0/1
    pub gyro_gain: u8,      // 0..100
    pub gyro_dir: u8,       // 0/1
    pub gyro_pri: u8,       // 0..100
    pub gyro_shk: u8,       // 0..100
    pub lgt_all: u8,        // 0/1
    pub lgt_hd: u8,         // 0..5 (CH)
    pub lgt_hz: u8,         // 0..5
    pub lgt_st: u8,         // 0..5
    pub lgt_pat: u8,        // 0=AAAA 1=ABAB 2=AABB
    pub rf_on: u8,          // 0/1
    pub right_key: u8,      // 0=Menu3x3, 1..9=direct Sub page (0..8)
    pub usb_sim: u8,        // 0=OFF, 1=USB serial simulator output (115200bps)
    pub fs_mode: u8,        // 0=HOLD 1=VAL
    pub cruise_cfg: u8,     // bit0=on, bit1=eq-release, bit2=brake-release
    pub batt_cells: u8,     // 0=自动 1=2S 2=3S 3=4S
    pub batt_alarm: u8,     // 50..160 (5.0..16.0V)
    pub batt_trim: i8,      // -10..+10 (-1.0..+1.0V)
    pub bl_on: u8,          // 10..100
    pub bl_slp: u8,         // 5..50
    pub bl_tm: u8,          // 0=15S 1=30S 2=60S 3=OFF
    pub beep: u8,           // 0/1
    pub apo: u8,            // 0/1
    pub key_lock: u8,       // 0/1
    pub fs_val: u16,        // 1000..2000
}

static DEFAULT_CFG: Config = Config { magic: CFG_MAGIC, ..Config::new() };

impl Config {
    pub const fn new() -> Self {
        Self {
            magic: 0,
            model_slot: 0,
            ch_rev: 0,
            ch_epa: [100; 6],
            ch_epa_r: [100; 6],
            ch_trim: [0; 6],
            ch_map: [0, 1, 2, 3, 4, 5],
            sw_mode: [0, 1, 1, 1, 3, 3],
            mix_mode: 0,
            mix_src: 0,
            mix_dst: 1,
            servo_freq: 0,
            servo_ang: 0,
            gyro_on: 1,
            gyro_gain: 35,
            gyro_dir: 0,
            gyro_pri: 100,
            gyro_shk: 0,
            lgt_all: 1,
            lgt_hd: 0,
            lgt_hz: 1,
            lgt_st: 2,
            lgt_pat: 0,
            rf_on: 1,
            right_key: 0,
            usb_sim: 0,
            fs_mode: 0,
            cruise_cfg: 0x06, // off by default; eq-release & brake-release enabled
            batt_cells: 0,
            batt_alarm: 70,
            batt_trim: 0,
            bl_on: 70,
            bl_slp: 10,
            bl_tm: 1,
            beep: 1,
            apo: 1,
            key_lock: 0,
            fs_val: 1500,
        }
    }

    pub fn reset_defaults(&mut self) {
        let slot = self.model_slot.min(3);
        unsafe {
            core::mem::transmute::<usize, unsafe extern "C" fn(*mut u8, *const u8, usize)>(0x0800_2591)(
                self as *mut Config as *mut u8,
                &DEFAULT_CFG as *const Config as *const u8,
                core::mem::size_of::<Config>(),
            );
        }
        self.model_slot = slot;
    }
}

pub static mut CFG: Config = Config::new();
