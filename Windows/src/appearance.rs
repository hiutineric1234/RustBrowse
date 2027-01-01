//! Browser chrome only. Windual owns its file. Sable owns a separate opt-out
//! and never copies a published palette into the profile or a web engine.
mod palette;
mod platform;
#[cfg(test)]
mod tests;
mod watch;

use crate::{edit, model, App};
pub(crate) use palette::{contrast, luminance, Palette};
use platform::Desktop;
pub(crate) use platform::{cancel_retry, caption, RETRY_TIMER};
use watch::Watch;
pub(crate) use watch::CHANGED;
use windows::Win32::Foundation::HWND;
const PALETTE_NAME: &str = "appearance-v1.json";
use serde::{de, Deserialize, Deserializer, Serialize};
use std::{
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Material {
    Clear,
    #[default]
    Regular,
    Frosted,
    Solid,
}

#[derive(Clone, Copy)]
struct Tone(u32);
impl<'de> Deserialize<'de> for Tone {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let value = String::deserialize(d)?;
        let Some(hex) = value
            .strip_prefix('#')
            .filter(|v| v.len() == 6 && v.bytes().all(|b| b.is_ascii_hexdigit()))
        else {
            return Err(de::Error::custom("expected a six-digit RGB color"));
        };
        u32::from_str_radix(hex, 16)
            .map(Tone)
            .map_err(de::Error::custom)
    }
}

fn optional_tone<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Tone>, D::Error> {
    Tone::deserialize(d).map(Some)
}
fn yes() -> bool {
    true
}

#[derive(Deserialize)]
struct Published {
    version: u8,
    style: String,
    glass: bool,
    #[serde(default = "yes")]
    transparency: bool,
    #[serde(default)]
    material: Material,
    #[serde(default = "yes", rename = "syncBrowser")]
    sync_browser: bool,
    background: Tone,
    surface: Tone,
    accent: Tone,
    secondary: Tone,
    text: Tone,
    muted: Tone,
    border: Tone,
    #[serde(default, deserialize_with = "optional_tone")]
    glow: Option<Tone>,
    #[serde(default, deserialize_with = "optional_tone")]
    shade: Option<Tone>,
}

const LIMIT: u64 = 4096;
fn read_small(path: &Path) -> io::Result<Vec<u8>> {
    let file = File::open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() > LIMIT {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(bytes)
}
impl Published {
    fn parse(data: &[u8]) -> Option<Self> {
        if data.len() as u64 > LIMIT {
            return None;
        }
        let value: Self =
            serde_json::from_slice(data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data)).ok()?;
        let id = value.style.as_bytes();
        (value.version == 1
            && id.len() <= 64
            && id.first().is_some_and(u8::is_ascii_lowercase)
            && id
                .iter()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_')))
        .then_some(value)
    }
}

#[derive(Serialize, Deserialize)]
struct Local {
    #[serde(rename = "followWindual")]
    follow: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Trigger {
    Refresh,
    Popup,
    File,
    Retry,
}

pub(crate) struct Source {
    path: PathBuf,
    local: PathBuf,
    watch: Option<Watch>,
    retries: u32,
    published: Option<Published>,
    pub follow: bool,
    pub status: String,
    #[cfg(debug_assertions)]
    pub shared_reads: u64,
    desktop: Desktop,
}
impl Source {
    pub fn new(root: &Path, test: bool) -> Self {
        let shared = if test {
            root.join("fixtures")
        } else {
            root.parent().unwrap_or(root).to_owned()
        };
        Self {
            path: shared.join("Windual").join(PALETTE_NAME),
            local: root.join("Appearance.json"),
            watch: None,
            retries: 0,
            published: None,
            follow: true,
            status: String::new(),
            #[cfg(debug_assertions)]
            shared_reads: 0,
            desktop: Desktop {
                effects: true,
                motion: true,
                contrast: None,
            },
        }
    }
    pub(crate) fn motion(&self) -> bool {
        self.desktop.motion
    }
    fn local_choice(&self) -> io::Result<bool> {
        match read_small(&self.local) {
            Ok(bytes) => Ok(serde_json::from_slice::<Local>(&bytes)?.follow),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(true),
            Err(e) => Err(e),
        }
    }
    pub fn toggle(&self) -> io::Result<()> {
        self.local_choice()?;
        let bytes = serde_json::to_vec(&Local {
            follow: !self.follow,
        })?;
        model::write_atomic(&self.local, &bytes)
    }
    pub fn refresh(&mut self, owner: HWND, trigger: Trigger, oled: bool) -> Palette {
        if trigger != Trigger::Retry && self.retries != 0 {
            cancel_retry(owner);
            self.retries = 0;
        }
        if trigger == Trigger::Refresh {
            self.desktop = Desktop::current();
        }
        let (colors, status) = self.resolve(owner, oled);
        self.status = status;
        colors
    }
    fn published_change(&mut self) -> bool {
        let Some(watch) = &mut self.watch else {
            return false;
        };
        if let Some(published) = watch.changed() {
            return published;
        }
        // Lost watch or deleted directory. Try to attach again on refresh.
        self.watch = None;
        true
    }
    fn resolve(&mut self, owner: HWND, oled: bool) -> (Palette, String) {
        let effects = self.desktop.effects;
        let local = Palette {
            material: if effects && !oled {
                Material::Regular
            } else {
                Material::Solid
            },
            ..Palette::default()
        };
        let choice = self.local_choice();
        self.follow = *choice.as_ref().unwrap_or(&false);
        if !self.follow || self.desktop.contrast.is_some() {
            self.watch = None;
            self.published = None;
            self.retries = 0;
        }
        if let Some(contrast) = self.desktop.contrast {
            return (contrast, "Windows high contrast is active.".into());
        }
        if !self.follow {
            return (
                local,
                if choice.is_ok() {
                    "Using Sable colors."
                } else {
                    "Could not read Sable’s appearance preference."
                }
                .into(),
            );
        }
        // Arm before reading so a racing atomic replacement is not missed.
        if self.watch.is_none() {
            self.watch = self.path.parent().and_then(|dir| Watch::start(owner, dir));
        }
        #[cfg(debug_assertions)]
        {
            self.shared_reads += 1;
        }
        match read_small(&self.path) {
            Err(error) if platform::retry_locked(owner, &error, self.retries) => {
                // Keep the last published choice until the handle is released.
                // Recompute its finish in case the user also changed OLED.
                self.retries += 1;
            }
            result => {
                self.retries = 0;
                self.published = result.ok().and_then(|v| Published::parse(&v));
            }
        }
        let Some(theme) = self.published.as_ref() else {
            return (
                local,
                "Using Sable colors until Windual is available.".into(),
            );
        };
        if !theme.sync_browser {
            return (local, "Browser sync is off in Windual.".into());
        }
        let colors = Palette::windual(theme, oled, effects);
        let mut style = theme.style.clone();
        style[..1].make_ascii_uppercase();
        style.truncate(24);
        let finish = match colors.material {
            Material::Clear => "Clear glass",
            Material::Regular => "Liquid glass",
            Material::Frosted => "Frosted glass",
            Material::Solid if oled => "OLED black",
            Material::Solid => "Solid",
        };
        (colors, format!("{style}  ·  {finish}"))
    }
}

impl App {
    pub(crate) fn update_native_colors(&self) {
        caption(
            self.hwnd,
            self.colors,
            if self.prefs.oled { 0 } else { 0x131a1b },
        );
        edit::colors(self.edit, self.prefs.oled, self.colors);
        if let Some(entry) = self.popup.as_ref().and_then(|p| p.entry) {
            edit::colors(entry, self.prefs.oled, self.colors);
        }
        if let Some(w) = &self.settings {
            caption(w.hwnd, self.colors, 0x10191c);
        }
    }
    pub(crate) fn sync_appearance(&mut self, trigger: Trigger) {
        if trigger == Trigger::Retry && self.windual.retries == 0 {
            return;
        }
        if trigger == Trigger::File && !self.windual.published_change() {
            return;
        }
        let was_following = self.windual.follow;
        let old_motion = self.windual.motion();
        let old_status = std::mem::take(&mut self.windual.status);
        let colors = self.windual.refresh(self.hwnd, trigger, self.prefs.oled);
        if old_motion != self.windual.motion() || colors != self.colors {
            self.finish_indicator();
            self.reset_shine();
            self.refresh_toolbar(0, self.w);
        }
        if colors == self.colors
            && old_status == self.windual.status
            && was_following == self.windual.follow
        {
            return;
        }
        if colors != self.colors {
            self.glass.clear();
            self.colors = colors;
            self.update_native_colors();
            if let Some(screen) = &self.fullscreen {
                unsafe {
                    let _ = windows::Win32::Graphics::Gdi::InvalidateRect(
                        Some(screen.exit_control()),
                        None,
                        false,
                    );
                }
            }
            self.refresh();
        }
        if let Some(w) = &self.settings {
            w.refresh();
        }
    }
}
