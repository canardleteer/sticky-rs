//! Draw each card in the current in-plane IMU hold using the panel's OTP.
//!
//! Splash, shapes, legend, tones, pair, Wi-Fi survey / SoftAP, targets,
//! and the Ferris off-screen compose in page space (480×800 portrait or
//! 800×480 landscape) then map through
//! [`View::from_hold`](seeed_reterminal_sticky::view::View::from_hold).
//! FaceUp and FaceDown keep the last in-plane page. The display task
//! compares captured cards before writing SPI2 and records a paint after
//! BUSY rises and falls. Pixel composition lives in [`crate::draw`].

use core::num::NonZeroU8;

#[cfg(feature = "pair")]
use crate::draw::draw_pair;
use crate::draw::{draw_legend, draw_shapes, draw_splash, draw_targets, draw_tones};
#[cfg(feature = "wifi")]
use crate::draw::{draw_wifi_ap, draw_wifi_survey};
use crate::{emit, now_ms};

// Embassy time + UART scene token.
use embassy_debug::{Event, PaintedView, Scene, TargetMark};
use embassy_futures::select::{select, select3, select4, Either, Either3, Either4};
use embassy_time::{with_timeout, Delay, Duration, Instant, Timer};
use embedded_hal::delay::DelayNs;

// SPI panel: exclusive CS, BUSY wait, OTP sequences.
use embedded_hal::digital::InputPin;
use embedded_hal_async::digital::Wait;
#[cfg(not(feature = "storage"))]
use embedded_hal_bus::spi::ExclusiveDevice;
use esp_hal::gpio::{Input, InputConfig, Level, Output, OutputConfig, Pull};
use esp_hal::peripherals::{GPIO13, GPIO14, GPIO15, GPIO16, GPIO17, GPIO18, SPI2};
use esp_hal::spi::master::{Config as SpiConfig, Spi};
use esp_hal::spi::Mode;
use esp_hal::time::Rate;
use esp_println::println;
use seeed_reterminal_sticky::display::{self, PageRotation, RefreshKind};
use seeed_reterminal_sticky::rails::{Enabled, EpdRail, PanelParked};
use ssd1677_gray4::planes::rotate180_mono;
use ssd1677_gray4::{Ssd1677, UpdateSequence};
use static_cell::ConstStaticCell;

/// Bound a panel BUSY wait so a failed refresh can report and recover.
/// This is firmware scheduling policy; it does not select a panel waveform.
const REFRESH_TIMEOUT: Duration = Duration::from_secs(15);
/// After clock-off, BUSY can stay high. Do not sit on it for a full refresh.
const RESUME_POLL: Duration = Duration::from_millis(2000);

/// Caller-owned mono compose plane, taken once by the display owner.
/// Static storage keeps the full panel buffer off the task stack.
static DRAW: ConstStaticCell<[u8; display::PLANE_BYTES]> =
    ConstStaticCell::new([0; display::PLANE_BYTES]);
/// Separate rotated mono transmit plane; composing DRAW cannot alias SPI bytes.
/// This static buffer is taken once and reused instead of allocating per paint.
static TX: ConstStaticCell<[u8; display::PLANE_BYTES]> =
    ConstStaticCell::new([0; display::PLANE_BYTES]);

#[cfg(all(feature = "spi20", feature = "mic"))]
compile_error!("do not combine spi20 with mic");
#[cfg(all(feature = "spi20", feature = "radio"))]
compile_error!("do not combine spi20 with radio");

/// Explicit diagnostic clock above the normal 10 MHz panel/card policy.
/// The exclusive spi20 build selects this value; normal storage does not.
#[cfg(feature = "spi20")]
const SPI_HZ: u32 = 20_000_000;
/// Normal panel SPI2 clock from the board contract; SD uses the shared owner.
#[cfg(not(feature = "spi20"))]
const SPI_HZ: u32 = display::SPI_MAX_HZ;

/// Wait for a change to the current card's contents. Producers can signal
/// during the BUSY await. Entering a card always samples its current values.
async fn wait_for_card_change(scene: Scene) {
    match scene {
        Scene::Targets => crate::targets::TARGET_VIEW.wait().await,
        #[cfg(feature = "pair")]
        Scene::Pair => crate::pair::PAIR_VIEW.wait().await,
        #[cfg(feature = "wifi")]
        Scene::WifiSurvey | Scene::WifiAp => crate::wifi::WIFI_VIEW.wait().await,
        _ => core::future::pending().await,
    }
}

/// The data the renderer needs for one card. Pair, Wi-Fi, and touch producers
/// can keep updating their own state while Core 1 waits for a panel refresh.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Card {
    /// Ferris title card.
    Splash,
    /// Monochrome geometry card.
    Shapes,
    /// Keys and power controls.
    Legend,
    /// Four gray swatches.
    Tones,
    /// Scored touch mark in the current page's coordinates.
    Targets(TargetMark),
    /// BLE instructions and the current pairing state.
    #[cfg(feature = "pair")]
    Pair(crate::pair::PairView),
    /// Wi-Fi survey button and last displayed results.
    #[cfg(feature = "wifi")]
    WifiSurvey {
        /// Whether the card offers STOP.
        scanning: bool,
        /// Counts and neighbors shown on the card.
        data: Option<crate::wifi::WifiSurveyData>,
    },
    /// Hotspot button and displayed counters.
    #[cfg(feature = "wifi")]
    WifiAp(crate::wifi::WifiApStatus),
}

/// Card contents and IMU hold captured once for comparison, composition, and
/// the paint receipt. The capture borrows no shared state across SPI or BUSY.
#[derive(Clone, Copy, PartialEq, Eq)]
struct CardView {
    /// Page orientation used for rendering and target coordinates.
    rotation: PageRotation,
    /// Exact card data passed to the renderer.
    card: Card,
}

impl CardView {
    /// Copy the visible inputs for the requested scene before touching SPI2.
    fn capture(scene: Scene, rotation: PageRotation) -> Self {
        let card = match scene {
            Scene::Splash => Card::Splash,
            Scene::Shapes => Card::Shapes,
            Scene::Legend => Card::Legend,
            Scene::Tones => Card::Tones,
            Scene::Targets => Card::Targets(crate::targets::current_mark(rotation)),
            #[cfg(feature = "pair")]
            Scene::Pair => Card::Pair(crate::pair::current_view()),
            #[cfg(feature = "wifi")]
            Scene::WifiSurvey => Card::WifiSurvey {
                scanning: crate::wifi::wifi_mode() == crate::wifi::WifiMode::SurveyScanning,
                data: crate::wifi::survey_data(),
            },
            #[cfg(feature = "wifi")]
            Scene::WifiAp => Card::WifiAp(crate::wifi::ap_status()),
        };
        Self { rotation, card }
    }
}

/// Application settings for one display task and its SSD1677 panel.
pub struct DisplayConfig {
    /// Successful monochrome partial paints before the next changed Targets
    /// mark uses a full refresh to limit ghosting. `None` disables periodic
    /// full refreshes. Targets uses a full paint to seed a new comparison frame.
    pub full_refresh_after_partials: Option<NonZeroU8>,
}

/// Display owner's refresh policy, controller mode, and last completed view.
struct PaintState {
    /// Cadence selected by the application when it spawns the SPI2 owner.
    config: DisplayConfig,
    /// OTP configuration selected on the controller.
    kind: RefreshKind,
    /// Cleared before a write or standby transition. Set after a full BUSY pulse.
    completed: PaintedView<CardView>,
    /// Set until an attempted paint completes. A later paint resets the
    /// controller if an error left its configuration or RAM uncertain.
    needs_reinit: bool,
    /// Completed partial paints since the last full paint, capped at `u8::MAX`.
    partial_count: u8,
}

/// Shared SPI pins for the panel (same bus as the card).
pub struct PanelParts {
    /// Shared SPI controller.
    pub spi: SPI2<'static>,
    /// SCLK.
    pub sclk: GPIO13<'static>,
    /// MOSI.
    pub mosi: GPIO14<'static>,
    /// MISO, used by default storage and the read-only SD diagnostic.
    #[cfg(any(feature = "sd", feature = "storage"))]
    pub miso: esp_hal::peripherals::GPIO12<'static>,
    /// Chip select. Idle-high except during a transfer.
    pub cs: GPIO15<'static>,
    /// Data/command.
    pub dc: GPIO16<'static>,
    /// Reset.
    pub rst: GPIO17<'static>,
    /// Panel BUSY (active high). Wait before another panel command; the
    /// deselected panel leaves shared SPI2 available for SD while waiting.
    pub busy: GPIO18<'static>,
    /// Read-only identify owner, selected by the exclusive `sd` feature.
    #[cfg(feature = "sd")]
    pub sd: crate::sd::SdParts,
    /// Persistent card owner with power gated by the acquired latch.
    #[cfg(feature = "storage")]
    pub storage: crate::storage::StorageParts,
}

/// Bring the panel up, paint the start card, then wait for a key or an IMU pose.
///
/// On the unit: the current card stays upright in the four in-plane
/// holds. FaceUp / FaceDown keep the last of those. In the MCU: OTP
/// gray4 for splash, legend, tones, pairing, and Wi-Fi. Shapes and Targets
/// use monochrome. The caller sets the full refresh cadence for Targets via
/// [`DisplayConfig`]. Page Up 2 s enters panel standby and stays there until
/// Page Up 1 s (resume) or Page Up 5 s (MCU sleep). Page Down 5 s
/// paints Ferris, parks the panel, and drops the latch. A new in-plane
/// hold redraws the current card. Default BLE advertises only while
/// `Scene::Pair` is showing; `--features remote-debug` also advertises
/// on splash.
#[embassy_executor::task]
pub async fn display_task(
    parts: PanelParts,
    rail: EpdRail<Output<'static>, Enabled>,
    start: Scene,
    start_rotation: PageRotation,
    config: DisplayConfig,
    #[cfg_attr(not(feature = "storage"), allow(unused_variables))]
    spawner: embassy_executor::Spawner,
) {
    #[cfg(any(feature = "sd", feature = "storage"))]
    let start_hz = seeed_reterminal_sticky::sd::INIT_HZ;
    #[cfg(not(any(feature = "sd", feature = "storage")))]
    let start_hz = SPI_HZ;
    let spi = Spi::new(
        parts.spi,
        SpiConfig::default()
            .with_frequency(Rate::from_hz(start_hz))
            .with_mode(Mode::_0),
    )
    .expect("SPI configuration")
    .with_sck(parts.sclk)
    .with_mosi(parts.mosi);
    #[cfg(any(feature = "sd", feature = "storage"))]
    let spi = spi.with_miso(parts.miso);
    #[cfg(feature = "sd")]
    let mut spi = spi;
    #[cfg(feature = "sd")]
    let mut delay = Delay;
    #[cfg(not(any(feature = "sd", feature = "storage")))]
    let delay = Delay;
    #[cfg(feature = "sd")]
    {
        crate::sd::run(&mut spi, parts.sd, &mut delay);
        let _ = spi.apply_config(
            &SpiConfig::default()
                .with_frequency(Rate::from_hz(SPI_HZ))
                .with_mode(Mode::_0),
        );
    }
    println!("embassy-debug: spi={SPI_HZ}");

    let cs = Output::new(parts.cs, Level::High, OutputConfig::default());
    #[cfg(not(feature = "storage"))]
    let bus = ExclusiveDevice::new(spi, cs, delay).expect("EPD CS");
    #[cfg(feature = "storage")]
    let bus = {
        // Embassy schedules both owners on Core 1. Borrowing ends at each
        // synchronous transaction; panel BUSY awaits leave SPI available to SD.
        let shared = crate::storage::share(spi);
        let runtime = crate::storage::Runtime::new(shared, parts.storage);
        spawner.spawn(crate::storage::storage_task(runtime).expect("storage owner"));
        crate::storage::panel_device(shared, cs, SPI_HZ)
    };
    let dc = Output::new(parts.dc, Level::Low, OutputConfig::default());
    let rst = Output::new(parts.rst, Level::High, OutputConfig::default());
    let busy = Input::new(parts.busy, InputConfig::default().with_pull(Pull::None));

    let mut driver = Some(Ssd1677::new(bus, dc, rst, busy, Delay).expect("panel reset"));
    let mut rail = Some(rail);
    let mut scene = start;
    let mut rotation = start_rotation;
    let mut paint = PaintState {
        config,
        kind: scene_kind(scene),
        completed: PaintedView::default(),
        needs_reinit: false,
        partial_count: 0,
    };
    #[cfg(feature = "pair")]
    crate::pair::set_visible(scene == Scene::Pair);
    #[cfg(feature = "pair")]
    crate::pair::set_scene(scene);
    #[cfg(feature = "wifi")]
    crate::wifi::set_ui_scene(scene);
    #[cfg(feature = "wifi")]
    crate::wifi::set_ui_rotation(rotation);
    crate::targets::set_rotation(start_rotation);
    crate::targets::set_visible(scene == Scene::Targets);
    driver
        .as_mut()
        .expect("panel driver")
        .init(&paint.kind.controller_config())
        .expect("panel init");

    let draw = DRAW.take();
    let tx = TX.take();

    refresh(
        driver.as_mut().expect("panel driver"),
        draw,
        tx,
        scene,
        rotation,
        &mut paint,
    )
    .await;

    loop {
        let e4 = match select(
            select4(
                crate::SCENE.wait(),
                crate::PAGE_ROTATION.wait(),
                crate::sleep::SLEEP_REQUEST.wait(),
                select(
                    crate::STANDBY_REQUEST.wait(),
                    crate::sleep::POWER_OFF_REQUEST.wait(),
                ),
            ),
            wait_for_card_change(scene),
        )
        .await
        {
            Either::First(e4) => e4,
            Either::Second(()) => {
                refresh(
                    driver.as_mut().expect("panel driver"),
                    draw,
                    tx,
                    scene,
                    rotation,
                    &mut paint,
                )
                .await;
                continue;
            }
        };
        match e4 {
            Either4::First(next) => {
                if scene != next {
                    scene = next;
                    #[cfg(feature = "pair")]
                    crate::pair::set_visible(scene == Scene::Pair);
                    #[cfg(feature = "pair")]
                    crate::pair::set_scene(scene);
                    #[cfg(feature = "wifi")]
                    crate::wifi::set_ui_scene(scene);
                    crate::targets::set_visible(scene == Scene::Targets);
                }
                refresh(
                    driver.as_mut().expect("panel driver"),
                    draw,
                    tx,
                    scene,
                    rotation,
                    &mut paint,
                )
                .await;
            }
            Either4::Second(next) => {
                if rotation != next {
                    rotation = next;
                    #[cfg(feature = "wifi")]
                    crate::wifi::set_ui_rotation(rotation);
                    crate::targets::set_rotation(rotation);
                }
                refresh(
                    driver.as_mut().expect("panel driver"),
                    draw,
                    tx,
                    scene,
                    rotation,
                    &mut paint,
                )
                .await;
            }
            Either4::Third(()) => {
                if let Some((kept_driver, kept_rail)) = leave_for_sleep(
                    driver.take().expect("panel driver"),
                    rail.take().expect("panel rail"),
                    draw,
                    tx,
                    rotation,
                    &mut paint,
                    false,
                )
                .await
                {
                    driver = Some(kept_driver);
                    rail = Some(kept_rail);
                }
            }
            Either4::Fourth(Either::First(())) => {
                if let Some((kept_driver, kept_rail)) = sit_standby(
                    driver.take().expect("panel driver"),
                    rail.take().expect("panel rail"),
                    draw,
                    tx,
                    scene,
                    rotation,
                    &mut paint,
                )
                .await
                {
                    driver = Some(kept_driver);
                    rail = Some(kept_rail);
                }
            }
            Either4::Fourth(Either::Second(())) => {
                if let Some((kept_driver, kept_rail)) = leave_for_power_off(
                    driver.take().expect("panel driver"),
                    rail.take().expect("panel rail"),
                    draw,
                    tx,
                    rotation,
                    &mut paint,
                    false,
                )
                .await
                {
                    driver = Some(kept_driver);
                    rail = Some(kept_rail);
                }
            }
        }
    }
}

/// Select the first OTP waveform when showing a scene or rebuilding it after
/// controller state loss. Targets can use partial once a mono frame is known.
fn scene_kind(scene: Scene) -> RefreshKind {
    match scene {
        Scene::Splash | Scene::Legend | Scene::Tones => RefreshKind::Gray4,
        #[cfg(feature = "pair")]
        Scene::Pair => RefreshKind::Gray4,
        #[cfg(feature = "wifi")]
        Scene::WifiSurvey | Scene::WifiAp => RefreshKind::Gray4,
        Scene::Shapes | Scene::Targets => RefreshKind::Full,
    }
}

/// Paint a changed card and report it on UART after BUSY rises and falls.
/// Reinitialize the SSD1677 when the OTP mode changes. SPI2 is available to
/// storage during the BUSY await. A failed write or wait leaves the view
/// eligible on the next request. Signals raised during the wait are handled
/// by the display task after this paint finishes.
async fn refresh<SPI, DC, RST, BUSY>(
    driver: &mut Ssd1677<SPI, DC, RST, BUSY, Delay, ssd1677_gray4::Active>,
    draw: &mut [u8; display::PLANE_BYTES],
    tx: &mut [u8; display::PLANE_BYTES],
    scene: Scene,
    rotation: PageRotation,
    paint: &mut PaintState,
) where
    SPI: embedded_hal::spi::SpiDevice,
    DC: embedded_hal::digital::OutputPin,
    RST: embedded_hal::digital::OutputPin<Error = DC::Error>,
    BUSY: InputPin<Error = DC::Error> + Wait<Error = DC::Error>,
{
    let view = CardView::capture(scene, rotation);
    // The old mark comes from the last BUSY-completed frame, and must
    // share the new one’s orientation. begin() then invalidates that receipt
    // until this paint finishes. Use a full paint when the configured budget
    // runs out or the last view cannot seed a monochrome partial update.
    let comparison = match (view.card, paint.completed.last()) {
        (
            Card::Targets(_),
            Some(CardView {
                card: Card::Targets(mark),
                rotation: previous_rotation,
            }),
        ) if *previous_rotation == rotation
            && paint
                .config
                .full_refresh_after_partials
                .is_none_or(|limit| paint.partial_count < limit.get()) =>
        {
            Some(*mark)
        }
        _ => None,
    };
    if !paint.completed.begin(&view) {
        return;
    }
    let next = if comparison.is_some() {
        RefreshKind::Partial
    } else {
        scene_kind(scene)
    };
    let recovering = paint.needs_reinit;
    paint.needs_reinit = true;
    if recovering || next != paint.kind {
        // The archived SSD1677 driver pulses RST on entry into partial mode.
        // Both RAM planes will be replaced, so the comparison survives in
        // the captured mark even though resetting can discard controller RAM.
        if (recovering || next == RefreshKind::Partial)
            && (driver.hardware_reset().is_err() || !busy_cleared(driver, REFRESH_TIMEOUT).await)
        {
            println!("embassy-debug: epd reset failed");
            return;
        }
        if driver.init(&next.controller_config()).is_err() {
            println!("embassy-debug: epd re-init failed");
            return;
        }
        paint.kind = next;
    }

    let written = match view.card {
        Card::Targets(mark) => write_targets_frame(driver, draw, tx, rotation, mark, comparison),
        Card::Shapes => write_mono_scene(driver, draw, tx, rotation),
        _ => write_gray4_scene(driver, draw, tx, &view),
    };
    if !written {
        return;
    }

    if let Some(temp) = next.temperature_override() {
        if driver.write_temperature_register(temp).is_err() {
            println!("embassy-debug: epd temperature failed");
            return;
        }
    }

    if driver.start_update_sequence(next.sequence()).is_err() {
        println!("embassy-debug: epd update failed");
        return;
    }

    match with_timeout(REFRESH_TIMEOUT, driver.wait_for_refresh_async()).await {
        Ok(Ok(())) => {
            paint.completed.complete(view);
            paint.needs_reinit = false;
            paint.partial_count = if next == RefreshKind::Partial {
                paint.partial_count.saturating_add(1)
            } else {
                0
            };
            emit(Event::Scene {
                t_ms: now_ms(),
                scene,
            });
            if let Card::Targets(mark) = view.card {
                crate::targets::emit_show(mark);
            }
        }
        Ok(Err(_)) | Err(_) => println!("embassy-debug: epd busy timeout"),
    }
}

/// Print `embassy-debug: epd {tag} busy=` from a non-blocking poll.
///
/// After `standby` / clock-off, BUSY can sit high. This is a look, not
/// `wait_until_idle_async` (that can run to the refresh timeout).
fn print_busy<SPI, DC, RST, BUSY>(
    driver: &mut Ssd1677<SPI, DC, RST, BUSY, Delay, ssd1677_gray4::Active>,
    tag: &str,
) where
    SPI: embedded_hal::spi::SpiDevice,
    DC: embedded_hal::digital::OutputPin,
    RST: embedded_hal::digital::OutputPin<Error = DC::Error>,
    BUSY: InputPin<Error = DC::Error>,
{
    match driver.is_busy() {
        Ok(true) => println!("embassy-debug: epd {tag} busy=1"),
        Ok(false) => println!("embassy-debug: epd {tag} busy=0"),
        Err(_) => println!("embassy-debug: epd {tag} busy=?"),
    }
}

/// Poll BUSY. After clock-off, `wait_for_low` can sit until the refresh timeout.
async fn busy_cleared<SPI, DC, RST, BUSY>(
    driver: &mut Ssd1677<SPI, DC, RST, BUSY, Delay, ssd1677_gray4::Active>,
    timeout: Duration,
) -> bool
where
    SPI: embedded_hal::spi::SpiDevice,
    DC: embedded_hal::digital::OutputPin,
    RST: embedded_hal::digital::OutputPin<Error = DC::Error>,
    BUSY: InputPin<Error = DC::Error>,
{
    if matches!(driver.is_busy(), Ok(false)) {
        return true;
    }
    let start = Instant::now();
    while Instant::now() - start < timeout {
        Timer::after(Duration::from_millis(20)).await;
        match driver.is_busy() {
            Ok(false) => return true,
            Ok(true) => {}
            Err(_) => return false,
        }
    }
    matches!(driver.is_busy(), Ok(false))
}

/// Ferris, park, MCU sleep. Latch stays high.
///
/// Returns the driver only when the Ferris paint failed so the image
/// can stay awake. On success this parks and waits forever.
async fn leave_for_sleep<SPI, DC, RST, BUSY>(
    mut driver: Ssd1677<SPI, DC, RST, BUSY, Delay, ssd1677_gray4::Active>,
    rail: EpdRail<Output<'static>, Enabled>,
    draw: &mut [u8; display::PLANE_BYTES],
    tx: &mut [u8; display::PLANE_BYTES],
    rotation: PageRotation,
    paint: &mut PaintState,
    from_standby: bool,
) -> Option<(
    Ssd1677<SPI, DC, RST, BUSY, Delay, ssd1677_gray4::Active>,
    EpdRail<Output<'static>, Enabled>,
)>
where
    SPI: embedded_hal::spi::SpiDevice,
    DC: embedded_hal::digital::OutputPin,
    RST: embedded_hal::digital::OutputPin<Error = DC::Error>,
    BUSY: InputPin<Error = DC::Error> + Wait<Error = DC::Error>,
{
    paint.completed.invalidate();
    #[cfg(feature = "pair")]
    crate::pair::set_visible(false);
    crate::targets::set_visible(false);
    crate::sleep::persist(Scene::Splash, rotation);
    if from_standby && !wake_after_standby(&mut driver, &mut paint.kind) {
        println!("embassy-debug: off paint failed");
        crate::sleep::cancel_sleep_request();
        crate::sleep::leave_standby();
        return Some((driver, rail));
    }
    if !paint_off_card(&mut driver, draw, tx, rotation, &mut paint.kind, true).await {
        println!("embassy-debug: off paint failed");
        crate::sleep::cancel_sleep_request();
        crate::sleep::leave_standby();
        return Some((driver, rail));
    }
    park_panel(driver, rail);
    crate::sleep::PANEL_PARKED.signal(());
    loop {
        Timer::after(Duration::from_secs(3_600)).await;
    }
}

/// Ferris, park, then the latch may drop.
///
/// Returns the driver only when the Ferris paint failed so the latch
/// stays high. On success this parks and waits forever.
async fn leave_for_power_off<SPI, DC, RST, BUSY>(
    mut driver: Ssd1677<SPI, DC, RST, BUSY, Delay, ssd1677_gray4::Active>,
    rail: EpdRail<Output<'static>, Enabled>,
    draw: &mut [u8; display::PLANE_BYTES],
    tx: &mut [u8; display::PLANE_BYTES],
    rotation: PageRotation,
    paint: &mut PaintState,
    from_standby: bool,
) -> Option<(
    Ssd1677<SPI, DC, RST, BUSY, Delay, ssd1677_gray4::Active>,
    EpdRail<Output<'static>, Enabled>,
)>
where
    SPI: embedded_hal::spi::SpiDevice,
    DC: embedded_hal::digital::OutputPin,
    RST: embedded_hal::digital::OutputPin<Error = DC::Error>,
    BUSY: InputPin<Error = DC::Error> + Wait<Error = DC::Error>,
{
    paint.completed.invalidate();
    #[cfg(feature = "pair")]
    crate::pair::set_visible(false);
    crate::targets::set_visible(false);
    if from_standby && !wake_after_standby(&mut driver, &mut paint.kind) {
        println!("embassy-debug: off paint failed");
        crate::sleep::cancel_power_off_request();
        crate::sleep::leave_standby();
        return Some((driver, rail));
    }
    if !paint_off_card(&mut driver, draw, tx, rotation, &mut paint.kind, false).await {
        println!("embassy-debug: off paint failed");
        crate::sleep::cancel_power_off_request();
        crate::sleep::leave_standby();
        return Some((driver, rail));
    }
    park_panel(driver, rail);
    crate::sleep::POWER_OFF_READY.signal(());
    loop {
        Timer::after(Duration::from_secs(3_600)).await;
    }
}

/// [`Ssd1677::standby`], then wait for Page Up 1 s (resume), Page Up 5 s
/// (sleep), or Page Down 5 s (power-off).
///
/// `EPD_EN` stays high until sleep or power-off. Clock-off can leave
/// BUSY high; stock `0xC0` may not drop it. Resume tries
/// [`UpdateSequence::ENABLE_CLOCK`], then a hardware reset + init.
async fn sit_standby<SPI, DC, RST, BUSY>(
    mut driver: Ssd1677<SPI, DC, RST, BUSY, Delay, ssd1677_gray4::Active>,
    rail: EpdRail<Output<'static>, Enabled>,
    draw: &mut [u8; display::PLANE_BYTES],
    tx: &mut [u8; display::PLANE_BYTES],
    scene: Scene,
    rotation: PageRotation,
    paint: &mut PaintState,
) -> Option<(
    Ssd1677<SPI, DC, RST, BUSY, Delay, ssd1677_gray4::Active>,
    EpdRail<Output<'static>, Enabled>,
)>
where
    SPI: embedded_hal::spi::SpiDevice,
    DC: embedded_hal::digital::OutputPin,
    RST: embedded_hal::digital::OutputPin<Error = DC::Error>,
    BUSY: InputPin<Error = DC::Error> + Wait<Error = DC::Error>,
{
    // The next paint restores the panel after clock-off, even for the same card.
    paint.completed.invalidate();
    if driver.standby().is_err() {
        println!("embassy-debug: epd standby failed");
        crate::sleep::leave_standby();
        return Some((driver, rail));
    }
    emit(Event::Standby { t_ms: now_ms() });
    match select3(
        crate::STANDBY_RESUME.wait(),
        crate::sleep::SLEEP_REQUEST.wait(),
        crate::sleep::POWER_OFF_REQUEST.wait(),
    )
    .await
    {
        Either3::First(()) => {
            resume_from_standby(&mut driver, draw, tx, scene, rotation, paint).await;
            crate::sleep::leave_standby();
            Some((driver, rail))
        }
        Either3::Second(()) => leave_for_sleep(driver, rail, draw, tx, rotation, paint, true).await,
        Either3::Third(()) => {
            leave_for_power_off(driver, rail, draw, tx, rotation, paint, true).await
        }
    }
}

/// Restore the clock after [`Ssd1677::standby`] and force a paint. If the
/// clock sequences fail to clear BUSY, pulse RST and reapply the OTP config.
async fn resume_from_standby<SPI, DC, RST, BUSY>(
    driver: &mut Ssd1677<SPI, DC, RST, BUSY, Delay, ssd1677_gray4::Active>,
    draw: &mut [u8; display::PLANE_BYTES],
    tx: &mut [u8; display::PLANE_BYTES],
    scene: Scene,
    rotation: PageRotation,
    paint: &mut PaintState,
) where
    SPI: embedded_hal::spi::SpiDevice,
    DC: embedded_hal::digital::OutputPin,
    RST: embedded_hal::digital::OutputPin<Error = DC::Error>,
    BUSY: InputPin<Error = DC::Error> + Wait<Error = DC::Error>,
{
    print_busy(driver, "look");
    if driver.resume().is_err() {
        println!("embassy-debug: epd resume failed");
        return;
    }
    print_busy(driver, "c0");
    if busy_cleared(driver, RESUME_POLL).await {
        emit(Event::Resumed { t_ms: now_ms() });
        refresh(driver, draw, tx, scene, rotation, paint).await;
        return;
    }
    if driver
        .start_update_sequence(UpdateSequence::ENABLE_CLOCK)
        .is_err()
    {
        println!("embassy-debug: epd resume failed");
        return;
    }
    print_busy(driver, "clk");
    if busy_cleared(driver, RESUME_POLL).await && driver.resume().is_ok() {
        print_busy(driver, "c0b");
        if busy_cleared(driver, RESUME_POLL).await {
            println!("embassy-debug: epd resume clk");
            emit(Event::Resumed { t_ms: now_ms() });
            refresh(driver, draw, tx, scene, rotation, paint).await;
            return;
        }
    }
    println!("embassy-debug: epd resume rst");
    if driver.hardware_reset().is_err() || driver.init(&paint.kind.controller_config()).is_err() {
        println!("embassy-debug: epd re-init failed");
        return;
    }
    emit(Event::Resumed { t_ms: now_ms() });
    refresh(driver, draw, tx, scene, rotation, paint).await;
}

/// RST + OTP init so a clock-off panel can take a Ferris frame.
///
/// Stock `0xC0` left BUSY high after standby. Do not sit on that.
fn wake_after_standby<SPI, DC, RST, BUSY>(
    driver: &mut Ssd1677<SPI, DC, RST, BUSY, Delay, ssd1677_gray4::Active>,
    kind: &mut RefreshKind,
) -> bool
where
    SPI: embedded_hal::spi::SpiDevice,
    DC: embedded_hal::digital::OutputPin,
    RST: embedded_hal::digital::OutputPin<Error = DC::Error>,
    BUSY: InputPin<Error = DC::Error>,
{
    let next = RefreshKind::Gray4;
    if driver.hardware_reset().is_err() || driver.init(&next.controller_config()).is_err() {
        println!("embassy-debug: epd re-init failed");
        return false;
    }
    *kind = next;
    true
}

/// Ferris splash in the current page, then wait BUSY.
///
/// Last frame before deep sleep or latch power-off so the glass shows
/// Ferris. Returns false if the write or wait failed so the caller can
/// stay awake (`EPD_EN` on) instead of parking a blank panel.
/// `sleeping` selects `scene=sleeping` versus `poweroff`.
async fn paint_off_card<SPI, DC, RST, BUSY>(
    driver: &mut Ssd1677<SPI, DC, RST, BUSY, Delay, ssd1677_gray4::Active>,
    bw: &mut [u8; display::PLANE_BYTES],
    red: &mut [u8; display::PLANE_BYTES],
    rotation: PageRotation,
    kind: &mut RefreshKind,
    sleeping: bool,
) -> bool
where
    SPI: embedded_hal::spi::SpiDevice,
    DC: embedded_hal::digital::OutputPin,
    RST: embedded_hal::digital::OutputPin<Error = DC::Error>,
    BUSY: InputPin<Error = DC::Error> + Wait<Error = DC::Error>,
{
    let next = RefreshKind::Gray4;
    if next != *kind {
        if driver.init(&next.controller_config()).is_err() {
            println!("embassy-debug: epd re-init failed");
            return false;
        }
        *kind = next;
    }
    draw_splash(bw, red, rotation);
    #[cfg(feature = "remote-debug")]
    crate::remote_debug::publish_gray4(bw, red, rotation);
    if driver
        .write_gray4_frame(&display::FULL_WINDOW, bw, red)
        .is_err()
    {
        println!("embassy-debug: epd write failed");
        return false;
    }
    if driver.start_update_sequence(next.sequence()).is_err() {
        println!("embassy-debug: epd update failed");
        return false;
    }
    match with_timeout(REFRESH_TIMEOUT, driver.wait_for_refresh_async()).await {
        Ok(Ok(())) => {
            if sleeping {
                emit(Event::Sleeping { t_ms: now_ms() });
            } else {
                emit(Event::PowerOff { t_ms: now_ms() });
            }
            true
        }
        Ok(Err(_)) | Err(_) => {
            println!("embassy-debug: epd busy timeout");
            false
        }
    }
}

/// [`Ssd1677::sleep`] ([`ssd1677_gray4::Command::DeepSleepMode`] /
/// [`ssd1677_gray4::DeepSleep::Enter`]), wait
/// [`display::SLEEP_HOLD_MS`], cut `EPD_EN`, hold the pad.
fn park_panel<SPI, DC, RST, BUSY>(
    driver: Ssd1677<SPI, DC, RST, BUSY, Delay, ssd1677_gray4::Active>,
    rail: EpdRail<Output<'static>, Enabled>,
) where
    SPI: embedded_hal::spi::SpiDevice,
    DC: embedded_hal::digital::OutputPin,
    RST: embedded_hal::digital::OutputPin<Error = DC::Error>,
    BUSY: InputPin<Error = DC::Error>,
{
    let Ok(asleep) = driver.sleep() else {
        println!("embassy-debug: epd sleep failed");
        let mut pin = rail.release();
        crate::sleep::hold_output(&mut pin);
        core::mem::forget(pin);
        return;
    };
    let _ = asleep.release();
    Delay.delay_ms(display::SLEEP_HOLD_MS);
    let disabled = rail
        .disable_after_panel_sleep(PanelParked::after_deep_sleep_command())
        .expect("driving the panel rail cannot fail");
    let mut pin = disabled.release();
    crate::sleep::hold_output(&mut pin);
    core::mem::forget(pin);
}
/// Draw the monochrome shapes in page space, rotate 180°, and write both
/// SSD1677 planes over SPI2. The second plane is cleared. Report a failed
/// rotation or write so the caller stops before master activation.
fn write_mono_scene<SPI, DC, RST, BUSY, DELAY>(
    driver: &mut Ssd1677<SPI, DC, RST, BUSY, DELAY, ssd1677_gray4::Active>,
    draw: &mut [u8; display::PLANE_BYTES],
    tx: &mut [u8; display::PLANE_BYTES],
    rotation: PageRotation,
) -> bool
where
    SPI: embedded_hal::spi::SpiDevice,
    DC: embedded_hal::digital::OutputPin,
    RST: embedded_hal::digital::OutputPin<Error = DC::Error>,
    BUSY: InputPin<Error = DC::Error>,
    DELAY: embedded_hal::delay::DelayNs,
{
    draw_shapes(draw, rotation);
    if rotate180_mono(draw, display::WIDTH as usize, display::HEIGHT as usize, tx).is_err() {
        println!("embassy-debug: epd rotate failed");
        return false;
    }

    // DRAW is still the pre-rotation compose. Snapshot it before
    // the second-plane wipe. Do not publish `tx` (180° transmit).
    #[cfg(feature = "remote-debug")]
    crate::remote_debug::publish_mono(draw, rotation);

    draw.fill(0);
    if driver.write_black_white_plane(tx).is_err() {
        println!("embassy-debug: epd write failed");
        return false;
    }
    if driver.write_second_plane(draw).is_err() {
        println!("embassy-debug: epd write failed");
        return false;
    }
    true
}

/// Load the full SSD1677 RAM window for a monochrome Targets paint. A partial
/// update sends the BUSY-completed mark to 0x26 and the requested mark to
/// 0x24, as in Seeed's SSD1677 dashboard. Reconstructing the previous frame
/// in the existing compose and transmit buffers avoids another framebuffer.
/// The full mode seeds both planes with the new frame. Return false if either
/// rotation or transfer fails so the caller skips master activation.
fn write_targets_frame<SPI, DC, RST, BUSY, DELAY>(
    driver: &mut Ssd1677<SPI, DC, RST, BUSY, DELAY, ssd1677_gray4::Active>,
    draw: &mut [u8; display::PLANE_BYTES],
    tx: &mut [u8; display::PLANE_BYTES],
    rotation: PageRotation,
    mark: TargetMark,
    comparison: Option<TargetMark>,
) -> bool
where
    SPI: embedded_hal::spi::SpiDevice,
    DC: embedded_hal::digital::OutputPin,
    RST: embedded_hal::digital::OutputPin<Error = DC::Error>,
    BUSY: InputPin<Error = DC::Error>,
    DELAY: embedded_hal::delay::DelayNs,
{
    let window = display::FULL_WINDOW;
    let width = usize::from(display::WIDTH);
    let height = usize::from(display::HEIGHT);
    if let Some(previous) = comparison {
        draw_targets(draw, rotation, previous);
        if rotate180_mono(draw, width, height, tx).is_err() {
            println!("embassy-debug: epd rotate failed");
            return false;
        }
        if driver
            .set_cursor(window.x_start, window.y_start)
            .and_then(|()| driver.write_second_plane(tx))
            .is_err()
        {
            println!("embassy-debug: epd comparison write failed");
            return false;
        }
    }

    draw_targets(draw, rotation, mark);
    if rotate180_mono(draw, width, height, tx).is_err() {
        println!("embassy-debug: epd rotate failed");
        return false;
    }
    #[cfg(feature = "remote-debug")]
    crate::remote_debug::publish_mono(draw, rotation);

    // RAM counters advance during the comparison write. Return to the
    // window origin before loading the current frame.
    let result = if comparison.is_some() {
        driver
            .set_cursor(window.x_start, window.y_start)
            .and_then(|()| driver.write_black_white_plane(tx))
    } else {
        driver.write_gray4_frame(&window, tx, tx)
    };
    if result.is_err() {
        println!("embassy-debug: epd write failed");
        return false;
    }
    true
}

/// Compose both gray4 planes from a captured card and write them over SPI2.
/// [`crate::draw`] applies the 180° rotation while composing. A failed write
/// keeps the caller from activating a partially loaded frame.
fn write_gray4_scene<SPI, DC, RST, BUSY, DELAY>(
    driver: &mut Ssd1677<SPI, DC, RST, BUSY, DELAY, ssd1677_gray4::Active>,
    bw: &mut [u8; display::PLANE_BYTES],
    red: &mut [u8; display::PLANE_BYTES],
    view: &CardView,
) -> bool
where
    SPI: embedded_hal::spi::SpiDevice,
    DC: embedded_hal::digital::OutputPin,
    RST: embedded_hal::digital::OutputPin<Error = DC::Error>,
    BUSY: InputPin<Error = DC::Error>,
    DELAY: embedded_hal::delay::DelayNs,
{
    let rotation = view.rotation;
    match view.card {
        Card::Splash => draw_splash(bw, red, rotation),
        Card::Legend => draw_legend(bw, red, rotation),
        Card::Tones => draw_tones(bw, red, rotation),
        #[cfg(feature = "pair")]
        Card::Pair(pair) => draw_pair(bw, red, rotation, pair),
        #[cfg(feature = "wifi")]
        Card::WifiSurvey { scanning, data } => draw_wifi_survey(bw, red, rotation, scanning, data),
        #[cfg(feature = "wifi")]
        Card::WifiAp(status) => draw_wifi_ap(bw, red, rotation, status),
        Card::Shapes | Card::Targets(_) => unreachable!("card uses monochrome composition"),
    }

    // `red` lives in the caller’s `tx` buffer; that is compose, not
    // the 1-bit rotate destination.
    #[cfg(feature = "remote-debug")]
    crate::remote_debug::publish_gray4(bw, red, rotation);

    if driver
        .write_gray4_frame(&display::FULL_WINDOW, bw, red)
        .is_err()
    {
        println!("embassy-debug: epd write failed");
        return false;
    }
    true
}
