//! Command-line definition.

use clap::{Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(
    name = "unlink",
    version,
    about = "Unlink: open-source PC server for Quest wireless PC VR"
)]
pub struct Cli {
    /// Log verbosity (written to stderr only; never to disk).
    #[arg(long, global = true, value_enum, default_value_t = LogLevel::Warn, env = "UNLINK_LOG")]
    pub log_level: LogLevel,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum LogLevel {
    Error,
    Warn,
    Info,
    Debug,
}

impl LogLevel {
    pub fn as_tracing(self) -> tracing::Level {
        match self {
            Self::Error => tracing::Level::ERROR,
            Self::Warn => tracing::Level::WARN,
            Self::Info => tracing::Level::INFO,
            Self::Debug => tracing::Level::DEBUG,
        }
    }
}

impl SessionArgs {
    /// The options a front end starts from: the SteamVR driver link, headset audio with the
    /// microphone, the headset's floor, and the stream settings left to the caller.
    pub fn for_app() -> Self {
        Self {
            address: None,
            port: 0,
            launch_port: 52161,
            test_image: None,
            test_pattern: false,
            ffmpeg: None,
            codec: "hevc_nvenc".into(),
            bitrate_mbps: 20,
            fps: 30,
            refresh_hz: 90,
            video_mbps: None,
            eye_size: None,
            sharp_centre: None,
            driver_link: true,
            audio: false,
            no_mic: false,
            keep_default_devices: false,
            floor: true,
            test_tone: false,
            show_tracking: false,
        }
    }
}

/// Options shared by `pair` and `run`.
#[derive(Debug, clap::Args, PartialEq, Eq)]
pub struct SessionArgs {
    /// This PC's IPv4 address on the headset's network (default: the address of the interface
    /// this PC uses to reach the local network).
    #[arg(long)]
    pub address: Option<std::net::Ipv4Addr>,
    /// Port to listen on (default: a free port chosen by the OS, advertised to the headset).
    #[arg(long, default_value_t = 0)]
    pub port: u16,
    /// Port for the launch connection the headset opens after pairing.
    #[arg(long, default_value_t = 52161)]
    pub launch_port: u16,
    /// After launch, show this HEVC still image (Annex B `.hevc`, 1920x1088, with parameter sets
    /// and an IDR picture) on the headset. Diagnostic.
    #[arg(long, conflicts_with = "test_pattern")]
    pub test_image: Option<std::path::PathBuf>,
    /// After launch, stream a moving test pattern encoded live by ffmpeg. Diagnostic.
    #[arg(long)]
    pub test_pattern: bool,
    /// Path to ffmpeg for `--test-pattern`.
    #[arg(long, env = "UNLINK_FFMPEG")]
    pub ffmpeg: Option<std::path::PathBuf>,
    /// ffmpeg HEVC encoder for `--test-pattern` (hevc_nvenc, hevc_amf, hevc_qsv, libx265, ...).
    #[arg(long, default_value = "hevc_nvenc")]
    pub codec: String,
    /// Video bit rate in Mb/s for `--test-pattern`.
    #[arg(long, default_value_t = 20)]
    pub bitrate_mbps: u32,
    /// Frames per second for `--test-pattern`.
    #[arg(long, default_value_t = 30)]
    pub fps: u32,
    /// Display refresh rate: 72, 80, 90 or 120. Announced to the headset and, with
    /// --driver-link, used by the SteamVR driver.
    #[arg(long, default_value_t = 72, value_parser = clap::value_parser!(u32).range(72..=120))]
    pub refresh_hz: u32,
    /// With --driver-link: video bit rate in Mb/s. One picture must fit a 255 kB frame, so the
    /// most that is used is about 123 at 72 Hz, 154 at 90 Hz and 205 at 120 Hz.
    #[arg(long, requires = "driver_link", value_parser = clap::value_parser!(u32).range(10..=500))]
    pub video_mbps: Option<u32>,
    /// With --driver-link: render and stream size for one eye, as WIDTHxHEIGHT (for example
    /// 2064x2208). Each side 640 to 4096; larger pictures take the GPU longer to encode.
    #[arg(long, requires = "driver_link", value_parser = parse_eye_size)]
    pub eye_size: Option<(u32, u32)>,
    /// With --driver-link: give the picture's centre more pixels than its edges, by this many
    /// percent (1 to 100; a flat projection gives the edges the most). The driver resamples and
    /// the headset's mesh undoes it. A negative value reverses the mesh only, to test which way
    /// the headset reads it. Costs the game up to 35% more render pixels per side. Unverified on a
    /// headset.
    #[arg(long, requires = "driver_link", value_parser = clap::value_parser!(i32).range(-100..=100), allow_negative_numbers = true)]
    pub sharp_centre: Option<i32>,
    /// Take pictures from the SteamVR driver over the local link instead of a test source.
    #[arg(long, conflicts_with_all = ["test_image", "test_pattern"])]
    pub driver_link: bool,
    /// Headset audio and microphone, as PC audio devices that exist while the headset is
    /// connected. Windows needs usbip-win2 (see `unlink setup`); Linux uses pactl.
    #[arg(long, conflicts_with = "test_tone")]
    pub audio: bool,
    /// With --audio: leave the microphone off.
    #[arg(long, requires = "audio")]
    pub no_mic: bool,
    /// With --audio: do not make the headset's devices the default ones; pick them yourself.
    #[arg(long, requires = "audio")]
    pub keep_default_devices: bool,
    /// Ask the headset where its floor is (its play-area boundary) and give that height to the
    /// SteamVR driver. Not yet tried on a headset; if the headset does not answer, the fixed
    /// floor offset stays.
    #[arg(long, requires = "driver_link")]
    pub floor: bool,
    /// After launch, play a quiet 440 Hz test tone on the headset. Diagnostic.
    #[arg(long)]
    pub test_tone: bool,
    /// Print head pose, controller button changes (raw bits) and the microphone level while
    /// streaming.
    #[arg(long)]
    pub show_tracking: bool,
}

#[derive(Debug, Subcommand, PartialEq, Eq)]
pub enum Command {
    /// List headsets seen on the local network (not available: headsets do not advertise).
    Devices,
    /// Pair with a headset, confirming the on-screen code.
    Pair {
        #[command(flatten)]
        session: SessionArgs,
    },
    /// Show the paired headset and the current connection stage.
    Status,
    /// Forget the paired headset and delete its stored credentials.
    Forget,
    /// Wait for the paired headset, confirm it on this PC automatically, and serve its session.
    /// Repeats with bounded backoff until interrupted. Requires `unlink pair` first.
    Run {
        #[command(flatten)]
        session: SessionArgs,
    },
    /// Check that this PC has what Unlink needs (audio devices, SteamVR, the driver, a pairing).
    /// Changes nothing.
    Doctor,
    /// Plug the virtual USB headset into Windows without a headset session, to test it.
    /// Prints the audio levels each second.
    UsbAudio {
        /// Do not take over the default recording device.
        #[arg(long)]
        no_mic: bool,
        /// Do not take over the default playback or recording device.
        #[arg(long)]
        keep_default_devices: bool,
        /// Feed a 440 Hz tone to the microphone instead of silence.
        #[arg(long, conflicts_with = "no_mic")]
        tone: bool,
        /// Detach and exit after this many seconds (default: until Ctrl-C).
        #[arg(long)]
        seconds: Option<u64>,
    },
    /// Install what `doctor` found missing (Windows). Shows the plan and asks first.
    Setup {
        /// Folder of the Unlink SteamVR driver to register (contains driver.vrdrivermanifest).
        /// Default: an `unlink` folder shipped next to this program.
        #[arg(long)]
        driver_dir: Option<std::path::PathBuf>,
    },
    /// Advertise this PC to headsets over mDNS until interrupted (diagnostic).
    /// Only advertises: nothing accepts connections yet, so a headset that selects it will fail.
    Advertise {
        /// This PC's IPv4 address on the headset's network.
        #[arg(long)]
        address: std::net::Ipv4Addr,
        /// Port for the v2 service (the one this server will listen on).
        #[arg(long)]
        port: u16,
        /// Optional port for the legacy service.
        #[arg(long)]
        legacy_port: Option<u16>,
    },
    /// Developer tool: describe the transport frames in a hex string.
    /// Prints sizes and header fields only, never payload bytes.
    InspectFrames {
        /// Hex bytes; whitespace is ignored.
        hex: String,
    },
}

fn parse_eye_size(text: &str) -> Result<(u32, u32), String> {
    let wrong =
        || "expected WIDTHxHEIGHT with each side from 640 to 4096, e.g. 2064x2208".to_owned();
    let (w, h) = text.split_once(['x', 'X']).ok_or_else(wrong)?;
    let (w, h): (u32, u32) = (
        w.parse().map_err(|_| wrong())?,
        h.parse().map_err(|_| wrong())?,
    );
    if !(640..=4096).contains(&w) || !(640..=4096).contains(&h) {
        return Err(wrong());
    }
    Ok((w, h))
}
