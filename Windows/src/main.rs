#![windows_subsystem = "windows"]
mod appearance;
mod bitwarden;
mod chromium;
mod commands;
mod default_browser;
mod edit;
mod hints;
mod keys;
mod model;
mod music;
mod paint;
mod pair;
mod player;
mod popup;
mod private;
#[cfg(debug_assertions)]
mod probe;
#[cfg(test)]
mod profile_check;
mod router;
mod runtime;
mod screen;
mod servo;
mod servo_bar;
mod session;
mod settings;
mod state;
mod tools;
mod transfer;
mod ui;

use state::{Action, App, Event, Panel};

fn main() {
    // A packaged preview must fail closed if compiled without test profiles.
    if cfg!(feature = "canvas-preview") && !cfg!(debug_assertions) {
        std::process::exit(2);
    }
    runtime::run();
}
