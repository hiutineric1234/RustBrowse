//! Windual's original timer samples. Gain is private to this cue and never
//! touches a game's mute flag, the music player, or the Windows mixer.
use rodio::{buffer::SamplesBuffer, DeviceSinkBuilder, MixerDeviceSink, Player};
use serde::{Deserialize, Serialize};

const GLASS: &[u8] = include_bytes!("../../assets/sounds/Glass.wav");
const WOOD: &[u8] = include_bytes!("../../assets/sounds/Wood.wav");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tone {
    Wood,
    Glass,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alarm {
    pub tone: Tone,
    pub level: u8,
    pub plays: u8,
}

impl Default for Alarm {
    fn default() -> Self {
        Self {
            tone: Tone::Wood,
            level: 80,
            plays: 3,
        }
    }
}

impl Alarm {
    pub fn normalized(self) -> Self {
        Self {
            level: self.level.min(100),
            plays: self.plays.clamp(1, 3),
            ..self
        }
    }

    pub fn enabled(self) -> bool {
        self.tone != Tone::Off && self.level != 0
    }

    // Both embedded clips use a canonical 44-byte stereo PCM16 WAV header.
    // Preserve TimerSound.cs's integer truncation and 160 ms gap exactly.
    fn samples(self) -> Option<SamplesBuffer> {
        let cue = self.normalized();
        if !cue.enabled() {
            return None;
        }
        let wav = if cue.tone == Tone::Wood { WOOD } else { GLASS };
        let channels = u16::from_le_bytes(wav[22..24].try_into().ok()?);
        let rate = u32::from_le_bytes(wav[24..28].try_into().ok()?);
        let gap = (rate * 160 / 1000) as usize * usize::from(channels);
        let clip = &wav[44..];
        let plays = usize::from(cue.plays);
        let mut data = Vec::with_capacity(clip.len() / 2 * plays + gap * (plays - 1));
        data.extend(clip.as_chunks::<2>().0.iter().map(|pair| {
            let value = i32::from(i16::from_le_bytes(*pair));
            (value * i32::from(cue.level) / 100) as f32 / 32768.
        }));
        for _ in 1..plays {
            data.resize(data.len() + gap, 0.);
            data.extend_from_within(..clip.len() / 2);
        }
        Some(SamplesBuffer::new(
            channels.try_into().ok()?,
            rate.try_into().ok()?,
            data,
        ))
    }
}

#[derive(Default)]
pub struct Voice {
    output: Option<(Player, MixerDeviceSink)>,
    preview: bool,
    #[cfg(debug_assertions)]
    pub rendered: usize,
}

impl Voice {
    fn connect(mixer: &rodio::mixer::Mixer, samples: SamplesBuffer) -> Player {
        // The mixer reads the channel layout at attach time. Queue the stereo
        // clip first so the first audio block also has the correct format.
        let (player, source) = Player::new();
        player.append(samples);
        mixer.add(source);
        player
    }

    pub fn previewing(&self) -> bool {
        self.preview && self.active()
    }

    pub fn stop_preview(&mut self) {
        if self.previewing() {
            self.stop();
        }
    }

    pub fn preview(&mut self, cue: Alarm, probe: bool) -> Result<(), &'static str> {
        if self.previewing() {
            self.stop();
        } else {
            self.play(cue, probe)?;
            self.preview = self.active();
        }
        Ok(())
    }

    // Lazy and single-voice. Repeated previews replace one another. The game
    // stays responsive while the device consumes the finite sample buffer.
    pub fn play(&mut self, cue: Alarm, probe: bool) -> Result<(), &'static str> {
        self.stop();
        let Some(samples) = cue.samples() else {
            return Ok(());
        };
        if probe {
            #[cfg(debug_assertions)]
            {
                // Route probes through the real player and mixer without a
                // speaker. Check every output sample including the last repeat.
                use rodio::Source;
                let (mixer, mut output) =
                    rodio::mixer::mixer(samples.channels(), samples.sample_rate());
                let _player = Self::connect(&mixer, samples.clone());
                let mut audible = false;
                for expected in samples {
                    audible |= expected != 0.;
                    if output.next() != Some(expected) {
                        return Err("Incorrect timer sound output.");
                    }
                }
                if audible {
                    self.rendered += 1;
                }
            }
            return Ok(());
        }
        let mut device = DeviceSinkBuilder::open_default_sink()
            .map_err(|_| "Timer sound unavailable. Check your audio output.")?;
        device.log_on_drop(false);
        let player = Self::connect(device.mixer(), samples);
        self.output = Some((player, device));
        Ok(())
    }

    pub fn active(&self) -> bool {
        self.output.is_some()
    }

    pub fn collect(&mut self) -> bool {
        if self.output.as_ref().is_some_and(|(p, _)| p.empty()) {
            let preview = self.preview;
            self.stop();
            return preview;
        }
        false
    }

    pub fn stop(&mut self) {
        self.output = None;
        self.preview = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::Source;
    use sha2::{Digest, Sha256};

    #[test]
    fn original_windual_clips_gain_spacing_and_repeats() {
        // The fourth column is the PCM payload hash returned by the original
        // HardwareBar.TimerSound.Cue(tone, 80, 3), excluding its WAV header.
        for (tone, wav, hash, hardware_bar_pcm) in [
            (
                Tone::Wood,
                WOOD,
                "a425b57431c5e02ea2076b72b8ad6d72f662bffa63440225b9a9515e75f51d9c",
                "9c0396b5af91f6dfe83744e576eaaa82bfb69f81113286bb81be97d8148219e7",
            ),
            (
                Tone::Glass,
                GLASS,
                "d6893ba81ca9d4e47ea84f49cb3773967cc16ef47070d35fdbcbd9f69fdafd01",
                "b843ef2a8ac34c0955ef04dc0682a55a3e888d3fd1b7a9d3eddef2bb7c09bd4c",
            ),
        ] {
            assert_eq!(format!("{:x}", Sha256::digest(wav)), hash);
            assert_eq!(&wav[36..40], b"data");
            assert_eq!(&wav[20..24], &[1, 0, 2, 0]);
            assert_eq!(&wav[34..36], &[16, 0]);
            let buffer = Alarm {
                tone,
                ..Alarm::default()
            }
            .samples()
            .unwrap();
            assert_eq!(buffer.channels().get(), 2);
            assert_eq!(buffer.sample_rate().get(), 48000);
            let (mixer, output) = rodio::mixer::mixer(buffer.channels(), buffer.sample_rate());
            let _player = Voice::connect(&mixer, buffer.clone());
            let samples: Vec<_> = buffer.collect();
            let pcm: Vec<_> = output
                .take(samples.len())
                .flat_map(|s| ((s * 32768.) as i16).to_le_bytes())
                .collect();
            assert_eq!(format!("{:x}", Sha256::digest(pcm)), hardware_bar_pcm);
            let n = (wav.len() - 44) / 2;
            let gap = 48000 * 2 * 160 / 1000;
            assert_eq!(samples.len(), n * 3 + 2 * gap);
            assert!(samples[..n].iter().any(|s| s.abs() > 0.01));
            for (i, pair) in wav[44..].as_chunks::<2>().0.iter().enumerate() {
                let pcm = i32::from(i16::from_le_bytes(*pair));
                assert_eq!(samples[i] * 32768., (pcm * 80 / 100) as f32);
            }
            for start in [n + gap, (n + gap) * 2] {
                assert!(samples[start - gap..start].iter().all(|v| *v == 0.));
                assert_eq!(&samples[..n], &samples[start..start + n]);
            }
        }
    }

    #[test]
    #[cfg(debug_assertions)]
    fn preview_and_alarm_each_reach_the_stereo_mixer_once() {
        let mut voice = Voice::default();
        voice.preview(Alarm::default(), true).unwrap();
        assert_eq!(voice.rendered, 1);
        assert!(!voice.active());
        voice
            .play(
                Alarm {
                    tone: Tone::Glass,
                    level: 35,
                    plays: 2,
                },
                true,
            )
            .unwrap();
        voice
            .play(
                Alarm {
                    tone: Tone::Off,
                    ..Alarm::default()
                },
                true,
            )
            .unwrap();
        assert_eq!(voice.rendered, 2);
    }

    #[test]
    fn silent_alerts_never_open_an_audio_device() {
        let mut voice = Voice::default();
        for cue in [
            Alarm {
                tone: Tone::Off,
                ..Alarm::default()
            },
            Alarm {
                level: 0,
                ..Alarm::default()
            },
        ] {
            assert!(cue.samples().is_none());
            voice.play(cue, false).unwrap();
            assert!(!voice.active());
        }
    }
}
