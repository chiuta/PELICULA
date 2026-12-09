// SPDX-License-Identifier: Apache-2.0
//! PELICULA — captură de ecran pe Wayland.
//!
//! Pe Wayland un program nu poate citi direct ecranul; singura cale publică este portalul
//! `org.freedesktop.portal.ScreenCast` (xdg-desktop-portal), care, după acordul utilizatorului,
//! întoarce un nod video PipeWire și un descriptor de fișier către PipeWire. Nodul este apoi
//! consumat de un program extern (`gst-launch-1.0` cu elementul `pipewiresrc`), pornit ca proces.
//!
//! - [`detect`] și [`pipeline`] se compilează mereu și conțin numai funcții pure, testate;
//! - [`portal`] există doar cu `--features portal` (aduce `ashpd`/`zbus`) și nu a putut fi
//!   exercitat la rulare în mediul de dezvoltare (fără compozitor Wayland, fără PipeWire, fără D-Bus).
//!
//! Proveniență (clean-room): specificația publică xdg-desktop-portal ScreenCast, documentația
//! publică GStreamer (`gst-launch-1.0`, `pipewiresrc`, `videorate`, `x264enc`, `openh264enc`,
//! `matroskamux`, `filesink`), documentația FFmpeg și documentația bibliotecii `ashpd`.

pub mod detect;
pub mod pipeline;
#[cfg(feature = "portal")]
pub mod portal;

pub use detect::{
    choose_backend, detect_backend, detect_session, diagnose, ffmpeg_lists_pipewire, gst_inspect_reports_element, load_restore_token, probe_system,
    save_restore_token, session_from_env, CaptureBackend, H264Encoder, SessionKind, SystemProbe,
};
pub use pipeline::{gst_launch_args, gst_quote, recorder_command, RecordSpec};
#[cfg(feature = "portal")]
pub use portal::{request_screencast, spawn_recorder, stop, ScreencastOptions, ScreencastStream};
