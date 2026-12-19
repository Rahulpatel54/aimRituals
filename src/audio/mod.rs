use std::sync::Arc;
use std::time::Duration;

use bevy::audio::{
    AddAudioSource, AudioPlayer, AudioSink, AudioSource, ChannelCount, Decodable, PlaybackSettings,
    Sample, SampleRate, Source, Volume,
};
use bevy::prelude::*;
use bevy::reflect::TypePath;

use crate::app::states::AppState;
use crate::targets::events::{TargetHitEvent, TargetMissEvent, TargetSpawnedEvent};
use crate::targets::hit_detection::handle_fire_input;
use crate::targets::lifecycle::expire_targets;
use crate::training::TrainingModeSet;

const HIT_OGG: &[u8] = include_bytes!("../../assets/audio/hit.ogg");
const MISS_OGG: &[u8] = include_bytes!("../../assets/audio/miss.ogg");
const SPAWN_OGG: &[u8] = include_bytes!("../../assets/audio/target_spawn.ogg");

/// UI sound effect classes synthesized procedurally at startup (Option A: clicks/toggles/confirms/errors/launch).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiSfxKind {
    Click,
    ToggleOn,
    ToggleOff,
    Confirm,
    Error,
    Launch,
}

/// Event emitted by IPC or ECS systems to play a lightweight UI feedback sound.
#[derive(Message, Debug, Clone, Copy)]
pub struct UiSfxEvent(pub UiSfxKind);

/// Sound event classes with independent volume multipliers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundKind {
    Hit,
    Miss,
    Spawn,
}

/// Configurable audio gain levels persisted in settings.
#[derive(Resource, Debug, Clone, Copy)]
pub struct AudioSettings {
    pub master_volume: f32,
    pub hit_volume: f32,
    pub miss_volume: f32,
    pub spawn_volume: f32,
    pub ui_sfx_volume: f32,
    pub muted: bool,
    pub play_spawn_cue: bool,
    pub play_ui_sfx: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            master_volume: 0.85,
            hit_volume: 0.90,
            miss_volume: 0.55,
            spawn_volume: 0.22,
            ui_sfx_volume: 0.55,
            muted: false,
            play_spawn_cue: true,
            play_ui_sfx: true,
        }
    }
}

impl AudioSettings {
    /// Computes the clamped linear volume for `kind`, returning `0.0` when muted or disabled.
    #[inline]
    pub fn effective_volume(self, kind: SoundKind) -> f32 {
        if self.muted {
            return 0.0;
        }
        let channel = match kind {
            SoundKind::Hit => self.hit_volume,
            SoundKind::Miss => self.miss_volume,
            SoundKind::Spawn => {
                if self.play_spawn_cue {
                    self.spawn_volume
                } else {
                    0.0
                }
            }
        };
        (self.master_volume.clamp(0.0, 1.0)) * (channel.clamp(0.0, 1.0))
    }

    /// Computes effective linear volume for menu/UI sound effects.
    #[inline]
    pub fn effective_ui_volume(self) -> f32 {
        if self.muted || !self.play_ui_sfx {
            return 0.0;
        }
        (self.master_volume.clamp(0.0, 1.0)) * (self.ui_sfx_volume.clamp(0.0, 1.0))
    }
}

/// Pre-decoded PCM audio clip stored in memory so playback skips runtime Vorbis/WAV decoding.
#[derive(Asset, TypePath, Debug, Clone)]
pub struct DecodedPcmAudio {
    pub samples: Arc<[Sample]>,
    pub channels: ChannelCount,
    pub sample_rate: SampleRate,
}

/// Zero-allocation [`Source`] iterator over shared pre-decoded PCM samples.
#[derive(Debug, Clone)]
pub struct DecodedPcmSource {
    samples: Arc<[Sample]>,
    cursor: usize,
    channels: ChannelCount,
    sample_rate: SampleRate,
}

impl Iterator for DecodedPcmSource {
    type Item = Sample;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        let sample = self.samples.get(self.cursor).copied();
        if sample.is_some() {
            self.cursor += 1;
        }
        sample
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let rem = self.samples.len().saturating_sub(self.cursor);
        (rem, Some(rem))
    }
}

impl ExactSizeIterator for DecodedPcmSource {}

impl Source for DecodedPcmSource {
    #[inline]
    fn current_span_len(&self) -> Option<usize> {
        Some(self.samples.len().saturating_sub(self.cursor))
    }

    #[inline]
    fn channels(&self) -> ChannelCount {
        self.channels
    }

    #[inline]
    fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    #[inline]
    fn total_duration(&self) -> Option<Duration> {
        let denom = u64::from(u16::from(self.channels)) * u64::from(u32::from(self.sample_rate));
        if denom == 0 || self.samples.is_empty() {
            return Some(Duration::ZERO);
        }
        Some(Duration::from_secs_f64(
            self.samples.len() as f64 / denom as f64,
        ))
    }
}

impl Decodable for DecodedPcmAudio {
    type Decoder = DecodedPcmSource;

    fn decoder(&self) -> Self::Decoder {
        DecodedPcmSource {
            samples: Arc::clone(&self.samples),
            cursor: 0,
            channels: self.channels,
            sample_rate: self.sample_rate,
        }
    }
}

const AUDIO_VOICE_POOL_SIZE: usize = 10;

/// Cached `DecodedPcmAudio` handles and pooled voice entities created once at startup.
#[derive(Resource, Debug, Clone)]
pub struct GameAudioHandles {
    pub hit: Handle<DecodedPcmAudio>,
    pub miss: Handle<DecodedPcmAudio>,
    pub spawn: Handle<DecodedPcmAudio>,
    pub ui_click: Handle<DecodedPcmAudio>,
    pub ui_toggle_on: Handle<DecodedPcmAudio>,
    pub ui_toggle_off: Handle<DecodedPcmAudio>,
    pub ui_confirm: Handle<DecodedPcmAudio>,
    pub ui_error: Handle<DecodedPcmAudio>,
    pub ui_launch: Handle<DecodedPcmAudio>,
}

#[derive(Component)]
struct AudioVoiceSlot;

#[derive(Resource, Default)]
struct AudioVoicePool {
    entities: Vec<Entity>,
    cursor: usize,
}

impl AudioVoicePool {
    fn play_pooled(
        &mut self,
        commands: &mut Commands,
        sinks_q: &Query<&AudioSink, With<AudioVoiceSlot>>,
        handle: &Handle<DecodedPcmAudio>,
        volume: f32,
    ) {
        if self.entities.is_empty() {
            commands.spawn((
                AudioPlayer(handle.clone()),
                PlaybackSettings::DESPAWN.with_volume(Volume::Linear(volume)),
            ));
            return;
        }
        let len = self.entities.len();
        let mut chosen = self.entities[self.cursor % len];
        for offset in 0..len {
            let idx = (self.cursor + offset) % len;
            let candidate = self.entities[idx];
            let is_free = match sinks_q.get(candidate) {
                Ok(sink) => sink.empty(),
                Err(_) => true,
            };
            if is_free {
                chosen = candidate;
                self.cursor = (idx + 1) % len;
                break;
            }
        }
        if chosen == self.entities[self.cursor % len] {
            self.cursor = (self.cursor + 1) % len;
        }
        commands.entity(chosen).remove::<AudioSink>().insert((
            AudioPlayer(handle.clone()),
            PlaybackSettings::ONCE.with_volume(Volume::Linear(volume)),
        ));
    }
}

/// Plugin managing target hit, miss, spawn, and zero-bloat UI feedback sound effects.
pub struct GameAudioPlugin;

impl Plugin for GameAudioPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AudioSettings>()
            .init_resource::<AudioVoicePool>()
            .add_message::<UiSfxEvent>()
            .add_audio_source::<DecodedPcmAudio>()
            .add_systems(Startup, init_game_audio)
            .add_systems(
                Update,
                (
                    play_target_audio
                        .after(handle_fire_input)
                        .after(expire_targets)
                        .after(TrainingModeSet)
                        .run_if(in_state(AppState::Training))
                        .run_if(resource_exists::<GameAudioHandles>),
                    play_ui_sfx.run_if(resource_exists::<GameAudioHandles>),
                ),
            );
    }
}

const UI_SAMPLE_RATE_HZ: u32 = 48_000;

struct ToneSegment {
    freq_start_hz: f32,
    freq_end_hz: f32,
    delay_ms: f32,
    duration_ms: f32,
    decay: f32,
}

fn synthesize_ui_clip(segments: &[ToneSegment], peak_amp: f32) -> DecodedPcmAudio {
    let total_ms = segments
        .iter()
        .map(|s| s.delay_ms + s.duration_ms)
        .fold(0.0_f32, f32::max);
    let total_samples = ((total_ms / 1000.0) * UI_SAMPLE_RATE_HZ as f32).ceil() as usize;
    let mut buf = vec![0.0_f32; total_samples.max(1)];
    let sr = UI_SAMPLE_RATE_HZ as f32;
    let attack_samples = (0.002 * sr).max(1.0);

    for seg in segments {
        let start_idx = ((seg.delay_ms / 1000.0) * sr).round() as usize;
        let len_samples = ((seg.duration_ms / 1000.0) * sr).round() as usize;
        if len_samples == 0 || start_idx >= buf.len() {
            continue;
        }
        let mut phase = 0.0_f32;
        for local_i in 0..len_samples {
            let idx = start_idx + local_i;
            if idx >= buf.len() {
                break;
            }
            let t = local_i as f32 / (len_samples as f32);
            let freq = seg.freq_start_hz + (seg.freq_end_hz - seg.freq_start_hz) * t;
            phase += std::f32::consts::TAU * freq / sr;

            let attack = if (local_i as f32) < attack_samples {
                let u = local_i as f32 / attack_samples;
                0.5 - 0.5 * (u * std::f32::consts::PI).cos()
            } else {
                1.0
            };
            let release = (1.0 - t).powf(seg.decay.max(0.5));
            let wave = phase.sin() * 0.85 + (phase * 2.0).sin() * 0.15;
            buf[idx] += wave * attack * release * peak_amp;
        }
    }

    for s in &mut buf {
        *s = s.clamp(-1.0, 1.0);
    }

    DecodedPcmAudio {
        samples: Arc::from(buf),
        channels: ChannelCount::new(1).expect("non-zero channel count"),
        sample_rate: SampleRate::new(UI_SAMPLE_RATE_HZ).expect("non-zero sample rate"),
    }
}

fn build_ui_clip(kind: UiSfxKind) -> DecodedPcmAudio {
    match kind {
        UiSfxKind::Click => synthesize_ui_clip(
            &[ToneSegment {
                freq_start_hz: 960.0,
                freq_end_hz: 520.0,
                delay_ms: 0.0,
                duration_ms: 18.0,
                decay: 2.2,
            }],
            0.18,
        ),
        UiSfxKind::ToggleOn => synthesize_ui_clip(
            &[
                ToneSegment {
                    freq_start_hz: 620.0,
                    freq_end_hz: 880.0,
                    delay_ms: 0.0,
                    duration_ms: 34.0,
                    decay: 1.8,
                },
                ToneSegment {
                    freq_start_hz: 1180.0,
                    freq_end_hz: 1320.0,
                    delay_ms: 10.0,
                    duration_ms: 28.0,
                    decay: 2.0,
                },
            ],
            0.14,
        ),
        UiSfxKind::ToggleOff => synthesize_ui_clip(
            &[ToneSegment {
                freq_start_hz: 760.0,
                freq_end_hz: 470.0,
                delay_ms: 0.0,
                duration_ms: 34.0,
                decay: 1.9,
            }],
            0.15,
        ),
        UiSfxKind::Confirm => synthesize_ui_clip(
            &[
                ToneSegment {
                    freq_start_hz: 587.3,
                    freq_end_hz: 587.3,
                    delay_ms: 0.0,
                    duration_ms: 52.0,
                    decay: 1.6,
                },
                ToneSegment {
                    freq_start_hz: 880.0,
                    freq_end_hz: 880.0,
                    delay_ms: 36.0,
                    duration_ms: 72.0,
                    decay: 2.0,
                },
            ],
            0.17,
        ),
        UiSfxKind::Error => synthesize_ui_clip(
            &[
                ToneSegment {
                    freq_start_hz: 230.0,
                    freq_end_hz: 180.0,
                    delay_ms: 0.0,
                    duration_ms: 34.0,
                    decay: 1.8,
                },
                ToneSegment {
                    freq_start_hz: 190.0,
                    freq_end_hz: 145.0,
                    delay_ms: 36.0,
                    duration_ms: 48.0,
                    decay: 2.0,
                },
            ],
            0.20,
        ),
        UiSfxKind::Launch => synthesize_ui_clip(
            &[
                ToneSegment {
                    freq_start_hz: 360.0,
                    freq_end_hz: 720.0,
                    delay_ms: 0.0,
                    duration_ms: 105.0,
                    decay: 1.8,
                },
                ToneSegment {
                    freq_start_hz: 720.0,
                    freq_end_hz: 1080.0,
                    delay_ms: 28.0,
                    duration_ms: 82.0,
                    decay: 2.2,
                },
            ],
            0.16,
        ),
    }
}

/// Decodes OGG Vorbis once at startup into frame-aligned `f32` PCM samples using a reusable scratch buffer.
fn decode_ogg_to_pcm_with_scratch(
    ogg_bytes: &'static [u8],
    scratch: &mut Vec<Sample>,
) -> DecodedPcmAudio {
    let raw = AudioSource {
        bytes: Arc::from(ogg_bytes),
    };
    let decoder = <AudioSource as Decodable>::decoder(&raw);
    let channels = decoder.channels();
    let sample_rate = decoder.sample_rate();
    scratch.clear();
    scratch.extend(decoder);
    let stride = usize::from(u16::from(channels)).max(1);
    let aligned_len = scratch.len() - (scratch.len() % stride);
    scratch.truncate(aligned_len);

    DecodedPcmAudio {
        samples: Arc::from(scratch.as_slice()),
        channels,
        sample_rate,
    }
}

#[cfg(test)]
fn decode_ogg_to_pcm(ogg_bytes: &'static [u8]) -> DecodedPcmAudio {
    let mut scratch = Vec::with_capacity(8_192);
    decode_ogg_to_pcm_with_scratch(ogg_bytes, &mut scratch)
}

fn init_game_audio(
    mut commands: Commands,
    mut voice_pool: ResMut<AudioVoicePool>,
    audio_assets: Option<ResMut<Assets<DecodedPcmAudio>>>,
) {
    let Some(mut assets) = audio_assets else {
        tracing::warn!("Assets<DecodedPcmAudio> unavailable; audio playback disabled");
        return;
    };

    let mut scratch = Vec::with_capacity(16_384);
    let hit_pcm = decode_ogg_to_pcm_with_scratch(HIT_OGG, &mut scratch);
    let miss_pcm = decode_ogg_to_pcm_with_scratch(MISS_OGG, &mut scratch);
    let spawn_pcm = decode_ogg_to_pcm_with_scratch(SPAWN_OGG, &mut scratch);
    drop(scratch);

    tracing::info!(
        hit_samples = hit_pcm.samples.len(),
        miss_samples = miss_pcm.samples.len(),
        spawn_samples = spawn_pcm.samples.len(),
        "Pre-decoded embedded target audio clips into PCM buffers"
    );

    let hit = assets.add(hit_pcm);
    let miss = assets.add(miss_pcm);
    let spawn = assets.add(spawn_pcm);
    let ui_click = assets.add(build_ui_clip(UiSfxKind::Click));
    let ui_toggle_on = assets.add(build_ui_clip(UiSfxKind::ToggleOn));
    let ui_toggle_off = assets.add(build_ui_clip(UiSfxKind::ToggleOff));
    let ui_confirm = assets.add(build_ui_clip(UiSfxKind::Confirm));
    let ui_error = assets.add(build_ui_clip(UiSfxKind::Error));
    let ui_launch = assets.add(build_ui_clip(UiSfxKind::Launch));

    voice_pool.entities.clear();
    voice_pool.entities.reserve(AUDIO_VOICE_POOL_SIZE);
    for _ in 0..AUDIO_VOICE_POOL_SIZE {
        voice_pool
            .entities
            .push(commands.spawn(AudioVoiceSlot).id());
    }

    commands.insert_resource(GameAudioHandles {
        hit,
        miss,
        spawn,
        ui_click,
        ui_toggle_on,
        ui_toggle_off,
        ui_confirm,
        ui_error,
        ui_launch,
    });
}

fn play_ui_sfx(
    mut commands: Commands,
    handles: Res<GameAudioHandles>,
    settings: Res<AudioSettings>,
    mut voice_pool: ResMut<AudioVoicePool>,
    sinks_q: Query<&AudioSink, With<AudioVoiceSlot>>,
    mut events: MessageReader<UiSfxEvent>,
) {
    let mut selected: Option<UiSfxKind> = None;
    for ev in events.read() {
        selected = Some(ev.0);
    }
    let Some(kind) = selected else {
        return;
    };
    let vol = settings.effective_ui_volume();
    if vol <= 0.001 {
        return;
    }
    let handle = match kind {
        UiSfxKind::Click => &handles.ui_click,
        UiSfxKind::ToggleOn => &handles.ui_toggle_on,
        UiSfxKind::ToggleOff => &handles.ui_toggle_off,
        UiSfxKind::Confirm => &handles.ui_confirm,
        UiSfxKind::Error => &handles.ui_error,
        UiSfxKind::Launch => &handles.ui_launch,
    };
    voice_pool.play_pooled(&mut commands, &sinks_q, handle, vol);
}

#[allow(clippy::too_many_arguments)]
fn play_target_audio(
    mut commands: Commands,
    handles: Res<GameAudioHandles>,
    settings: Res<AudioSettings>,
    mut voice_pool: ResMut<AudioVoicePool>,
    sinks_q: Query<&AudioSink, With<AudioVoiceSlot>>,
    mut hit_events: MessageReader<TargetHitEvent>,
    mut miss_events: MessageReader<TargetMissEvent>,
    mut spawn_events: MessageReader<TargetSpawnedEvent>,
) {
    let has_hit = hit_events.read().next().is_some();
    hit_events.clear();
    if has_hit {
        let vol = settings.effective_volume(SoundKind::Hit);
        if vol > 0.001 {
            voice_pool.play_pooled(&mut commands, &sinks_q, &handles.hit, vol);
        }
    }

    let has_miss = miss_events.read().next().is_some();
    miss_events.clear();
    if has_miss {
        let vol = settings.effective_volume(SoundKind::Miss);
        if vol > 0.001 {
            voice_pool.play_pooled(&mut commands, &sinks_q, &handles.miss, vol);
        }
    }

    let has_spawn = spawn_events.read().next().is_some();
    spawn_events.clear();
    if has_spawn {
        let vol = settings.effective_volume(SoundKind::Spawn);
        if vol > 0.001 {
            voice_pool.play_pooled(&mut commands, &sinks_q, &handles.spawn, vol);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_ogg_assets_have_valid_headers_and_stay_under_budget() {
        assert!(HIT_OGG.starts_with(b"OggS"), "hit.ogg must be OGG Vorbis");
        assert!(MISS_OGG.starts_with(b"OggS"), "miss.ogg must be OGG Vorbis");
        assert!(
            SPAWN_OGG.starts_with(b"OggS"),
            "target_spawn.ogg must be OGG Vorbis"
        );
        let total_bytes = HIT_OGG.len() + MISS_OGG.len() + SPAWN_OGG.len();
        assert!(
            total_bytes < 200 * 1024,
            "audio bundle exceeded 200KB limit: {total_bytes} bytes"
        );
    }

    #[test]
    fn audio_settings_scales_and_mutes_cleanly() {
        let mut settings = AudioSettings {
            master_volume: 0.5,
            hit_volume: 0.8,
            miss_volume: 1.5,
            spawn_volume: 0.4,
            ui_sfx_volume: 0.6,
            muted: false,
            play_spawn_cue: true,
            play_ui_sfx: true,
        };

        assert!((settings.effective_volume(SoundKind::Hit) - 0.4).abs() < 1e-6);
        assert!((settings.effective_volume(SoundKind::Miss) - 0.5).abs() < 1e-6);
        assert!((settings.effective_volume(SoundKind::Spawn) - 0.2).abs() < 1e-6);
        assert!((settings.effective_ui_volume() - 0.3).abs() < 1e-6);

        settings.play_spawn_cue = false;
        assert_eq!(settings.effective_volume(SoundKind::Spawn), 0.0);

        settings.play_ui_sfx = false;
        assert_eq!(settings.effective_ui_volume(), 0.0);

        settings.muted = true;
        assert_eq!(settings.effective_volume(SoundKind::Hit), 0.0);
        assert_eq!(settings.effective_volume(SoundKind::Miss), 0.0);
    }

    #[test]
    fn procedural_ui_sfx_clips_stay_short_and_normalized() {
        for kind in [
            UiSfxKind::Click,
            UiSfxKind::ToggleOn,
            UiSfxKind::ToggleOff,
            UiSfxKind::Confirm,
            UiSfxKind::Error,
            UiSfxKind::Launch,
        ] {
            let clip = build_ui_clip(kind);
            assert!(!clip.samples.is_empty());
            assert!(clip.samples.len() <= UI_SAMPLE_RATE_HZ as usize / 5);
            assert!(clip.samples.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        }
    }

    #[test]
    fn decoded_pcm_clips_decode_and_play_cleanly() {
        for bytes in [HIT_OGG, MISS_OGG, SPAWN_OGG] {
            let pcm = decode_ogg_to_pcm(bytes);
            assert!(
                !pcm.samples.is_empty(),
                "decoded PCM clip should have samples"
            );
            let ch = usize::from(u16::from(pcm.channels));
            assert_eq!(pcm.samples.len() % ch, 0);
            let mut src = pcm.decoder();
            assert_eq!(src.current_span_len(), Some(pcm.samples.len()));
            assert!(src.total_duration().is_some_and(|d| !d.is_zero()));
            let count = (&mut src).count();
            assert_eq!(count, pcm.samples.len());
            assert_eq!(src.current_span_len(), Some(0));
            assert!(src.is_exhausted());
        }
    }
}
