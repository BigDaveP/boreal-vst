//! Boréal without a host: the same engine and the same window as the
//! plugin, L'atelier included, played by the sound card.

// No console behind the window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod choice;
mod desk;
mod link;

use boreal_gui::UserSettings;
use boreal_gui::audio::AudioDesk;
use boreal_plugin::standalone::Engine;
use desk::{Files, Playing};
use nice_plug_core::editor::{Editor, EditorHandle};
use std::process::ExitCode;
use std::sync::Arc;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Boréal: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    // Beside the settings, which the plugin shares.
    let files = UserSettings::default_path().map(|settings| Files {
        choice: settings.with_file_name("audio.toml"),
        session: settings.with_file_name("session.json"),
    });
    let engine = Engine::default();
    let session = engine.session();
    if let Some(files) = &files
        && let Ok(saved) = std::fs::read_to_string(&files.session)
    {
        session.restore(&saved);
    }

    // The window needs the desk and the card needs the engine: the window's
    // side is taken from the engine before it goes.
    let editor = engine.window();
    let playing = Playing::start(engine, files);
    let desk: Arc<dyn AudioDesk> = playing.desk.clone();
    let editor = editor.open(desk).ok_or("no window")?;
    // SAFETY: this process is the application, with one baseview and no
    // other windowing library in it.
    unsafe { editor.assume_standalone_in_process() };
    let spawned = editor.spawn(None, false, None, session.context(), None)?;
    <<boreal_gui::BorealEditor as Editor>::Handle>::run_until_closed(spawned.window)?;
    drop(playing);
    Ok(())
}
