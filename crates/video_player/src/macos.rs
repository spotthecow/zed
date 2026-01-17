//! macOS-specific video player implementation using VideoToolbox.

use crate::{ParameterSets, VideoCodec, VideoFrame, VideoPlayerEvent};
use anyhow::Result;
use core_video::pixel_buffer::CVPixelBuffer;
use gpui::{Context, Empty, EventEmitter, IntoElement, Render, Styled, Task, Window};
use media::video_toolbox::{self, DecodedFrame, VideoDecoder};
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

const MAX_FRAME_QUEUE_SIZE: usize = 3;
const LIVE_LATENCY_TARGET: Duration = Duration::from_millis(500);

pub struct VideoPlayer {
    decoder: Arc<Mutex<VideoDecoder>>,
    current_frame: Option<CVPixelBuffer>,
    frame_queue: VecDeque<QueuedFrame>,
    playback_state: PlaybackState,
    presentation_task: Option<Task<()>>,
    config: PlayerConfig,
}

struct QueuedFrame {
    pixel_buffer: CVPixelBuffer,
    presentation_time_us: i64,
    queued_at: Instant,
}

#[derive(Clone)]
pub struct PlayerConfig {
    pub live_mode: bool,
    pub target_latency: Duration,
    pub max_queue_size: usize,
}

impl Default for PlayerConfig {
    fn default() -> Self {
        Self {
            live_mode: true,
            target_latency: LIVE_LATENCY_TARGET,
            max_queue_size: MAX_FRAME_QUEUE_SIZE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlaybackState {
    Stopped,
    Playing,
    Paused,
}

impl VideoPlayer {
    pub fn new(
        codec: VideoCodec,
        parameter_sets: ParameterSets,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Self> {
        Self::with_config(codec, parameter_sets, PlayerConfig::default(), window, cx)
    }

    pub fn with_config(
        codec: VideoCodec,
        parameter_sets: ParameterSets,
        config: PlayerConfig,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Result<Self> {
        let decoder = match codec {
            VideoCodec::H264 => VideoDecoder::new_h264(&parameter_sets.sps, &parameter_sets.pps)?,
            VideoCodec::Hevc => {
                let vps = parameter_sets
                    .vps
                    .as_ref()
                    .ok_or_else(|| anyhow::anyhow!("HEVC requires VPS parameter set"))?;
                VideoDecoder::new_hevc(vps, &parameter_sets.sps, &parameter_sets.pps)?
            }
        };

        let decoder = Arc::new(Mutex::new(decoder));

        let player = Self {
            decoder,
            current_frame: None,
            frame_queue: VecDeque::with_capacity(config.max_queue_size),
            playback_state: PlaybackState::Stopped,
            presentation_task: None,
            config,
        };

        Ok(player)
    }

    pub fn decode_frame(&mut self, frame: VideoFrame, cx: &mut Context<Self>) -> Result<()> {
        let pts = video_toolbox::make_time(frame.pts_microseconds, 1_000_000);
        let dts = video_toolbox::make_time(frame.dts_microseconds, 1_000_000);

        self.decoder
            .lock()
            .decode_frame(&frame.data, pts, dts, frame.is_keyframe)?;

        self.collect_decoded_frames(cx);

        Ok(())
    }

    fn collect_decoded_frames(&mut self, cx: &mut Context<Self>) {
        let frames: Vec<DecodedFrame> = {
            let decoder = self.decoder.lock();
            std::iter::from_fn(|| decoder.try_receive_frame()).collect()
        };

        for decoded in frames {
            self.enqueue_frame(decoded, cx);
        }
    }

    fn enqueue_frame(&mut self, decoded: DecodedFrame, cx: &mut Context<Self>) {
        let pts_us = {
            let seconds = video_toolbox::time_get_seconds(decoded.presentation_time);
            (seconds * 1_000_000.0) as i64
        };

        let queued = QueuedFrame {
            pixel_buffer: decoded.pixel_buffer,
            presentation_time_us: pts_us,
            queued_at: Instant::now(),
        };

        if self.config.live_mode && self.frame_queue.len() >= self.config.max_queue_size {
            self.frame_queue.pop_front();
            log::debug!("Dropped frame to maintain live latency");
        }

        self.frame_queue.push_back(queued);

        if self.playback_state == PlaybackState::Playing {
            self.present_next_frame(cx);
        }

        cx.emit(VideoPlayerEvent::FrameReady);
    }

    pub fn play(&mut self, cx: &mut Context<Self>) {
        self.playback_state = PlaybackState::Playing;
        self.present_next_frame(cx);
    }

    pub fn pause(&mut self) {
        self.playback_state = PlaybackState::Paused;
    }

    pub fn stop(&mut self) {
        self.playback_state = PlaybackState::Stopped;
        self.frame_queue.clear();
        self.current_frame = None;
    }

    pub fn is_playing(&self) -> bool {
        self.playback_state == PlaybackState::Playing
    }

    fn present_next_frame(&mut self, cx: &mut Context<Self>) {
        if self.playback_state != PlaybackState::Playing {
            return;
        }

        if let Some(queued) = self.frame_queue.pop_front() {
            self.current_frame = Some(queued.pixel_buffer);
            cx.notify();

            if !self.frame_queue.is_empty() {
                let delay = self.calculate_frame_delay(&queued);
                if delay > Duration::ZERO {
                    self.presentation_task = Some(cx.spawn(|this, mut cx| async move {
                        cx.background_executor().timer(delay).await;
                        this.update(&mut cx, |this, cx| {
                            this.present_next_frame(cx);
                        })
                        .ok();
                    }));
                } else {
                    self.present_next_frame(cx);
                }
            }
        }
    }

    fn calculate_frame_delay(&self, _frame: &QueuedFrame) -> Duration {
        if self.config.live_mode {
            Duration::ZERO
        } else {
            Duration::from_millis(16)
        }
    }

    pub fn flush(&mut self, cx: &mut Context<Self>) -> Result<()> {
        self.decoder.lock().flush()?;
        self.collect_decoded_frames(cx);
        Ok(())
    }

    pub fn current_queue_depth(&self) -> usize {
        self.frame_queue.len()
    }

    pub fn estimated_latency(&self) -> Duration {
        if let Some(front) = self.frame_queue.front() {
            front.queued_at.elapsed()
        } else {
            Duration::ZERO
        }
    }
}

impl EventEmitter<VideoPlayerEvent> for VideoPlayer {}

impl Render for VideoPlayer {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(ref frame) = self.current_frame {
            gpui::surface(frame.clone()).size_full().into_any_element()
        } else {
            Empty.into_any_element()
        }
    }
}

impl Drop for VideoPlayer {
    fn drop(&mut self) {
        self.stop();
    }
}
