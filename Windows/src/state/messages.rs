//! Shared vocabulary at the boundary between commands, views and runtime callbacks.
//! The action match is exhaustive. Private browsing has a separate allow-list.
use super::{finder, game, Organize};
use crate::{
    appearance, chromium, commands, keys,
    model::{self, Engine, Entry, HomeSite, Mode, Search},
    music, paint,
    player::{self, Profile},
    settings, tools,
};
use sable_core::split;
use windows::Win32::Foundation::HWND;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Panel {
    Page,
    Search,
    Sites,
    SiteAddress(Option<usize>),
    SiteName(Option<usize>, HomeSite),
    RemoveSite(usize),
    Profiles,
    GameUsage,
    AfkTimer(player::Timer),
    Music,
    Volume,
    ReloadForPlay,
    LeavePlay,
    Import,
    Sources,
    Reading,
    Archive,
    Preview,
    ClearArchive,
    ClearVisits,
    Extensions,
    Addons,
    Bitwarden,
    DownloadBitwarden,
    Vault,
    Install(String),
    RemoveExt(String),
    Groups(bool),
    TabGroups,
    TabSpaces,
    FindTabs,
    EditGroup(Option<String>),
    SaveSplit,
    Spaces,
    Split,
    EditSpace(Option<u32>),
    RemoveSpace(u32),
    CloseGroup(String),
    DeleteSaved(usize),
    Engines,
    Tools,
    Category(commands::Menu),
    Library(bool),
    Sync,
    Confirm(Mode),
    ConfirmSite(String, Option<Engine>),
    ConfirmTab(u64, String, Option<Engine>),
    EngineDefaults,
    SiteRules,
    Remove(Box<Entry>),
    Discard,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Incognito,
    DefaultBrowser,
    Configure(settings::Section),
    TogglePeek,
    EndPrivate,
    Sound(music::Control),
    VideoButton(u64, super::canvas::VideoCommand),
    Play,
    GameWindow,
    PlayLeft,
    PopOut,
    FocusDock,
    PinProfiles,
    AskClosePlay(u32),
    AfkKey,
    Timer(player::TimerCommand),
    SetProfile(Profile),
    AfkSound,
    AfkTrigger,
    AutoFull,
    KeepScreenOn,
    GameCpu,
    Archive(usize),
    Import,
    FindSources,
    UseSource(usize),
    TransferFolder,
    Guide,
    ChooseFile,
    ImportKind(usize),
    ImportSync,
    New,
    ToggleRail,
    ScrollRail(i32),
    RevealTab,
    SetSearch(Search),
    EditSite(Option<usize>),
    MoveSite(usize, i32),
    SitePage(i32),
    Organize(Organize),
    Split(split::Command),
    Stack(super::canvas::StackCommand),
    Find(finder::Command),
    Suggest(super::suggest::Command),
    NewGroup,
    SaveGroup,
    ChooseExtension,
    Bitwarden,
    Pin(tools::Tool),
    BrowseKeys(settings::KeyNav),
    Bind(usize),
    Captured(keys::Chord),
    DefaultKey(usize),
    OpenExtension(String),
    OpenExtensionLink(String),
    ChangeExt(String),
    MoveGroup(String),
    OpenGroup(usize),
    Close(u64),
    CloseCurrent,
    Reopen,
    Select(u64),
    Cycle(bool),
    JumpTab(super::rail::TabSlot),
    CyclePane(bool),
    Focus,
    PlaceEdit(bool),
    Submit,
    Back,
    Forward,
    Reload,
    Home,
    ToggleOled,
    ToggleWindual,
    ToggleSaver,
    ToggleTextSize,
    SetTabFont(model::TabFont),
    ToggleToolNames,
    Dismiss,
    Mode(Mode),
    Site(Option<Engine>),
    TabEngine(Option<Engine>),
    TryEngine,
    Show(Panel),
    ExitPanel,
    Bookmark,
    Send,
    Go(String),
    Sync,
    Full,
    Borderless,
    #[cfg(debug_assertions)]
    CloseApp,
    Scroll(i32),
    Apply,
    Unload,
}
impl Action {
    // Allow-list actions which can run without touching persistent storage,
    // switching engines, launching an isolated game or pairing a phone.
    pub fn in_private(&self) -> bool {
        #[cfg(debug_assertions)]
        if *self == Self::CloseApp {
            return true;
        }
        matches!(
            self,
            Self::Incognito
                | Self::EndPrivate
                | Self::New
                | Self::ToggleRail
                | Self::ScrollRail(_)
                | Self::RevealTab
                | Self::SetSearch(_)
                | Self::Show(Panel::Search | Panel::FindTabs)
                | Self::Find(_)
                | Self::Scroll(_)
                | Self::Close(_)
                | Self::CloseCurrent
                | Self::Select(_)
                | Self::Stack(_)
                | Self::Cycle(_)
                | Self::JumpTab(_)
                | Self::Focus
                | Self::PlaceEdit(_)
                | Self::Submit
                | Self::Back
                | Self::Forward
                | Self::Reload
                | Self::Home
                | Self::ToggleOled
                | Self::ToggleSaver
                | Self::Dismiss
                | Self::Show(Panel::Tools | Panel::Category(_) | Panel::Music | Panel::Volume)
                | Self::Sound(_)
                | Self::VideoButton(..)
                | Self::ExitPanel
                | Self::Go(_)
                | Self::Full
                | Self::Borderless
        )
    }
}
pub enum Event {
    Restore,
    External(String),
    ServoLocation,
    Extensions(u64, Result<Vec<chromium::Extension>, String>),
    ExtensionAction(String, tools::ExtensionAction),
    Updated(Result<(), String>),
    BitwardenAdded(Result<(String, tools::ExtensionAction), String>),
    VaultReady(u64, Result<chromium::Vault, String>),
    VaultClosed(u64, bool),
    Action(Action),
    Environment(u64, Result<chromium::Environment, String>),
    Created(u64, Result<chromium::Page, String>),
    Exited(u32),
    Game(game::Signal, HWND),
    PlayUsage(HWND, usize),
    Renderers(u64, Option<Vec<chromium::usage::Renderer>>),
    #[cfg(debug_assertions)]
    GameSample(u32),
    Preference(Action),
    PageFocus(u64),
    CanvasPress(u64),
    BrowserFocus,
    FindQuery,
    Address(super::suggest::Change),
    SystemSleep(bool),
    WindowVisibility,
    ParentMoved,
    RailPeek(bool),
    SplitChanged,
    Title(u64, String),
    IconChanged(u64),
    SiteIcon(u64, u64, Option<paint::SiteIcon>),
    Loading(u64, u64, bool, bool),
    NewDocument(u64, u64),
    Loaded(u64, u64, bool),
    Location(u64, String),
    NewWindow(u64, chromium::WindowRequest),
    WindowClosed(u64),
    ExtensionLink(u64, String),
    Video(u64, bool),
    AudioStarted(u64),
    DetectedVideo(u64, u64),
    VideoFeedback(u64, i32),
    Volume(u64, u64, i32),
    Suspended(u64, bool),
    Unresponsive(u64),
    Failed(u64),
    Tick,
    Layout,
    Activate(bool),
    Appearance(appearance::Trigger),
}
