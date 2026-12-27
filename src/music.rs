//! User-selected audio only. The queue is memory-only and the output device is
//! opened lazily, when a track starts. No changes to the system mixer.
use rodio::{
    ChannelCount, Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, SampleRate, Source,
};
use std::{
    fs::File,
    path::PathBuf,
    sync::{
        atomic::{AtomicU16, Ordering},
        Arc,
    },
    time::Duration,
};
use windows::{
    core::w,
    Win32::{
        Foundation::HWND,
        System::Com::*,
        UI::Shell::{Common::COMDLG_FILTERSPEC, *},
    },
};

pub const MAX: u16 = 500;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Open,
    Toggle,
    Step(i32),
    Seek(i32),
    Clear,
    Boost,
    Level(u16),
    Adjust(i16),
}
#[derive(Clone, Copy, Debug)]
pub struct Volume {
    pub boost: bool,
    pub level: u16,
}
impl Default for Volume {
    fn default() -> Self {
        Self {
            boost: false,
            level: 100,
        }
    }
}
impl Volume {
    pub fn max(self) -> u16 {
        if self.boost {
            MAX
        } else {
            100
        }
    }
    pub fn change(&mut self, c: Control) {
        let v = match c {
            Control::Boost => {
                self.boost = !self.boost;
                self.level
            }
            Control::Level(v) => v,
            Control::Adjust(delta) => self.level.saturating_add_signed(delta),
            _ => return,
        };
        self.level = v.min(self.max());
    }
}
fn shape(x: f32, level: f32) -> f32 {
    let value = x * level;
    if !value.is_finite() {
        return 0.;
    }
    if value.abs() <= 0.85 || level <= 1. {
        return value.clamp(-1., 1.);
    }
    value.signum() * (0.85 + 0.15 * ((value.abs() - 0.85) / 0.15).tanh())
}
// Match the web player's soft knee. Ramp changes to avoid a sudden gain step.
struct Gain<S> {
    input: S,
    level: Arc<AtomicU16>,
    factor: f32,
    slew: f32,
}
impl<S: Source> Gain<S> {
    fn new(input: S, level: Arc<AtomicU16>) -> Self {
        let factor = f32::from(level.load(Ordering::Relaxed)) / 100.;
        let slew =
            1. / (input.sample_rate().get() as f32 * f32::from(input.channels().get()) * 0.015);
        Self {
            input,
            level,
            factor,
            slew,
        }
    }
}
impl<S: Source> Iterator for Gain<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let x = self.input.next()?;
        let target = f32::from(self.level.load(Ordering::Relaxed)) / 100.;
        self.factor += (target - self.factor).clamp(-self.slew, self.slew);
        Some(shape(x, self.factor))
    }
}
impl<S: Source> Source for Gain<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.input.current_span_len()
    }
    fn channels(&self) -> ChannelCount {
        self.input.channels()
    }
    fn sample_rate(&self) -> SampleRate {
        self.input.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.input.total_duration()
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        self.input.try_seek(pos)
    }
}
struct Output {
    player: Player,
    level: Arc<AtomicU16>,
    _device: MixerDeviceSink,
}
#[derive(Default)]
pub struct Music {
    tracks: Vec<PathBuf>,
    pub index: usize,
    pub volume: Volume,
    output: Option<Output>,
    pub duration: Option<Duration>,
}
impl Music {
    pub fn count(&self) -> usize {
        self.tracks.len()
    }
    pub fn name(&self) -> String {
        self.tracks
            .get(self.index)
            .and_then(|p| p.file_name())
            .map(|f| crate::model::clean_title(&f.to_string_lossy()))
            .unwrap_or_else(|| "Choose music from this device".to_owned())
    }
    pub fn position(&self) -> Duration {
        self.output
            .as_ref()
            .map(|o| o.player.get_pos())
            .unwrap_or_default()
    }
    pub fn playing(&self) -> bool {
        self.output.as_ref().is_some_and(|o| !o.player.is_paused())
    }
    pub fn play_files(&mut self, paths: Vec<PathBuf>) -> Result<(), String> {
        if paths.is_empty() {
            return Ok(());
        }
        if paths.len() > 500 {
            return Err("Choose at most 500 tracks at a time.".into());
        }
        self.output = None;
        self.tracks = paths;
        self.index = 0;
        self.start()
    }
    fn start(&mut self) -> Result<(), String> {
        self.duration = None;
        self.output = None;
        let path = self
            .tracks
            .get(self.index)
            .ok_or("Choose an audio file first.")?;
        let file = File::open(path).map_err(|_| "Cannot read this audio file.")?;
        let decoder = Decoder::try_from(file)
            .map_err(|_| "Unsupported audio. Try an MP3, WAV, M4A, FLAC or OGG file.")?;
        self.duration = decoder.total_duration();
        let mut device = DeviceSinkBuilder::open_default_sink()
            .map_err(|_| "No audio output available. Check your playback device.")?;
        device.log_on_drop(false);
        let player = Player::connect_new(device.mixer());
        let level = Arc::new(AtomicU16::new(self.volume.level));
        player.append(Gain::new(decoder, level.clone()));
        self.output = Some(Output {
            player,
            level,
            _device: device,
        });
        Ok(())
    }
    pub fn command(&mut self, hwnd: HWND, c: Control) -> Result<(), String> {
        match c {
            Control::Open => {
                if let Some(paths) = choose(hwnd) {
                    self.play_files(paths)?;
                }
            }
            Control::Toggle => {
                if let Some(o) = &self.output {
                    if o.player.is_paused() {
                        o.player.play();
                    } else {
                        o.player.pause();
                    }
                } else {
                    self.start()?;
                }
            }
            Control::Clear => *self = Self::default(),
            Control::Step(dir) if self.count() > 0 => {
                self.index = (self.index as i32 + dir).rem_euclid(self.count() as i32) as usize;
                self.start()?;
            }
            Control::Seek(delta) => {
                if let Some(o) = &self.output {
                    let seconds = self
                        .position()
                        .as_secs()
                        .saturating_add_signed(delta.into());
                    let pos =
                        Duration::from_secs(seconds).min(self.duration.unwrap_or(Duration::MAX));
                    o.player
                        .try_seek(pos)
                        .map_err(|_| "Cannot seek in this track.")?;
                }
            }
            _ => {
                self.volume.change(c);
                if let Some(o) = &self.output {
                    o.level.store(self.volume.level, Ordering::Relaxed);
                }
            }
        }
        Ok(())
    }
    pub fn tick(&mut self) -> Result<(), String> {
        if self.output.as_ref().is_some_and(|o| o.player.empty()) {
            self.output = None;
            if self.index + 1 < self.count() {
                self.index += 1;
                self.start()?;
            } else {
                self.duration = None;
                self.index = 0;
            }
        }
        Ok(())
    }
}
fn choose(hwnd: HWND) -> Option<Vec<PathBuf>> {
    unsafe {
        let dlg: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dlg.SetOptions(
            FOS_FORCEFILESYSTEM
                | FOS_FILEMUSTEXIST
                | FOS_PATHMUSTEXIST
                | FOS_ALLOWMULTISELECT
                | FOS_DONTADDTORECENT,
        )
        .ok()?;
        dlg.SetTitle(w!("Choose music files")).ok()?;
        dlg.SetFileTypes(&[COMDLG_FILTERSPEC {
            pszName: w!("Audio files"),
            pszSpec: w!("*.mp3;*.m4a;*.wav;*.flac;*.ogg;*.oga"),
        }])
        .ok()?;
        dlg.Show(Some(hwnd)).ok()?;
        let items = dlg.GetResults().ok()?;
        let mut paths = vec![];
        for i in 0..items.GetCount().ok()?.min(501) {
            let item = items.GetItemAt(i).ok()?;
            let path =
                webview2_com::CoTaskMemPWSTR::from(item.GetDisplayName(SIGDN_FILESYSPATH).ok()?);
            paths.push(path.to_string().into());
        }
        Some(paths)
    }
}
pub fn time(t: Duration) -> String {
    format!("{}:{:02}", t.as_secs() / 60, t.as_secs() % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn amplification_requires_opt_in_and_is_bounded() {
        let mut v = Volume::default();
        v.change(Control::Level(500));
        assert_eq!(v.level, 100);
        v.change(Control::Boost);
        v.change(Control::Adjust(800));
        assert_eq!(v.level, 500);
        assert!((shape(0.08, 5.) - 0.4).abs() < 0.0001);
        assert_eq!(shape(0.99, 1.), 0.99);
        for i in -1000..=1000 {
            let x = i as f32 / 1000.;
            assert!(shape(x, 5.).abs() <= 1.);
            assert_eq!(shape(x, 5.), -shape(-x, 5.));
        }
        assert_eq!(shape(f32::NAN, 5.), 0.);
        v.change(Control::Boost);
        assert_eq!(v.level, 100);
        v.change(Control::Adjust(-200));
        assert_eq!(v.level, 0);
    }
}
