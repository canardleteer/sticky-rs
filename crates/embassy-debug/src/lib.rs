//! Host-testable event formats and display bookkeeping for Sticky Embassy debug.
//!
//! The firmware runs the Embassy tasks and controls the hardware. This crate tracks
//! completed display views and formats timestamped button, touch, GT911 status,
//! IMU, mic-energy, PCM-dump,
//! radio-scan, BLE pair-card, Wi-Fi survey / SoftAP, touch-validation,
//! read-only SD identify, and charge-sit lines,
//! and no factory serial / USB serial / MAC / card product-serial fields.
//! `--features remote-debug` adds `snap` / `touch drop src=syn` and
//! `src=` on `touch` / synthetic `btn` edges.

#![no_std]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use core::fmt::{self, Write};
use core::str;

pub use panel_view::{
    ExpectedFrame, FrameKind, PanelCapture, PanelTouchAlign, TouchSample, TouchSource,
};

/// Token before every UART line (`embassy-debug: …`).
pub const LOG_PREFIX: &str = "embassy-debug";

/// Default IMU report period, in seconds.
pub const IMU_REPORT_SECS: u32 = 5;

/// Mic energy report period, in milliseconds (`--features mic` image).
pub const MIC_REPORT_MS: u32 = 250;

/// PDM window length in i16 samples (`--features mic` image).
pub const PCM_WINDOW_SAMPLES: usize = 256;

/// Samples per `pcm` UART row.
pub const PCM_ROW_SAMPLES: usize = 16;

/// Nominal buzzer tone when firmware plays GPIO48 during a dump, in Hz.
pub const BUZZER_TONE_HZ: u32 = 1000;

/// How long that GPIO48 tone stays on, in milliseconds.
pub const BUZZER_TONE_MS: u32 = 400;

/// Short key / glass chirp on GPIO48, in milliseconds.
pub const BUZZER_CHIRP_MS: u32 = 80;

/// `mic pcm hz=` when AI Voice dumps PCM and the buzzer stays off.
pub const PCM_DUMP_NO_TONE_HZ: u32 = 0;

/// PDM windows to dump after AI Voice requests a capture.
pub const TONE_DUMP_WINDOWS: u32 = 2;

/// Wi-Fi / BLE scan period, in seconds (`--features radio` image).
pub const RADIO_REPORT_SECS: u32 = 10;

/// BLE advertise name (`Complete Local Name`).
///
/// Nine ASCII bytes so it fits a 31-byte adv payload with flags.
/// UART and the idle pair card print the same string. Not a MAC.
/// Default image advertises only on the pair card. `--features
/// remote-debug` advertises from splash so a desk Connect does not
/// need a walk. Must match `remote_debug_wire::StickyLayout::ADV_NAME`.
#[cfg(feature = "pair")]
pub const PAIR_ADV_NAME: &str = "sticky-rs";

/// How long a fail card sits before the pair image returns to idle, in milliseconds.
///
/// Long enough to read `pair fail=` / the glass why, short enough that
/// a second phone tap does not need a reset.
#[cfg(feature = "pair")]
pub const PAIR_FAIL_HOLD_MS: u32 = 4000;

/// SoftAP SSID (`--features wifi` image). Fixed demo name, not a MAC.
#[cfg(feature = "wifi")]
pub const AP_SSID: &str = "sticky-rs-AP";

/// SoftAP WPA2-Personal password (`--features wifi` image). Eight ASCII.
#[cfg(feature = "wifi")]
pub const AP_PASSWORD: &str = "sticky26";

/// SoftAP gateway printed on UART and the hotspot card.
#[cfg(feature = "wifi")]
pub const AP_IP_STR: &str = "192.168.4.1";

/// How long `/CE` stays enabled on `--features charge`, in milliseconds.
///
/// Includes [`CHARGE_SETTLE_MS`]. Default images never enable.
pub const CHARGE_PULSE_MS: u32 = 2000;

/// Wait after enable or disable before reading STAT / gauge current, in
/// milliseconds. On a physical unit, STAT after disable was still low without this.
pub const CHARGE_SETTLE_MS: u32 = 200;

// Pulse must outlive settle (unsigned underflow if not).
const _: u32 = CHARGE_PULSE_MS - CHARGE_SETTLE_MS;

/// Max SSID or BLE local-name characters after sanitize.
pub const RADIO_LABEL_MAX: usize = 24;

/// Silicon maximum concurrent touches (GT911 Rev.09 §1). This FPC delivers 5.
pub const MAX_TOUCH_POINTS: usize = 5;

/// Bytes reserved for any event line, including five touch points.
pub const LINE_CAPACITY: usize = 160;

/// Bytes reserved for a git identity line (`git=<40 hex> dirty=0`).
pub const GIT_CAPACITY: usize = 80;

/// Bytes reserved for the boot latch line.
pub const LATCHED_CAPACITY: usize = 32;

mod idle;
mod painted;
mod target;

pub use idle::IdleListen;
pub use painted::PaintedView;
pub use target::{
    dist_px, dot_hit, format_target, next_target_id, slide_axis_value, slide_complete,
    slide_on_line, slide_page_len, target_mark, TargetKind, TargetLine, TargetMark, TargetVerb,
    TARGET_INSET_PX, TARGET_LAST_ID, TARGET_RADIUS_PX, TARGET_SLIDE_END_INSET, TARGET_SLIDE_X_ID,
    TARGET_SLIDE_Y_ID, TARGET_SLOP_PX,
};

/// Why a format into a caller buffer failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatError {
    /// The buffer was shorter than the formatted line.
    Truncated,
}

/// Enclosure pose labels. These match the board classifier names and are not
/// a `Debug` dump.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImuPose {
    /// USB-C on the bottom short edge.
    Portrait0,
    /// USB-C on the top short edge.
    Portrait180,
    /// USB-C on the right short edge.
    Landscape0,
    /// USB-C on the left short edge.
    Landscape180,
    /// Lying face up. Embassy-debug keeps the last in-plane page.
    FaceUp,
    /// Lying face down. Embassy-debug keeps the last in-plane page.
    FaceDown,
}

impl ImuPose {
    /// Token written after `imu=` in a report line.
    #[inline]
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Portrait0 => "Portrait0",
            Self::Portrait180 => "Portrait180",
            Self::Landscape0 => "Landscape0",
            Self::Landscape180 => "Landscape180",
            Self::FaceUp => "FaceUp",
            Self::FaceDown => "FaceDown",
        }
    }
}

/// One mapped touch sample on the 800×480 screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TouchPoint {
    /// Screen X in pixels.
    pub x: u16,
    /// Screen Y in pixels.
    pub y: u16,
}

/// Pages the panel can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    /// Cold-boot title card: Ferris, `sticky-rs`, then a smaller hint.
    /// Composed in the current in-plane page (FaceUp / FaceDown keep the last).
    /// Remote-debug may reprint `pair pin=` here after `PassKeyDisplay`.
    Splash,
    /// Geometric calibration (nested frames, Koch snowflake, triangle, rect).
    /// Composed in the current in-plane page.
    Shapes,
    /// Document-style key / value legend for this enclosure.
    /// Composed in the current in-plane page.
    Legend,
    /// Four boxes, one OTP gray level each.
    /// Composed in the current in-plane page.
    Tones,
    /// BLE pair card (`--features pair` image).
    ///
    /// Walk splash → shapes → legend → tones → here. Advertise only
    /// while this card is showing. Idle is a how-to with empty PIN
    /// boxes; the digits appear only after `PassKeyDisplay`.
    /// Composed in the current in-plane page.
    #[cfg(feature = "pair")]
    Pair,
    /// 2.4 GHz channel survey (`--features wifi` image).
    ///
    /// Idle until a tap on `[ START SURVEY ]`. Top APs stay on this
    /// card; UART is counts only (never a neighbor SSID or BSSID).
    /// Composed in the current in-plane page.
    #[cfg(feature = "wifi")]
    WifiSurvey,
    /// WPA2 SoftAP + JSON HTTP (`--features wifi` image).
    ///
    /// Idle until a tap on `[ START HOTSPOT ]`. Mutually exclusive
    /// with [`Self::WifiSurvey`]. UART may print the fixed demo SSID
    /// and password. Never a station MAC.
    /// Composed in the current in-plane page.
    #[cfg(feature = "wifi")]
    WifiAp,
    /// Touch-validation walk: five page-space dots, then two midline
    /// slides. Completing the last mark prints `target loop` and
    /// restarts; there is no white end card. Keys still leave.
    /// Composed in the current in-plane page.
    Targets,
}

/// Why a `--features pair` attempt did not finish.
///
/// UART is `pair fail=` plus [`Self::as_str`]. Tokens only — never a
/// MAC, IRK, or host `Debug` string. The glass shows the same token
/// under `Pair failed`.
#[cfg(feature = "pair")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairFailWhy {
    /// BLE controller or host did not start.
    BleStart,
    /// Advertise session failed (payload, enable, or accept).
    Advertise,
    /// Peer or user cancelled (`PasskeyEntryFailed`).
    Cancelled,
    /// Pairing timed out.
    Timeout,
    /// SMP failed for another security reason (wrong code, unsupported IO, …).
    Pairing,
    /// Peer lost its bond.
    BondLost,
    /// Unmapped host error.
    Unknown,
}

#[cfg(feature = "pair")]
impl PairFailWhy {
    /// Token written after `pair fail=`.
    #[inline]
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BleStart => "ble_start",
            Self::Advertise => "advertise",
            Self::Cancelled => "cancelled",
            Self::Timeout => "timeout",
            Self::Pairing => "pairing",
            Self::BondLost => "bond_lost",
            Self::Unknown => "unknown",
        }
    }
}

impl Scene {
    /// Cycle order for Page Up / Page Down.
    #[cfg(all(not(feature = "pair"), not(feature = "wifi")))]
    pub const ALL: [Self; 5] = [
        Self::Splash,
        Self::Shapes,
        Self::Legend,
        Self::Tones,
        Self::Targets,
    ];
    /// Cycle order when only the pair card is compiled in.
    #[cfg(all(feature = "pair", not(feature = "wifi")))]
    pub const ALL: [Self; 6] = [
        Self::Splash,
        Self::Shapes,
        Self::Legend,
        Self::Tones,
        Self::Pair,
        Self::Targets,
    ];
    /// Cycle order when only the Wi-Fi cards are compiled in.
    #[cfg(all(not(feature = "pair"), feature = "wifi"))]
    pub const ALL: [Self; 7] = [
        Self::Splash,
        Self::Shapes,
        Self::Legend,
        Self::Tones,
        Self::WifiSurvey,
        Self::WifiAp,
        Self::Targets,
    ];
    /// Default embassy-debug walk (`pair` + `wifi`).
    #[cfg(all(feature = "pair", feature = "wifi"))]
    pub const ALL: [Self; 8] = [
        Self::Splash,
        Self::Shapes,
        Self::Legend,
        Self::Tones,
        Self::Pair,
        Self::WifiSurvey,
        Self::WifiAp,
        Self::Targets,
    ];

    /// Token written after `scene=`.
    #[inline]
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Splash => "splash",
            Self::Shapes => "shapes",
            Self::Legend => "legend",
            Self::Tones => "tones",
            #[cfg(feature = "pair")]
            Self::Pair => "pair",
            #[cfg(feature = "wifi")]
            Self::WifiSurvey => "wifi_survey",
            #[cfg(feature = "wifi")]
            Self::WifiAp => "wifi_ap",
            Self::Targets => "targets",
        }
    }

    /// Packed byte for RTC-persistent resume. Not a UART token.
    #[inline]
    #[must_use]
    pub const fn persist_byte(self) -> u8 {
        match self {
            Self::Splash => 0,
            Self::Shapes => 1,
            Self::Legend => 2,
            Self::Tones => 3,
            #[cfg(feature = "pair")]
            Self::Pair => 4,
            #[cfg(feature = "wifi")]
            Self::WifiSurvey => 5,
            #[cfg(feature = "wifi")]
            Self::WifiAp => 6,
            Self::Targets => 7,
        }
    }

    /// Inverse of [`Self::persist_byte`].
    #[inline]
    #[must_use]
    pub const fn from_persist_byte(byte: u8) -> Option<Self> {
        match byte {
            0 => Some(Self::Splash),
            1 => Some(Self::Shapes),
            2 => Some(Self::Legend),
            3 => Some(Self::Tones),
            #[cfg(feature = "pair")]
            4 => Some(Self::Pair),
            #[cfg(feature = "wifi")]
            5 => Some(Self::WifiSurvey),
            #[cfg(feature = "wifi")]
            6 => Some(Self::WifiAp),
            7 => Some(Self::Targets),
            _ => None,
        }
    }

    /// Splash (no walk yet) or the pair card.
    ///
    /// Remote-debug reprints `pair pin=` on these cards only, after
    /// `PassKeyDisplay` and until `pair ok`.
    #[inline]
    #[must_use]
    pub const fn pair_pin_reprint(self) -> bool {
        match self {
            Self::Splash => true,
            #[cfg(feature = "pair")]
            Self::Pair => true,
            _ => false,
        }
    }

    /// Next scene, wrapping.
    #[inline]
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Splash => Self::Shapes,
            Self::Shapes => Self::Legend,
            Self::Legend => Self::Tones,
            Self::Tones => Self::after_tones(),
            #[cfg(feature = "pair")]
            Self::Pair => Self::after_pair(),
            #[cfg(feature = "wifi")]
            Self::WifiSurvey => Self::WifiAp,
            #[cfg(feature = "wifi")]
            Self::WifiAp => Self::Targets,
            Self::Targets => Self::Splash,
        }
    }

    /// Previous scene, wrapping.
    #[inline]
    #[must_use]
    pub const fn prev(self) -> Self {
        match self {
            Self::Splash => Self::Targets,
            Self::Shapes => Self::Splash,
            Self::Legend => Self::Shapes,
            Self::Tones => Self::Legend,
            #[cfg(feature = "pair")]
            Self::Pair => Self::Tones,
            #[cfg(feature = "wifi")]
            Self::WifiSurvey => Self::before_wifi_survey(),
            #[cfg(feature = "wifi")]
            Self::WifiAp => Self::WifiSurvey,
            Self::Targets => Self::before_targets(),
        }
    }

    const fn after_tones() -> Self {
        #[cfg(feature = "pair")]
        {
            Self::Pair
        }
        #[cfg(all(not(feature = "pair"), feature = "wifi"))]
        {
            Self::WifiSurvey
        }
        #[cfg(all(not(feature = "pair"), not(feature = "wifi")))]
        {
            Self::Targets
        }
    }

    #[cfg(feature = "pair")]
    const fn after_pair() -> Self {
        #[cfg(feature = "wifi")]
        {
            Self::WifiSurvey
        }
        #[cfg(not(feature = "wifi"))]
        {
            Self::Targets
        }
    }

    const fn before_targets() -> Self {
        #[cfg(feature = "wifi")]
        {
            Self::WifiAp
        }
        #[cfg(all(not(feature = "wifi"), feature = "pair"))]
        {
            Self::Pair
        }
        #[cfg(all(not(feature = "wifi"), not(feature = "pair")))]
        {
            Self::Tones
        }
    }

    #[cfg(feature = "wifi")]
    const fn before_wifi_survey() -> Self {
        #[cfg(feature = "pair")]
        {
            Self::Pair
        }
        #[cfg(not(feature = "pair"))]
        {
            Self::Tones
        }
    }
}

/// How long Page Up must stay low to enter panel standby, in milliseconds.
///
/// The same hold can continue to [`PAGE_UP_SLEEP_MS`].
pub const PAGE_UP_STANDBY_MS: u32 = 2_000;

/// How long Page Up must stay low to request MCU deep sleep, in milliseconds.
///
/// Embassy-debug paints Ferris (splash) first, then parks the panel.
/// Latch stays high. USB stays enumerated.
pub const PAGE_UP_SLEEP_MS: u32 = 5_000;

/// How long Page Up must stay low to leave standby or to stay awake after
/// a deep-sleep wake, in milliseconds.
pub const PAGE_UP_RESUME_MS: u32 = 1_000;

/// How long Page Down must stay low to request latch power-off, in
/// milliseconds.
///
/// This drops `PWR_HOLD` / `PWR_LOCK` (`Latch::release`), not MCU
/// sleep. Power-on is USB-C plug or the stock ~3 s AI Voice hold.
pub const PAGE_DOWN_POWER_OFF_MS: u32 = 5_000;

/// Awake Page Up hold: short press, panel standby, or MCU sleep.
///
/// One hold can fire [`PageUpHold::RequestStandby`] at 2 s and then
/// [`PageUpHold::RequestSleep`] at 5 s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageUpHold {
    /// Still low, under [`PAGE_UP_STANDBY_MS`].
    Waiting,
    /// Released before the standby threshold.
    Short,
    /// Crossed [`PAGE_UP_STANDBY_MS`], still under [`PAGE_UP_SLEEP_MS`].
    RequestStandby,
    /// Held through [`PAGE_UP_SLEEP_MS`].
    RequestSleep,
}

/// Classifies an awake Page Up hold.
#[inline]
#[must_use]
pub const fn classify_page_up_hold(held_ms: u32, still_low: bool) -> PageUpHold {
    if held_ms >= PAGE_UP_SLEEP_MS {
        PageUpHold::RequestSleep
    } else if held_ms >= PAGE_UP_STANDBY_MS {
        PageUpHold::RequestStandby
    } else if still_low {
        PageUpHold::Waiting
    } else {
        PageUpHold::Short
    }
}

/// Page Up hold while the panel is already in standby.
///
/// Resume fires on release after [`PAGE_UP_RESUME_MS`] so the same hold
/// can continue to [`PAGE_UP_SLEEP_MS`]. A release before 1 s stays in
/// standby.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StandbyExitHold {
    /// Still low, under [`PAGE_UP_SLEEP_MS`].
    Waiting,
    /// Released before the resume threshold. Stay in standby.
    Abort,
    /// Released after [`PAGE_UP_RESUME_MS`], still under [`PAGE_UP_SLEEP_MS`].
    Resume,
    /// Held through [`PAGE_UP_SLEEP_MS`].
    RequestSleep,
}

/// Classifies a Page Up hold that started in panel standby.
#[inline]
#[must_use]
pub const fn classify_standby_exit_hold(held_ms: u32, still_low: bool) -> StandbyExitHold {
    if held_ms >= PAGE_UP_SLEEP_MS {
        StandbyExitHold::RequestSleep
    } else if still_low {
        StandbyExitHold::Waiting
    } else if held_ms >= PAGE_UP_RESUME_MS {
        StandbyExitHold::Resume
    } else {
        StandbyExitHold::Abort
    }
}

/// Page Up hold after `ext1` wake: resume versus go back to sleep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResumeHold {
    /// Still low, under [`PAGE_UP_RESUME_MS`].
    Waiting,
    /// Held through [`PAGE_UP_RESUME_MS`].
    Ready,
    /// Released before the resume threshold.
    Abort,
}

/// Page Down hold while awake: short press versus latch power-off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerOffHold {
    /// Still low, under [`PAGE_DOWN_POWER_OFF_MS`].
    Waiting,
    /// Released before the power-off threshold.
    Short,
    /// Held through [`PAGE_DOWN_POWER_OFF_MS`].
    RequestPowerOff,
}

/// Classifies an awake Page Down hold.
#[inline]
#[must_use]
pub const fn classify_power_off_hold(held_ms: u32, still_low: bool) -> PowerOffHold {
    if still_low {
        if held_ms >= PAGE_DOWN_POWER_OFF_MS {
            PowerOffHold::RequestPowerOff
        } else {
            PowerOffHold::Waiting
        }
    } else if held_ms < PAGE_DOWN_POWER_OFF_MS {
        PowerOffHold::Short
    } else {
        PowerOffHold::RequestPowerOff
    }
}

/// Classifies a post-wake Page Up hold.
#[inline]
#[must_use]
pub const fn classify_resume_hold(held_ms: u32, still_low: bool) -> ResumeHold {
    if !still_low {
        ResumeHold::Abort
    } else if held_ms >= PAGE_UP_RESUME_MS {
        ResumeHold::Ready
    } else {
        ResumeHold::Waiting
    }
}

/// Snapshot slot op (`--features remote-debug` UART `snap` lines).
#[cfg(feature = "remote-debug")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapOp {
    /// `Empty` → `Armed`.
    Get,
    /// Armed with the same nonce (host retry).
    Retry,
    /// Armed with a different nonce.
    Busy {
        /// Pull the host still owes.
        armed: u64,
    },
    /// LAST was never published.
    Empty,
    /// Get with nonce `0`.
    GetZero,
    /// Matching Ack; slot is empty.
    Ack,
    /// Ack nonce does not match the armed pull.
    AckMiss {
        /// Pull still armed.
        armed: u64,
    },
    /// Ack while the slot is empty.
    AckStale,
    /// Ack with nonce `0`.
    AckZero,
    /// Operator `SnapshotClear`.
    Clear,
}

/// A timestamped event the firmware sends to the log task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Active-low button edge. `down` is true on press (`1 -> 0`).
    Button {
        /// Milliseconds since boot.
        t_ms: u32,
        /// ESP32-S3 GPIO number (4, 5, or 6).
        gpio: u8,
        /// `true` when the key went low.
        down: bool,
        /// Physical pad or a debugger inject. Default UART omits this;
        /// `--features remote-debug` appends ` src=syn` on a synthetic
        /// edge only (physical keys stay untagged).
        source: TouchSource,
    },
    /// Read-only GT911 status byte (`Register::Status` / `StatusBits`).
    /// Printed when board `touch::STATUS_HEARTBEAT` is on.
    Gt911Status {
        /// Milliseconds since boot.
        t_ms: u32,
        /// Raw status byte.
        status: u8,
    },
    /// GT911 contact set, already mapped onto the 800×480 screen.
    Touch {
        /// Milliseconds since boot.
        t_ms: u32,
        /// How many of [`Event::Touch::points`] are valid (0..=5 on this FPC).
        n: u8,
        /// Screen-space points. Only the first `n` entries are printed.
        points: [TouchPoint; MAX_TOUCH_POINTS],
        /// Digitizer or a debugger inject. Default UART omits this;
        /// `--features remote-debug` prints `src=phys` / `src=syn`.
        source: TouchSource,
    },
    /// Periodic accelerometer sample.
    Imu {
        /// Milliseconds since boot.
        t_ms: u32,
        /// Classified pose, or `None` when no axis dominates.
        pose: Option<ImuPose>,
        /// Raw X LSB.
        x: i16,
        /// Raw Y LSB.
        y: i16,
        /// Raw Z LSB.
        z: i16,
    },
    /// Wi-Fi scan finished (`--features radio` image). `n` is how many
    /// APs the scan returned, not how many lines follow.
    Wifi {
        /// Milliseconds since boot.
        t_ms: u32,
        /// Access points the scan returned.
        n: u8,
    },
    /// BLE scan window (`--features radio` image). `n` is reports heard,
    /// not how many named lines follow. No addresses.
    Ble {
        /// Milliseconds since boot.
        t_ms: u32,
        /// Advertisements heard in the window.
        n: u8,
    },
    /// PDM window energy (`--features mic` image).
    Mic {
        /// Milliseconds since boot.
        t_ms: u32,
        /// Integer RMS of the i16 window.
        rms: u32,
        /// Max absolute sample in the window.
        peak: u32,
    },
    /// The panel finished a scene.
    Scene {
        /// Milliseconds since boot.
        t_ms: u32,
        /// Scene that was transmitted.
        scene: Scene,
    },
    /// The event channel dropped `dropped` events because the log task lagged.
    Overflow {
        /// Milliseconds since boot.
        t_ms: u32,
        /// How many events were discarded.
        dropped: u32,
    },
    /// Ferris is on the panel; MCU will enter deep sleep after release.
    Sleeping {
        /// Milliseconds since boot.
        t_ms: u32,
    },
    /// Ferris is on the panel; latch will drop after the panel parks.
    PowerOff {
        /// Milliseconds since boot.
        t_ms: u32,
    },
    /// Reset reason was deep-sleep wake (before the 1 s resume hold).
    Woke {
        /// Milliseconds since this wake.
        t_ms: u32,
    },
    /// Panel `standby()` finished; analog is down, RAM kept.
    Standby {
        /// Milliseconds since boot.
        t_ms: u32,
    },
    /// Panel can take commands again after the standby sit.
    ///
    /// On this glass that may follow a hardware reset
    /// (`epd resume rst`), not a successful stock `0xC0`.
    Resumed {
        /// Milliseconds since boot.
        t_ms: u32,
    },
    /// SMP passkey to show (`--features pair` image). Six digits, 0..=999999.
    ///
    /// Emitted only after `PassKeyDisplay`. Line: `pair pin=000042`.
    #[cfg(feature = "pair")]
    PairPin {
        /// Milliseconds since boot.
        t_ms: u32,
        /// Passkey from `PassKeyDisplay`.
        pin: u32,
    },
    /// Pairing finished (`--features pair` image).
    ///
    /// Line: `pair ok`. Glass: `Paired`.
    #[cfg(feature = "pair")]
    PairOk {
        /// Milliseconds since boot.
        t_ms: u32,
    },
    /// Pairing did not finish (`--features pair` image).
    ///
    /// Line: `pair fail=<token>` from [`PairFailWhy::as_str`]. Never a MAC.
    #[cfg(feature = "pair")]
    PairFail {
        /// Milliseconds since boot.
        t_ms: u32,
        /// Short why token. Never a MAC.
        why: PairFailWhy,
    },
    /// Channel survey finished (`--features wifi` image). Counts only.
    ///
    /// Line: `wifi_survey count=… ch1=… ch6=… ch11=… other=…`. Never a
    /// neighbor SSID, BSSID, or MAC.
    #[cfg(feature = "wifi")]
    WifiSurvey {
        /// Milliseconds since boot.
        t_ms: u32,
        /// Access points the scan returned (may exceed the four on glass).
        count: u16,
        /// APs on channel 1.
        ch1: u16,
        /// APs on channel 6.
        ch6: u16,
        /// APs on channel 11.
        ch11: u16,
        /// APs on every other 1..=13 channel.
        other: u16,
    },
    /// SoftAP start or stop (`--features wifi` image).
    ///
    /// Active line includes the fixed demo SSID, password, and
    /// [`AP_IP_STR`]. Stopped line keeps the SSID only. Never a station
    /// MAC.
    #[cfg(feature = "wifi")]
    WifiAp {
        /// Milliseconds since boot.
        t_ms: u32,
        /// SoftAP is beaconing.
        active: bool,
        /// Associated stations (counts only).
        clients: u16,
    },
    /// HTTP `GET /` served (`--features wifi` image).
    ///
    /// Line: `wifi_http req=<n> path=/`. Never a MAC. Other paths go
    /// through [`format_wifi_http`].
    #[cfg(feature = "wifi")]
    WifiHttp {
        /// Milliseconds since boot.
        t_ms: u32,
        /// 1-based request count this SoftAP session.
        req: u32,
    },
    /// One snapshot-slot op (`--features remote-debug`).
    ///
    /// Hex nonces (`0x` + lowercase). Never a MAC.
    #[cfg(feature = "remote-debug")]
    Snap {
        /// Milliseconds since boot.
        t_ms: u32,
        /// Which `snap` token to print.
        op: SnapOp,
        /// Host nonce for this op (`0` on GetZero / AckZero / Clear).
        nonce: u64,
    },
    /// Synthetic tap dropped (out of 800×480 or channel full).
    ///
    /// Line: `touch drop src=syn`.
    #[cfg(feature = "remote-debug")]
    TouchDrop {
        /// Milliseconds since boot.
        t_ms: u32,
    },
    /// Embedded MCU will software-reset (`--features remote-debug`).
    ///
    /// Line: `remote reboot`. The **device**, not the host.
    #[cfg(feature = "remote-debug")]
    RemoteReboot {
        /// Milliseconds since boot.
        t_ms: u32,
    },
    /// Touch-validation mark (`target show|hit|miss|loop`).
    ///
    /// Page pixels for the current IMU hold. Never a MAC.
    Target {
        /// Milliseconds since boot.
        t_ms: u32,
        /// `show` / `hit` / `miss` / `loop`.
        verb: TargetVerb,
        /// Walk index (`0..=6`). Unused on `loop`.
        id: u8,
        /// Dot or slide axis.
        kind: TargetKind,
        /// Tap (or last slide sample) in page pixels.
        page_x: u16,
        /// Tap (or last slide sample) in page pixels.
        page_y: u16,
        /// Painted mark centre.
        expect_x: u16,
        /// Painted mark centre.
        expect_y: u16,
        /// `r=` on show, `d=` on a dot, `span=` on a slide.
        metric: u16,
    },
}

/// Writes `embassy-debug: latched` into `buf` without a trailing newline.
pub fn format_latched(buf: &mut [u8]) -> Result<&str, FormatError> {
    write_into(buf, format_args!("{LOG_PREFIX}: latched"))
}

/// Writes `embassy-debug: sd cd=<0|1>` (`0` = inserted).
pub fn format_sd_cd(inserted: bool, buf: &mut [u8]) -> Result<&str, FormatError> {
    write_into(
        buf,
        format_args!("{}: sd cd={}", LOG_PREFIX, u8::from(!inserted)),
    )
}

/// Writes `embassy-debug: sd none <reason>` (`empty`, `timeout`, `nak`).
pub fn format_sd_none<'a>(reason: &str, buf: &'a mut [u8]) -> Result<&'a str, FormatError> {
    write_into(buf, format_args!("{LOG_PREFIX}: sd none {reason}"))
}

/// Writes `embassy-debug: sd hz=<n> type=<sdsc|sdhc> mid=0xNN name=<name>`.
///
/// `name` is already sanitized. Never a CID product serial.
pub fn format_sd_id<'a>(
    hz: u32,
    kind: &str,
    mid: u8,
    name: &str,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!("{LOG_PREFIX}: sd hz={hz} type={kind} mid={mid:#04x} name={name}"),
    )
}

/// Writes `embassy-debug: sd vol=<n>`.
pub fn format_sd_vol(idx: u8, buf: &mut [u8]) -> Result<&str, FormatError> {
    write_into(buf, format_args!("{LOG_PREFIX}: sd vol={idx}"))
}

/// Writes `embassy-debug: sd dir n=<n>`.
pub fn format_sd_dir(n: u8, buf: &mut [u8]) -> Result<&str, FormatError> {
    write_into(buf, format_args!("{LOG_PREFIX}: sd dir n={n}"))
}

/// Writes `embassy-debug: sd ent name=<name> dir` or `… bytes=<n>`.
///
/// `name` is already sanitized. Never file contents.
pub fn format_sd_ent<'a>(
    name: &str,
    bytes: Option<u32>,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    match bytes {
        None => write_into(buf, format_args!("{LOG_PREFIX}: sd ent name={name} dir")),
        Some(n) => write_into(
            buf,
            format_args!("{LOG_PREFIX}: sd ent name={name} bytes={n}"),
        ),
    }
}

/// Writes `embassy-debug: sd read name=<name> n=<n>` after a ReadOnly read.
pub fn format_sd_read<'a>(name: &str, n: u32, buf: &'a mut [u8]) -> Result<&'a str, FormatError> {
    write_into(buf, format_args!("{LOG_PREFIX}: sd read name={name} n={n}"))
}

/// Writes `embassy-debug: sd hz=<n> ack` or `… nak`.
pub fn format_sd_ack(hz: u32, ok: bool, buf: &mut [u8]) -> Result<&str, FormatError> {
    let token = if ok { "ack" } else { "nak" };
    write_into(buf, format_args!("{LOG_PREFIX}: sd hz={hz} {token}"))
}

/// Writes `embassy-debug: ce parked gpio40=<0|1> vbus=<0|1>` and optional `i=`.
pub fn format_ce_parked(
    gpio40_high: bool,
    vbus: bool,
    i_ma: Option<i16>,
    buf: &mut [u8],
) -> Result<&str, FormatError> {
    write_ce(
        "parked",
        u8::from(gpio40_high),
        Some(u8::from(vbus)),
        i_ma,
        buf,
    )
}

/// Writes `embassy-debug: ce on gpio40=<0|1>` and optional `i=`.
pub fn format_ce_on(
    gpio40_high: bool,
    i_ma: Option<i16>,
    buf: &mut [u8],
) -> Result<&str, FormatError> {
    write_ce("on", u8::from(gpio40_high), None, i_ma, buf)
}

/// Writes `embassy-debug: ce off gpio40=<0|1>` and optional `i=`.
pub fn format_ce_off(
    gpio40_high: bool,
    i_ma: Option<i16>,
    buf: &mut [u8],
) -> Result<&str, FormatError> {
    write_ce("off", u8::from(gpio40_high), None, i_ma, buf)
}

/// Writes `embassy-debug: ce skip no-vbus`.
pub fn format_ce_skip(buf: &mut [u8]) -> Result<&str, FormatError> {
    write_into(buf, format_args!("{LOG_PREFIX}: ce skip no-vbus"))
}

fn write_ce<'a>(
    phase: &str,
    gpio40: u8,
    vbus: Option<u8>,
    i_ma: Option<i16>,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    match (vbus, i_ma) {
        (Some(vbus), Some(i_ma)) => write_into(
            buf,
            format_args!("{LOG_PREFIX}: ce {phase} gpio40={gpio40} vbus={vbus} i={i_ma}"),
        ),
        (Some(vbus), None) => write_into(
            buf,
            format_args!("{LOG_PREFIX}: ce {phase} gpio40={gpio40} vbus={vbus}"),
        ),
        (None, Some(i_ma)) => write_into(
            buf,
            format_args!("{LOG_PREFIX}: ce {phase} gpio40={gpio40} i={i_ma}"),
        ),
        (None, None) => write_into(
            buf,
            format_args!("{LOG_PREFIX}: ce {phase} gpio40={gpio40}"),
        ),
    }
}

/// Writes `embassy-debug: git=<hash> dirty=<0|1>` into `buf` without a trailing newline.
pub fn format_git<'a>(hash: &str, dirty: bool, buf: &'a mut [u8]) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!("{}: git={hash} dirty={}", LOG_PREFIX, u8::from(dirty)),
    )
}

/// Writes `event` into `buf` without a trailing newline.
pub fn format_event<'a>(event: &Event, buf: &'a mut [u8]) -> Result<&'a str, FormatError> {
    match *event {
        Event::Button {
            t_ms,
            gpio,
            down,
            source,
        } => format_button(t_ms, gpio, down, source, buf),
        Event::Gt911Status { t_ms, status } => write_into(
            buf,
            format_args!("{LOG_PREFIX}: t={t_ms} gt911 st={status:#04x}"),
        ),
        Event::Touch {
            t_ms,
            n,
            points,
            source,
        } => format_touch(t_ms, n, &points, source, buf),
        Event::Imu {
            t_ms,
            pose,
            x,
            y,
            z,
        } => {
            let imu = pose.map_or("none", ImuPose::as_str);
            write_into(
                buf,
                format_args!("{LOG_PREFIX}: t={t_ms} imu={imu} x={x} y={y} z={z}"),
            )
        }
        Event::Wifi { t_ms, n } => {
            write_into(buf, format_args!("{LOG_PREFIX}: t={t_ms} wifi n={n}"))
        }
        Event::Ble { t_ms, n } => write_into(buf, format_args!("{LOG_PREFIX}: t={t_ms} ble n={n}")),
        Event::Mic { t_ms, rms, peak } => write_into(
            buf,
            format_args!("{LOG_PREFIX}: t={t_ms} mic rms={rms} peak={peak}"),
        ),
        Event::Scene { t_ms, scene } => write_into(
            buf,
            format_args!("{}: t={t_ms} scene={}", LOG_PREFIX, scene.as_str()),
        ),
        Event::Overflow { t_ms, dropped } => {
            write_into(buf, format_args!("{LOG_PREFIX}: t={t_ms} drop={dropped}"))
        }
        Event::Sleeping { t_ms } => {
            write_into(buf, format_args!("{LOG_PREFIX}: t={t_ms} scene=sleeping"))
        }
        Event::PowerOff { t_ms } => {
            write_into(buf, format_args!("{LOG_PREFIX}: t={t_ms} poweroff"))
        }
        Event::Woke { t_ms } => write_into(buf, format_args!("{LOG_PREFIX}: t={t_ms} woke")),
        Event::Standby { t_ms } => write_into(buf, format_args!("{LOG_PREFIX}: t={t_ms} standby")),
        Event::Resumed { t_ms } => write_into(buf, format_args!("{LOG_PREFIX}: t={t_ms} resume")),
        #[cfg(feature = "pair")]
        Event::PairPin { t_ms, pin } => write_into(
            buf,
            format_args!("{LOG_PREFIX}: t={t_ms} pair pin={pin:06}"),
        ),
        #[cfg(feature = "pair")]
        Event::PairOk { t_ms } => write_into(buf, format_args!("{LOG_PREFIX}: t={t_ms} pair ok")),
        #[cfg(feature = "pair")]
        Event::PairFail { t_ms, why } => write_into(
            buf,
            format_args!("{}: t={t_ms} pair fail={}", LOG_PREFIX, why.as_str()),
        ),
        #[cfg(feature = "wifi")]
        Event::WifiSurvey {
            t_ms,
            count,
            ch1,
            ch6,
            ch11,
            other,
        } => write_into(
            buf,
            format_args!(
                "{LOG_PREFIX}: t={t_ms} wifi_survey count={count} ch1={ch1} ch6={ch6} ch11={ch11} other={other}"
            ),
        ),
        #[cfg(feature = "wifi")]
        Event::WifiAp {
            t_ms,
            active,
            clients,
        } => format_wifi_ap_event(t_ms, active, clients, buf),
        #[cfg(feature = "wifi")]
        Event::WifiHttp { t_ms, req } => format_wifi_http(t_ms, req, "/", buf),
        #[cfg(feature = "remote-debug")]
        Event::Snap { t_ms, op, nonce } => format_snap(t_ms, op, nonce, buf),
        #[cfg(feature = "remote-debug")]
        Event::TouchDrop { t_ms } => write_into(
            buf,
            format_args!("{LOG_PREFIX}: t={t_ms} touch drop src=syn"),
        ),
        #[cfg(feature = "remote-debug")]
        Event::RemoteReboot { t_ms } => write_into(
            buf,
            format_args!("{LOG_PREFIX}: t={t_ms} remote reboot"),
        ),
        Event::Target {
            t_ms,
            verb,
            id,
            kind,
            page_x,
            page_y,
            expect_x,
            expect_y,
            metric,
        } => format_target(
            TargetLine {
                t_ms,
                verb,
                id,
                kind,
                page_x,
                page_y,
                expect_x,
                expect_y,
                metric,
            },
            buf,
        ),
    }
}

/// `btn {gpio} {down|up}`, plus ` src=syn` on a synthetic edge when
/// `--features remote-debug` is on. Physical keys stay untagged.
fn format_button(
    t_ms: u32,
    gpio: u8,
    down: bool,
    source: TouchSource,
    buf: &mut [u8],
) -> Result<&str, FormatError> {
    let edge = if down { "down" } else { "up" };
    #[cfg(feature = "remote-debug")]
    if source == TouchSource::Synthetic {
        return write_into(
            buf,
            format_args!("{LOG_PREFIX}: t={t_ms} btn {gpio} {edge} src=syn"),
        );
    }
    let _ = source;
    write_into(
        buf,
        format_args!("{LOG_PREFIX}: t={t_ms} btn {gpio} {edge}"),
    )
}

/// Exact `snap` tokens from the remote-debug UART contract.
#[cfg(feature = "remote-debug")]
fn format_snap(t_ms: u32, op: SnapOp, nonce: u64, buf: &mut [u8]) -> Result<&str, FormatError> {
    match op {
        SnapOp::Get => write_into(
            buf,
            format_args!("{LOG_PREFIX}: t={t_ms} snap get nonce={nonce:#x}"),
        ),
        SnapOp::Retry => write_into(
            buf,
            format_args!("{LOG_PREFIX}: t={t_ms} snap retry nonce={nonce:#x}"),
        ),
        SnapOp::Busy { armed } => write_into(
            buf,
            format_args!("{LOG_PREFIX}: t={t_ms} snap busy nonce={nonce:#x} armed={armed:#x}"),
        ),
        SnapOp::Empty => write_into(
            buf,
            format_args!("{LOG_PREFIX}: t={t_ms} snap empty nonce={nonce:#x}"),
        ),
        SnapOp::GetZero => write_into(buf, format_args!("{LOG_PREFIX}: t={t_ms} snap get zero")),
        SnapOp::Ack => write_into(
            buf,
            format_args!("{LOG_PREFIX}: t={t_ms} snap ack nonce={nonce:#x}"),
        ),
        SnapOp::AckMiss { armed } => write_into(
            buf,
            format_args!("{LOG_PREFIX}: t={t_ms} snap ack miss nonce={nonce:#x} armed={armed:#x}"),
        ),
        SnapOp::AckStale => write_into(
            buf,
            format_args!("{LOG_PREFIX}: t={t_ms} snap ack stale nonce={nonce:#x}"),
        ),
        SnapOp::AckZero => write_into(buf, format_args!("{LOG_PREFIX}: t={t_ms} snap ack zero")),
        SnapOp::Clear => write_into(buf, format_args!("{LOG_PREFIX}: t={t_ms} snap clear")),
    }
}

/// Writes `wifi_ap state=active|stopped` plus the fixed demo SSID.
///
/// Active also prints `pass=` and `ip=`. Never a station MAC.
#[cfg(feature = "wifi")]
fn format_wifi_ap_event(
    t_ms: u32,
    active: bool,
    clients: u16,
    buf: &mut [u8],
) -> Result<&str, FormatError> {
    if active {
        write_into(
            buf,
            format_args!(
                "{LOG_PREFIX}: t={t_ms} wifi_ap state=active ssid={AP_SSID} pass={AP_PASSWORD} ip={AP_IP_STR} clients={clients}"
            ),
        )
    } else {
        write_into(
            buf,
            format_args!("{LOG_PREFIX}: t={t_ms} wifi_ap state=stopped ssid={AP_SSID}"),
        )
    }
}

/// Writes `embassy-debug: t=<ms> wifi_http req=<n> path=<path>`.
///
/// `path` is already sanitized. Never a MAC.
#[cfg(feature = "wifi")]
pub fn format_wifi_http<'a>(
    t_ms: u32,
    req: u32,
    path: &str,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!("{LOG_PREFIX}: t={t_ms} wifi_http req={req} path={path}"),
    )
}

/// Writes `embassy-debug: sleeping` (MCU about to `sleep_deep`).
pub fn format_sleeping(buf: &mut [u8]) -> Result<&str, FormatError> {
    write_into(buf, format_args!("{LOG_PREFIX}: sleeping"))
}

/// Writes `embassy-debug: poweroff` (latch about to drop).
pub fn format_poweroff(buf: &mut [u8]) -> Result<&str, FormatError> {
    write_into(buf, format_args!("{LOG_PREFIX}: poweroff"))
}

/// Integer RMS and peak of a PCM window. Empty window is `(0, 0)`.
#[must_use]
pub fn pcm_energy(samples: &[i16]) -> (u32, u32) {
    if samples.is_empty() {
        return (0, 0);
    }
    let mut sum_sq: u64 = 0;
    let mut peak: u32 = 0;
    for &sample in samples {
        let abs = u32::from(sample.unsigned_abs());
        if abs > peak {
            peak = abs;
        }
        sum_sq += u64::from(abs) * u64::from(abs);
    }
    let mean_sq = sum_sq / samples.len() as u64;
    (isqrt_u64(mean_sq) as u32, peak)
}

/// Header before a PCM dump (`mic pcm hz=… n=…`).
pub fn format_mic_pcm_header(
    t_ms: u32,
    hz: u32,
    n: usize,
    buf: &mut [u8],
) -> Result<&str, FormatError> {
    write_into(
        buf,
        format_args!("{LOG_PREFIX}: t={t_ms} mic pcm hz={hz} n={n}"),
    )
}

/// Sanitize an SSID or BLE local name for UART. ASCII printable except
/// `=` and space become `_`; longer labels are truncated. Never a MAC.
#[must_use]
pub fn sanitize_radio_label<'a>(raw: &[u8], out: &'a mut [u8; RADIO_LABEL_MAX]) -> &'a str {
    let mut n = 0;
    for &byte in raw {
        if n == RADIO_LABEL_MAX {
            break;
        }
        out[n] = if byte.is_ascii_graphic() && byte != b'=' {
            byte
        } else {
            b'_'
        };
        n += 1;
    }
    // Empty or all-replaced still prints `?` so the line is visible.
    if n == 0 {
        out[0] = b'?';
        n = 1;
    }
    str::from_utf8(&out[..n]).unwrap_or("?")
}

/// One Wi-Fi AP (`wifi ssid=… rssi=…`). `ssid` is already sanitized.
pub fn format_wifi_ssid<'a>(
    t_ms: u32,
    ssid: &str,
    rssi: i8,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!("{LOG_PREFIX}: t={t_ms} wifi ssid={ssid} rssi={rssi}"),
    )
}

/// One BLE advertisement (`ble name=… rssi=…`). `name` is already sanitized.
/// No address field.
pub fn format_ble_name<'a>(
    t_ms: u32,
    name: &str,
    rssi: i8,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    write_into(
        buf,
        format_args!("{LOG_PREFIX}: t={t_ms} ble name={name} rssi={rssi}"),
    )
}

/// One row of signed i16 samples (`pcm <offset> s0 s1 …`).
pub fn format_mic_pcm_row<'a>(
    offset: usize,
    samples: &[i16],
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    let pos = {
        let mut writer = SliceWriter { buf, pos: 0 };
        writer
            .write_fmt(format_args!("{LOG_PREFIX}: pcm {offset:03}"))
            .map_err(|_| FormatError::Truncated)?;
        for sample in samples {
            writer
                .write_fmt(format_args!(" {sample}"))
                .map_err(|_| FormatError::Truncated)?;
        }
        writer.pos
    };
    str::from_utf8(&buf[..pos]).map_err(|_| FormatError::Truncated)
}

const fn isqrt_u64(value: u64) -> u64 {
    if value == 0 {
        return 0;
    }
    let mut x = value;
    let mut y = x.div_ceil(2);
    while y < x {
        x = y;
        y = (x + value / x) / 2;
    }
    x
}

fn format_touch<'a>(
    t_ms: u32,
    n: u8,
    points: &[TouchPoint; MAX_TOUCH_POINTS],
    source: TouchSource,
    buf: &'a mut [u8],
) -> Result<&'a str, FormatError> {
    let n = core::cmp::min(n as usize, MAX_TOUCH_POINTS);
    let line = match n {
        0 => write_into(buf, format_args!("{LOG_PREFIX}: t={t_ms} touch n=0")),
        1 => write_into(
            buf,
            format_args!(
                "{LOG_PREFIX}: t={t_ms} touch n=1 p0={},{}",
                points[0].x, points[0].y
            ),
        ),
        2 => write_into(
            buf,
            format_args!(
                "{LOG_PREFIX}: t={t_ms} touch n=2 p0={},{} p1={},{}",
                points[0].x, points[0].y, points[1].x, points[1].y
            ),
        ),
        3 => write_into(
            buf,
            format_args!(
                "{LOG_PREFIX}: t={t_ms} touch n=3 p0={},{} p1={},{} p2={},{}",
                points[0].x, points[0].y, points[1].x, points[1].y, points[2].x, points[2].y
            ),
        ),
        4 => write_into(
            buf,
            format_args!(
                "{LOG_PREFIX}: t={t_ms} touch n=4 p0={},{} p1={},{} p2={},{} p3={},{}",
                points[0].x,
                points[0].y,
                points[1].x,
                points[1].y,
                points[2].x,
                points[2].y,
                points[3].x,
                points[3].y
            ),
        ),
        _ => write_into(
            buf,
            format_args!(
                "{LOG_PREFIX}: t={t_ms} touch n=5 p0={},{} p1={},{} p2={},{} p3={},{} p4={},{}",
                points[0].x,
                points[0].y,
                points[1].x,
                points[1].y,
                points[2].x,
                points[2].y,
                points[3].x,
                points[3].y,
                points[4].x,
                points[4].y
            ),
        ),
    }?;
    #[cfg(feature = "remote-debug")]
    {
        let mut prefix = [0u8; LINE_CAPACITY];
        let n = line.len();
        prefix[..n].copy_from_slice(line.as_bytes());
        let prefix = str::from_utf8(&prefix[..n]).map_err(|_| FormatError::Truncated)?;
        append_src_token(buf, prefix, source.as_uart_token())
    }
    #[cfg(not(feature = "remote-debug"))]
    {
        let _ = source;
        Ok(line)
    }
}

/// Append ` src=phys` / `src=syn` after a default-image touch line.
#[cfg(feature = "remote-debug")]
fn append_src_token<'a>(
    buf: &'a mut [u8],
    prefix: &str,
    token: &str,
) -> Result<&'a str, FormatError> {
    write_into(buf, format_args!("{prefix} src={token}"))
}

pub(crate) fn write_into<'a>(
    buf: &'a mut [u8],
    args: fmt::Arguments<'_>,
) -> Result<&'a str, FormatError> {
    let mut tmp = [0u8; LINE_CAPACITY];
    let pos = {
        let mut writer = SliceWriter {
            buf: &mut tmp,
            pos: 0,
        };
        writer.write_fmt(args).map_err(|_| FormatError::Truncated)?;
        writer.pos
    };
    if pos > buf.len() {
        return Err(FormatError::Truncated);
    }
    buf[..pos].copy_from_slice(&tmp[..pos]);
    str::from_utf8(&buf[..pos]).map_err(|_| FormatError::Truncated)
}

struct SliceWriter<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl Write for SliceWriter<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let rest = self.buf.len().saturating_sub(self.pos);
        if s.len() > rest {
            return Err(fmt::Error);
        }
        self.buf[self.pos..self.pos + s.len()].copy_from_slice(s.as_bytes());
        self.pos += s.len();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use std::string::String;

    fn line(event: &Event) -> String {
        let mut buf = [0u8; LINE_CAPACITY];
        String::from(format_event(event, &mut buf).unwrap())
    }

    /// Default-image `touch` text, plus ` src=` when the crate feature is on.
    fn with_src(base: &str, source: TouchSource) -> String {
        #[cfg(feature = "remote-debug")]
        {
            use std::format;
            format!("{base} src={}", source.as_uart_token())
        }
        #[cfg(not(feature = "remote-debug"))]
        {
            let _ = source;
            String::from(base)
        }
    }

    #[test]
    fn boot_lines_match_the_agreed_shape() {
        let mut buf = [0u8; LATCHED_CAPACITY];
        assert_eq!(format_latched(&mut buf).unwrap(), "embassy-debug: latched");
        let mut buf = [0u8; GIT_CAPACITY];
        assert_eq!(
            format_git("deadbeef", false, &mut buf).unwrap(),
            "embassy-debug: git=deadbeef dirty=0"
        );
    }

    #[test]
    fn button_lines_include_the_timestamp() {
        assert_eq!(
            line(&Event::Button {
                t_ms: 1204,
                gpio: 4,
                down: true,
                source: TouchSource::Physical,
            }),
            "embassy-debug: t=1204 btn 4 down"
        );
        assert_eq!(
            line(&Event::Button {
                t_ms: 1410,
                gpio: 4,
                down: false,
                source: TouchSource::Physical,
            }),
            "embassy-debug: t=1410 btn 4 up"
        );
    }

    #[test]
    fn gt911_status_is_a_read_only_hex_byte() {
        assert_eq!(
            line(&Event::Gt911Status {
                t_ms: 2100,
                status: 0x00,
            }),
            "embassy-debug: t=2100 gt911 st=0x00"
        );
        assert_eq!(
            line(&Event::Gt911Status {
                t_ms: 2180,
                status: 0x81,
            }),
            "embassy-debug: t=2180 gt911 st=0x81"
        );
    }

    #[test]
    fn touch_zero_contacts_omits_points() {
        assert_eq!(
            line(&Event::Touch {
                t_ms: 2180,
                n: 0,
                points: [TouchPoint::default(); MAX_TOUCH_POINTS],
                source: TouchSource::Physical,
            }),
            with_src("embassy-debug: t=2180 touch n=0", TouchSource::Physical)
        );
    }

    #[test]
    fn touch_one_point_matches_the_agreed_shape() {
        let mut points = [TouchPoint::default(); MAX_TOUCH_POINTS];
        points[0] = TouchPoint { x: 123, y: 456 };
        assert_eq!(
            line(&Event::Touch {
                t_ms: 2100,
                n: 1,
                points,
                source: TouchSource::Physical,
            }),
            with_src(
                "embassy-debug: t=2100 touch n=1 p0=123,456",
                TouchSource::Physical
            )
        );
    }

    #[cfg(not(feature = "remote-debug"))]
    #[test]
    fn default_touch_line_omits_src() {
        let mut points = [TouchPoint::default(); MAX_TOUCH_POINTS];
        points[0] = TouchPoint { x: 123, y: 456 };
        let text = line(&Event::Touch {
            t_ms: 2100,
            n: 1,
            points,
            source: TouchSource::Physical,
        });
        assert_eq!(text, "embassy-debug: t=2100 touch n=1 p0=123,456");
        assert!(!text.contains("src="));
    }

    #[cfg(not(feature = "remote-debug"))]
    #[test]
    fn default_button_line_omits_src() {
        let text = line(&Event::Button {
            t_ms: 1204,
            gpio: 4,
            down: true,
            source: TouchSource::Synthetic,
        });
        assert_eq!(text, "embassy-debug: t=1204 btn 4 down");
        assert!(!text.contains("src="));
    }

    #[cfg(feature = "remote-debug")]
    #[test]
    fn remote_debug_button_appends_src_only_on_synthetic() {
        assert_eq!(
            line(&Event::Button {
                t_ms: 1204,
                gpio: 4,
                down: true,
                source: TouchSource::Physical,
            }),
            "embassy-debug: t=1204 btn 4 down"
        );
        assert_eq!(
            line(&Event::Button {
                t_ms: 1204,
                gpio: 4,
                down: true,
                source: TouchSource::Synthetic,
            }),
            "embassy-debug: t=1204 btn 4 down src=syn"
        );
        assert_eq!(
            line(&Event::Button {
                t_ms: 1410,
                gpio: 6,
                down: false,
                source: TouchSource::Synthetic,
            }),
            "embassy-debug: t=1410 btn 6 up src=syn"
        );
    }

    #[cfg(feature = "remote-debug")]
    #[test]
    fn remote_debug_snap_and_touch_drop_match_the_agreed_shape() {
        assert_eq!(
            line(&Event::Snap {
                t_ms: 9,
                op: SnapOp::Get,
                nonce: 0xab,
            }),
            "embassy-debug: t=9 snap get nonce=0xab"
        );
        assert_eq!(
            line(&Event::Snap {
                t_ms: 9,
                op: SnapOp::Retry,
                nonce: 0xab,
            }),
            "embassy-debug: t=9 snap retry nonce=0xab"
        );
        assert_eq!(
            line(&Event::Snap {
                t_ms: 9,
                op: SnapOp::Busy { armed: 0x11 },
                nonce: 0x22,
            }),
            "embassy-debug: t=9 snap busy nonce=0x22 armed=0x11"
        );
        assert_eq!(
            line(&Event::Snap {
                t_ms: 9,
                op: SnapOp::Empty,
                nonce: 0xab,
            }),
            "embassy-debug: t=9 snap empty nonce=0xab"
        );
        assert_eq!(
            line(&Event::Snap {
                t_ms: 9,
                op: SnapOp::GetZero,
                nonce: 0,
            }),
            "embassy-debug: t=9 snap get zero"
        );
        assert_eq!(
            line(&Event::Snap {
                t_ms: 9,
                op: SnapOp::Ack,
                nonce: 0xab,
            }),
            "embassy-debug: t=9 snap ack nonce=0xab"
        );
        assert_eq!(
            line(&Event::Snap {
                t_ms: 9,
                op: SnapOp::AckMiss { armed: 0x11 },
                nonce: 0x22,
            }),
            "embassy-debug: t=9 snap ack miss nonce=0x22 armed=0x11"
        );
        assert_eq!(
            line(&Event::Snap {
                t_ms: 9,
                op: SnapOp::AckStale,
                nonce: 0xab,
            }),
            "embassy-debug: t=9 snap ack stale nonce=0xab"
        );
        assert_eq!(
            line(&Event::Snap {
                t_ms: 9,
                op: SnapOp::AckZero,
                nonce: 0,
            }),
            "embassy-debug: t=9 snap ack zero"
        );
        assert_eq!(
            line(&Event::Snap {
                t_ms: 9,
                op: SnapOp::Clear,
                nonce: 0,
            }),
            "embassy-debug: t=9 snap clear"
        );
        assert_eq!(
            line(&Event::TouchDrop { t_ms: 9 }),
            "embassy-debug: t=9 touch drop src=syn"
        );
        assert_eq!(
            line(&Event::RemoteReboot { t_ms: 9 }),
            "embassy-debug: t=9 remote reboot"
        );
        let mut buf = [0u8; LINE_CAPACITY];
        let text = format_event(
            &Event::Snap {
                t_ms: u32::MAX,
                op: SnapOp::Busy { armed: u64::MAX },
                nonce: u64::MAX,
            },
            &mut buf,
        )
        .unwrap();
        assert!(text.len() < LINE_CAPACITY);
    }

    #[cfg(feature = "remote-debug")]
    #[test]
    fn remote_debug_touch_appends_src() {
        let mut points = [TouchPoint::default(); MAX_TOUCH_POINTS];
        points[0] = TouchPoint { x: 123, y: 456 };
        assert_eq!(
            line(&Event::Touch {
                t_ms: 2100,
                n: 1,
                points,
                source: TouchSource::Physical,
            }),
            "embassy-debug: t=2100 touch n=1 p0=123,456 src=phys"
        );
        assert_eq!(
            line(&Event::Touch {
                t_ms: 2100,
                n: 1,
                points,
                source: TouchSource::Synthetic,
            }),
            "embassy-debug: t=2100 touch n=1 p0=123,456 src=syn"
        );
    }

    #[test]
    fn physical_and_synthetic_share_the_seeed_wifi_hit() {
        use seeed_reterminal_sticky::display::{screen_to_framebuffer, PageRotation};
        use seeed_reterminal_sticky::view::View;

        let rotation = PageRotation::Portrait0;
        let view = View::from_hold(rotation);
        let (fx, fy) = screen_to_framebuffer(679, 189).expect("on panel");
        let phys = view.align_touch(TouchSample::new(TouchSource::Physical, fx, fy));
        let syn = view.align_touch(TouchSample::new(TouchSource::Synthetic, fx, fy));
        assert_eq!(phys, syn);
        let (px, py) = phys.expect("in page");
        assert!((50..430).contains(&px));
        assert!((650..740).contains(&py));
    }

    #[test]
    fn imu_none_still_prints_the_sample() {
        assert_eq!(
            line(&Event::Imu {
                t_ms: 5000,
                pose: None,
                x: 800,
                y: 400,
                z: 200,
            }),
            "embassy-debug: t=5000 imu=none x=800 y=400 z=200"
        );
        assert_eq!(
            line(&Event::Imu {
                t_ms: 5000,
                pose: Some(ImuPose::FaceUp),
                x: 12,
                y: -30,
                z: 16300,
            }),
            "embassy-debug: t=5000 imu=FaceUp x=12 y=-30 z=16300"
        );
    }

    #[test]
    fn imu_period_is_five_seconds() {
        assert_eq!(IMU_REPORT_SECS, 5);
    }

    #[test]
    fn sd_identify_lines_omit_a_card_serial() {
        let mut buf = [0u8; LINE_CAPACITY];
        assert_eq!(
            format_sd_cd(true, &mut buf).unwrap(),
            "embassy-debug: sd cd=0"
        );
        assert_eq!(
            format_sd_cd(false, &mut buf).unwrap(),
            "embassy-debug: sd cd=1"
        );
        assert_eq!(
            format_sd_none("empty", &mut buf).unwrap(),
            "embassy-debug: sd none empty"
        );
        assert_eq!(
            format_sd_id(400_000, "sdhc", 0x03, "SC16G", &mut buf).unwrap(),
            "embassy-debug: sd hz=400000 type=sdhc mid=0x03 name=SC16G"
        );
        assert!(!format_sd_id(400_000, "sdhc", 0x03, "SC16G", &mut buf)
            .unwrap()
            .contains("serial"));
        assert_eq!(
            format_sd_ack(10_000_000, true, &mut buf).unwrap(),
            "embassy-debug: sd hz=10000000 ack"
        );
        assert_eq!(
            format_sd_ack(20_000_000, false, &mut buf).unwrap(),
            "embassy-debug: sd hz=20000000 nak"
        );
        assert_eq!(
            format_sd_vol(0, &mut buf).unwrap(),
            "embassy-debug: sd vol=0"
        );
        assert_eq!(
            format_sd_dir(2, &mut buf).unwrap(),
            "embassy-debug: sd dir n=2"
        );
        assert_eq!(
            format_sd_ent("FOO.TXT", Some(12), &mut buf).unwrap(),
            "embassy-debug: sd ent name=FOO.TXT bytes=12"
        );
        assert_eq!(
            format_sd_ent("BAR", None, &mut buf).unwrap(),
            "embassy-debug: sd ent name=BAR dir"
        );
        assert_eq!(
            format_sd_read("FOO.TXT", 12, &mut buf).unwrap(),
            "embassy-debug: sd read name=FOO.TXT n=12"
        );
    }

    #[test]
    fn charge_lines_match_the_agreed_shape() {
        let mut buf = [0u8; LINE_CAPACITY];
        assert_eq!(
            format_ce_parked(true, true, Some(0), &mut buf).unwrap(),
            "embassy-debug: ce parked gpio40=1 vbus=1 i=0"
        );
        assert_eq!(
            format_ce_parked(true, false, None, &mut buf).unwrap(),
            "embassy-debug: ce parked gpio40=1 vbus=0"
        );
        assert_eq!(
            format_ce_on(false, Some(-12), &mut buf).unwrap(),
            "embassy-debug: ce on gpio40=0 i=-12"
        );
        assert_eq!(
            format_ce_off(true, Some(4), &mut buf).unwrap(),
            "embassy-debug: ce off gpio40=1 i=4"
        );
        assert_eq!(
            format_ce_skip(&mut buf).unwrap(),
            "embassy-debug: ce skip no-vbus"
        );
        assert_eq!(CHARGE_PULSE_MS, 2000);
        assert_eq!(CHARGE_SETTLE_MS, 200);
    }

    #[test]
    fn radio_lines_match_the_agreed_shape() {
        assert_eq!(
            line(&Event::Wifi { t_ms: 1204, n: 3 }),
            "embassy-debug: t=1204 wifi n=3"
        );
        assert_eq!(
            line(&Event::Ble { t_ms: 1204, n: 2 }),
            "embassy-debug: t=1204 ble n=2"
        );
        let mut buf = [0u8; LINE_CAPACITY];
        assert_eq!(
            format_wifi_ssid(1204, "Home", -42, &mut buf).unwrap(),
            "embassy-debug: t=1204 wifi ssid=Home rssi=-42"
        );
        assert_eq!(
            format_ble_name(1204, "Phone", -70, &mut buf).unwrap(),
            "embassy-debug: t=1204 ble name=Phone rssi=-70"
        );
        assert_eq!(RADIO_REPORT_SECS, 10);
        assert_eq!(RADIO_LABEL_MAX, 24);
        let mut label = [0u8; RADIO_LABEL_MAX];
        assert_eq!(
            sanitize_radio_label(b"Home Net=1", &mut label),
            "Home_Net_1"
        );
        assert_eq!(sanitize_radio_label(b"", &mut label), "?");
        let text = format_wifi_ssid(1, "Home", -1, &mut buf).unwrap();
        let lower = text.to_ascii_lowercase();
        assert!(!lower.contains("mac"));
        assert!(!lower.contains("bssid"));
    }

    #[test]
    fn mic_line_matches_the_agreed_shape() {
        assert_eq!(
            line(&Event::Mic {
                t_ms: 1204,
                rms: 12,
                peak: 40,
            }),
            "embassy-debug: t=1204 mic rms=12 peak=40"
        );
        assert_eq!(MIC_REPORT_MS, 250);
        assert_eq!(PCM_WINDOW_SAMPLES, 256);
        assert_eq!(PCM_ROW_SAMPLES, 16);
        assert_eq!(BUZZER_TONE_HZ, 1000);
        assert_eq!(BUZZER_TONE_MS, 400);
        assert_eq!(BUZZER_CHIRP_MS, 80);
        assert_eq!(PCM_DUMP_NO_TONE_HZ, 0);
        assert_eq!(TONE_DUMP_WINDOWS, 2);
    }

    #[test]
    fn mic_pcm_dump_lines_match_the_agreed_shape() {
        let mut buf = [0u8; LINE_CAPACITY];
        assert_eq!(
            format_mic_pcm_header(1204, 1000, 256, &mut buf).unwrap(),
            "embassy-debug: t=1204 mic pcm hz=1000 n=256"
        );
        assert_eq!(
            format_mic_pcm_header(1204, PCM_DUMP_NO_TONE_HZ, 256, &mut buf).unwrap(),
            "embassy-debug: t=1204 mic pcm hz=0 n=256"
        );
        let row = [120i16, -30, 400, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        assert_eq!(
            format_mic_pcm_row(0, &row, &mut buf).unwrap(),
            "embassy-debug: pcm 000 120 -30 400 0 1 2 3 4 5 6 7 8 9 10 11 12"
        );
    }

    #[test]
    fn pcm_energy_is_rms_and_peak() {
        assert_eq!(pcm_energy(&[]), (0, 0));
        assert_eq!(pcm_energy(&[0, 0, 0, 0]), (0, 0));
        assert_eq!(pcm_energy(&[3, -4]), (3, 4));
        assert_eq!(pcm_energy(&[i16::MIN]), (32768, 32768));
    }

    #[test]
    fn scene_wraps_in_both_directions() {
        assert_eq!(Scene::Splash.next(), Scene::Shapes);
        assert_eq!(Scene::Legend.next(), Scene::Tones);
        #[cfg(all(not(feature = "pair"), not(feature = "wifi")))]
        assert_eq!(Scene::Tones.next(), Scene::Targets);
        #[cfg(all(not(feature = "pair"), not(feature = "wifi")))]
        assert_eq!(Scene::Targets.next(), Scene::Splash);
        #[cfg(all(not(feature = "pair"), not(feature = "wifi")))]
        assert_eq!(Scene::Splash.prev(), Scene::Targets);
        #[cfg(all(feature = "pair", not(feature = "wifi")))]
        assert_eq!(Scene::Tones.next(), Scene::Pair);
        #[cfg(all(feature = "pair", not(feature = "wifi")))]
        assert_eq!(Scene::Pair.next(), Scene::Targets);
        #[cfg(all(feature = "pair", not(feature = "wifi")))]
        assert_eq!(Scene::Targets.next(), Scene::Splash);
        #[cfg(all(feature = "pair", not(feature = "wifi")))]
        assert_eq!(Scene::Splash.prev(), Scene::Targets);
        #[cfg(all(feature = "pair", not(feature = "wifi")))]
        assert_eq!(Scene::Targets.prev(), Scene::Pair);
        #[cfg(all(feature = "pair", not(feature = "wifi")))]
        assert_eq!(Scene::Pair.prev(), Scene::Tones);
        #[cfg(all(feature = "pair", feature = "wifi"))]
        assert_eq!(Scene::Tones.next(), Scene::Pair);
        #[cfg(all(feature = "pair", feature = "wifi"))]
        assert_eq!(Scene::Pair.next(), Scene::WifiSurvey);
        #[cfg(all(feature = "pair", feature = "wifi"))]
        assert_eq!(Scene::WifiSurvey.next(), Scene::WifiAp);
        #[cfg(all(feature = "pair", feature = "wifi"))]
        assert_eq!(Scene::WifiAp.next(), Scene::Targets);
        #[cfg(all(feature = "pair", feature = "wifi"))]
        assert_eq!(Scene::Targets.next(), Scene::Splash);
        #[cfg(all(feature = "pair", feature = "wifi"))]
        assert_eq!(Scene::Splash.prev(), Scene::Targets);
        #[cfg(all(feature = "pair", feature = "wifi"))]
        assert_eq!(Scene::Targets.prev(), Scene::WifiAp);
        #[cfg(all(feature = "pair", feature = "wifi"))]
        assert_eq!(Scene::WifiSurvey.prev(), Scene::Pair);
        #[cfg(all(not(feature = "pair"), feature = "wifi"))]
        assert_eq!(Scene::Tones.next(), Scene::WifiSurvey);
        #[cfg(all(not(feature = "pair"), feature = "wifi"))]
        assert_eq!(Scene::WifiAp.next(), Scene::Targets);
        #[cfg(all(not(feature = "pair"), feature = "wifi"))]
        assert_eq!(Scene::Targets.next(), Scene::Splash);
        #[cfg(all(not(feature = "pair"), feature = "wifi"))]
        assert_eq!(Scene::Splash.prev(), Scene::Targets);
        assert_eq!(
            line(&Event::Scene {
                t_ms: 9,
                scene: Scene::Shapes,
            }),
            "embassy-debug: t=9 scene=shapes"
        );
        assert_eq!(
            line(&Event::Scene {
                t_ms: 11,
                scene: Scene::Tones,
            }),
            "embassy-debug: t=11 scene=tones"
        );
        assert_eq!(
            line(&Event::Scene {
                t_ms: 13,
                scene: Scene::Targets,
            }),
            "embassy-debug: t=13 scene=targets"
        );
        assert_eq!(
            line(&Event::Target {
                t_ms: 15,
                verb: TargetVerb::Loop,
                id: 0,
                kind: TargetKind::Dot,
                page_x: 0,
                page_y: 0,
                expect_x: 0,
                expect_y: 0,
                metric: 0,
            }),
            "embassy-debug: t=15 target loop"
        );
    }

    #[test]
    fn page_up_holds_classify_standby_then_sleep_and_resume() {
        assert_eq!(PAGE_UP_STANDBY_MS, 2_000);
        assert_eq!(PAGE_UP_SLEEP_MS, 5_000);
        assert_eq!(PAGE_UP_RESUME_MS, 1_000);
        assert_eq!(classify_page_up_hold(20, true), PageUpHold::Waiting);
        assert_eq!(classify_page_up_hold(20, false), PageUpHold::Short);
        assert_eq!(
            classify_page_up_hold(PAGE_UP_STANDBY_MS, true),
            PageUpHold::RequestStandby
        );
        assert_eq!(
            classify_page_up_hold(PAGE_UP_STANDBY_MS + 20, false),
            PageUpHold::RequestStandby
        );
        assert_eq!(
            classify_page_up_hold(PAGE_UP_SLEEP_MS, true),
            PageUpHold::RequestSleep
        );
        assert_eq!(
            classify_standby_exit_hold(20, true),
            StandbyExitHold::Waiting
        );
        assert_eq!(
            classify_standby_exit_hold(20, false),
            StandbyExitHold::Abort
        );
        assert_eq!(
            classify_standby_exit_hold(PAGE_UP_RESUME_MS, true),
            StandbyExitHold::Waiting
        );
        assert_eq!(
            classify_standby_exit_hold(PAGE_UP_RESUME_MS, false),
            StandbyExitHold::Resume
        );
        assert_eq!(
            classify_standby_exit_hold(PAGE_UP_RESUME_MS + 20, false),
            StandbyExitHold::Resume
        );
        assert_eq!(
            classify_standby_exit_hold(PAGE_UP_SLEEP_MS, true),
            StandbyExitHold::RequestSleep
        );
        assert_eq!(classify_resume_hold(20, true), ResumeHold::Waiting);
        assert_eq!(classify_resume_hold(20, false), ResumeHold::Abort);
        assert_eq!(
            classify_resume_hold(PAGE_UP_RESUME_MS, true),
            ResumeHold::Ready
        );
    }

    #[test]
    fn page_down_holds_classify_short_and_power_off() {
        assert_eq!(PAGE_DOWN_POWER_OFF_MS, 5_000);
        assert_eq!(classify_power_off_hold(20, true), PowerOffHold::Waiting);
        assert_eq!(classify_power_off_hold(20, false), PowerOffHold::Short);
        assert_eq!(
            classify_power_off_hold(PAGE_DOWN_POWER_OFF_MS, true),
            PowerOffHold::RequestPowerOff
        );
        assert_eq!(
            classify_power_off_hold(PAGE_DOWN_POWER_OFF_MS, false),
            PowerOffHold::RequestPowerOff
        );
    }

    #[test]
    fn scene_persist_round_trips() {
        for scene in Scene::ALL {
            assert_eq!(Scene::from_persist_byte(scene.persist_byte()), Some(scene));
        }
        assert_eq!(Scene::from_persist_byte(9), None);
    }

    /// Splash may reprint UART `pair pin=`; glass digits are pair-card only.
    #[test]
    fn splash_persist_is_not_the_pair_card() {
        assert_eq!(Scene::Splash.persist_byte(), 0);
        assert!(Scene::Splash.pair_pin_reprint());
        assert_eq!(Scene::Targets.persist_byte(), 7);
    }

    /// MCP `scene=` is [`Scene::persist_byte`]. Cards an agent can name
    /// from a page PNG without a UART listen.
    #[test]
    fn mcp_scene_tokens_match_persist_and_uart() {
        assert_eq!(Scene::Splash.persist_byte(), 0);
        assert_eq!(Scene::Splash.as_str(), "splash");
        assert_eq!(Scene::Shapes.persist_byte(), 1);
        assert_eq!(Scene::Shapes.as_str(), "shapes");
        assert_eq!(Scene::Legend.persist_byte(), 2);
        assert_eq!(Scene::Legend.as_str(), "legend");
        assert_eq!(Scene::Tones.persist_byte(), 3);
        assert_eq!(Scene::Tones.as_str(), "tones");
        assert_eq!(Scene::Targets.persist_byte(), 7);
        assert_eq!(Scene::Targets.as_str(), "targets");
    }

    #[test]
    fn splash_reprints_pair_pin_and_shapes_do_not() {
        assert!(Scene::Splash.pair_pin_reprint());
        assert!(!Scene::Shapes.pair_pin_reprint());
    }

    #[cfg(feature = "pair")]
    #[test]
    fn pair_card_reprints_pair_pin() {
        assert!(Scene::Pair.pair_pin_reprint());
    }

    #[test]
    fn sleep_and_wake_lines_match_the_agreed_shape() {
        assert_eq!(
            line(&Event::Sleeping { t_ms: 9 }),
            "embassy-debug: t=9 scene=sleeping"
        );
        assert_eq!(line(&Event::Woke { t_ms: 11 }), "embassy-debug: t=11 woke");
        assert_eq!(
            line(&Event::Standby { t_ms: 13 }),
            "embassy-debug: t=13 standby"
        );
        assert_eq!(
            line(&Event::Resumed { t_ms: 15 }),
            "embassy-debug: t=15 resume"
        );
        assert_eq!(
            line(&Event::PowerOff { t_ms: 17 }),
            "embassy-debug: t=17 poweroff"
        );
        let mut buf = [0u8; LINE_CAPACITY];
        assert_eq!(
            format_sleeping(&mut buf).unwrap(),
            "embassy-debug: sleeping"
        );
        assert_eq!(
            format_poweroff(&mut buf).unwrap(),
            "embassy-debug: poweroff"
        );
    }

    #[test]
    fn overflow_reports_how_many_were_dropped() {
        assert_eq!(
            line(&Event::Overflow {
                t_ms: 10,
                dropped: 3,
            }),
            "embassy-debug: t=10 drop=3"
        );
    }

    #[test]
    fn worst_case_touch_fits_the_reserved_buffer() {
        let points = [TouchPoint {
            x: u16::MAX,
            y: u16::MAX,
        }; MAX_TOUCH_POINTS];
        let mut buf = [0u8; LINE_CAPACITY];
        let text = format_event(
            &Event::Touch {
                t_ms: u32::MAX,
                n: 5,
                points,
                source: TouchSource::Physical,
            },
            &mut buf,
        )
        .unwrap();
        assert!(text.len() < LINE_CAPACITY);
        assert!(text.starts_with("embassy-debug:"));
    }

    #[test]
    fn touch_capacity_matches_the_board_crate() {
        assert_eq!(
            MAX_TOUCH_POINTS,
            seeed_reterminal_sticky::touch::MAX_TOUCH_POINTS as usize
        );
        assert_eq!(
            seeed_reterminal_sticky::touch::STATUS_HEARTBEAT,
            seeed_reterminal_sticky::touch::StatusHeartbeat::EverySecs(10)
        );
    }

    #[test]
    fn a_short_buffer_is_an_error_not_a_clipped_prefix() {
        let mut buf = [0u8; 8];
        assert_eq!(
            format_event(
                &Event::Button {
                    t_ms: 1,
                    gpio: 4,
                    down: true,
                    source: TouchSource::Physical,
                },
                &mut buf
            ),
            Err(FormatError::Truncated)
        );
        assert_eq!(&buf, &[0; 8]);
    }

    #[test]
    fn lines_have_no_identifier_fields() {
        let text = line(&Event::Imu {
            t_ms: 1,
            pose: Some(ImuPose::Landscape180),
            x: -1,
            y: -2,
            z: -3,
        });
        let lower = text.to_ascii_lowercase();
        assert!(!lower.contains("serial"));
        assert!(!lower.contains("mac"));
    }

    #[cfg(feature = "pair")]
    #[test]
    fn pair_lines_match_the_agreed_shape() {
        assert_eq!(PAIR_ADV_NAME, "sticky-rs");
        assert_eq!(PAIR_FAIL_HOLD_MS, 4000);
        assert_eq!(
            line(&Event::PairPin {
                t_ms: 1204,
                pin: 42,
            }),
            "embassy-debug: t=1204 pair pin=000042"
        );
        assert_eq!(
            line(&Event::PairOk { t_ms: 1204 }),
            "embassy-debug: t=1204 pair ok"
        );
        assert_eq!(
            line(&Event::PairFail {
                t_ms: 1204,
                why: PairFailWhy::BleStart,
            }),
            "embassy-debug: t=1204 pair fail=ble_start"
        );
        assert_eq!(
            line(&Event::Scene {
                t_ms: 9,
                scene: Scene::Pair,
            }),
            "embassy-debug: t=9 scene=pair"
        );
        for why in [
            PairFailWhy::BleStart,
            PairFailWhy::Advertise,
            PairFailWhy::Cancelled,
            PairFailWhy::Timeout,
            PairFailWhy::Pairing,
            PairFailWhy::BondLost,
            PairFailWhy::Unknown,
        ] {
            let text = line(&Event::PairFail { t_ms: 1, why });
            let lower = text.to_ascii_lowercase();
            assert!(!lower.contains("mac"));
            assert!(!lower.contains("serial"));
            assert!(text.contains("pair fail="));
        }
    }

    #[cfg(feature = "wifi")]
    #[test]
    fn wifi_card_lines_match_the_agreed_shape() {
        assert_eq!(AP_SSID, "sticky-rs-AP");
        assert_eq!(AP_PASSWORD, "sticky26");
        assert_eq!(AP_IP_STR, "192.168.4.1");
        assert_eq!(Scene::WifiSurvey.persist_byte(), 5);
        assert_eq!(Scene::WifiAp.persist_byte(), 6);
        assert_eq!(Scene::from_persist_byte(5), Some(Scene::WifiSurvey));
        assert_eq!(Scene::from_persist_byte(6), Some(Scene::WifiAp));
        assert_eq!(
            line(&Event::WifiSurvey {
                t_ms: 1204,
                count: 5,
                ch1: 1,
                ch6: 2,
                ch11: 1,
                other: 1,
            }),
            "embassy-debug: t=1204 wifi_survey count=5 ch1=1 ch6=2 ch11=1 other=1"
        );
        assert_eq!(
            line(&Event::WifiAp {
                t_ms: 1204,
                active: true,
                clients: 1,
            }),
            "embassy-debug: t=1204 wifi_ap state=active ssid=sticky-rs-AP pass=sticky26 ip=192.168.4.1 clients=1"
        );
        assert_eq!(
            line(&Event::WifiAp {
                t_ms: 1204,
                active: false,
                clients: 0,
            }),
            "embassy-debug: t=1204 wifi_ap state=stopped ssid=sticky-rs-AP"
        );
        assert_eq!(
            line(&Event::WifiHttp { t_ms: 1204, req: 1 }),
            "embassy-debug: t=1204 wifi_http req=1 path=/"
        );
        assert_eq!(
            line(&Event::Scene {
                t_ms: 9,
                scene: Scene::WifiSurvey,
            }),
            "embassy-debug: t=9 scene=wifi_survey"
        );
        assert_eq!(
            line(&Event::Scene {
                t_ms: 11,
                scene: Scene::WifiAp,
            }),
            "embassy-debug: t=11 scene=wifi_ap"
        );
        for text in [
            line(&Event::WifiSurvey {
                t_ms: 1,
                count: 1,
                ch1: 1,
                ch6: 0,
                ch11: 0,
                other: 0,
            }),
            line(&Event::WifiAp {
                t_ms: 1,
                active: true,
                clients: 0,
            }),
            line(&Event::WifiHttp { t_ms: 1, req: 1 }),
        ] {
            let lower = text.to_ascii_lowercase();
            assert!(!lower.contains("mac"));
            assert!(!lower.contains("bssid"));
        }
    }
}
