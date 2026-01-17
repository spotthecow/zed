//! GPU-accelerated video player with GPUI integration.
//!
//! This crate provides a video player optimized for live streaming with:
//! - Hardware-accelerated decoding via VideoToolbox (macOS)
//! - Zero-copy frame presentation via CVPixelBuffer → surface element
//! - Minimal latency for live streaming (<1s from live edge)
//!
//! # Example
//!
//! ```ignore
//! use video_player::{VideoPlayer, VideoCodec, ParameterSets, nal};
//!
//! // Extract parameter sets from stream
//! let (sps, pps) = nal::extract_h264_parameter_sets(&stream_data)?;
//!
//! // Create player
//! let player = cx.new(|cx| {
//!     VideoPlayer::new(
//!         VideoCodec::H264,
//!         ParameterSets { sps, pps, vps: None },
//!         window,
//!         cx,
//!     ).unwrap()
//! });
//!
//! // Decode frames
//! player.update(cx, |player, cx| {
//!     let avcc_data = nal::annex_b_to_avcc(&annex_b_frame)?;
//!     player.decode_frame(VideoFrame {
//!         data: avcc_data,
//!         pts_microseconds: pts,
//!         dts_microseconds: dts,
//!         is_keyframe: nal::is_h264_keyframe(&annex_b_frame),
//!     }, cx)?;
//!     player.play(cx);
//!     Ok(())
//! });
//! ```

use anyhow::Result;
use gpui::{Context, Empty, EventEmitter, IntoElement, Render, Window};

pub mod nal;

#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "macos")]
pub use macos::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoCodec {
    H264,
    Hevc,
}

#[derive(Debug, Clone)]
pub struct VideoConfig {
    pub codec: VideoCodec,
    pub width: u32,
    pub height: u32,
    pub frame_rate: f64,
}

#[derive(Debug)]
pub enum VideoPlayerEvent {
    FrameReady,
    DecoderError(String),
    EndOfStream,
}

pub trait VideoFrameSource: Send + 'static {
    fn next_frame(&mut self) -> Option<VideoFrame>;
}

#[derive(Clone)]
pub struct VideoFrame {
    pub data: Vec<u8>,
    pub pts_microseconds: i64,
    pub dts_microseconds: i64,
    pub is_keyframe: bool,
}

pub struct ParameterSets {
    pub sps: Vec<u8>,
    pub pps: Vec<u8>,
    pub vps: Option<Vec<u8>>,
}

#[cfg(not(target_os = "macos"))]
pub struct VideoPlayer {
    _phantom: std::marker::PhantomData<()>,
}

#[cfg(not(target_os = "macos"))]
impl VideoPlayer {
    pub fn new(
        _codec: VideoCodec,
        _parameter_sets: ParameterSets,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Result<Self> {
        anyhow::bail!("Video playback is only supported on macOS currently")
    }
}

#[cfg(not(target_os = "macos"))]
impl EventEmitter<VideoPlayerEvent> for VideoPlayer {}

#[cfg(not(target_os = "macos"))]
impl Render for VideoPlayer {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}
