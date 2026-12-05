// SPDX-License-Identifier: GPL-3.0-or-later

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(windows))]
compile_error!("Nexory Crosshair is a Windows application.");

mod app;
mod base57;
mod config;
mod cs_code;
mod design;
mod games;
mod gif_player;
mod hotkeys;
mod overlay;
mod presets;
mod render;
#[cfg(feature = "settings-ui")]
mod settings;
#[cfg(any(feature = "settings-ui", test))]
mod share_code;
mod tray;
mod updates;
mod win;

use std::process::ExitCode;

const APP_NAME: &str = "Nexory Crosshair";

fn main() -> ExitCode {
    win::set_dpi_awareness();
    match std::env::args().nth(1).as_deref() {
        Some("--refresh-games") => match games::refresh_catalog() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{e:#}");
                ExitCode::FAILURE
            }
        },
        Some("--check-updates") => match updates::check_now() {
            Some(_) => ExitCode::SUCCESS,
            None => ExitCode::FAILURE,
        },
        Some("--settings") => {
            run_settings();
            ExitCode::SUCCESS
        }
        _ => report(app::run()),
    }
}

fn report(result: anyhow::Result<()>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            win::message_box(APP_NAME, &format!("{e:#}"));
            ExitCode::FAILURE
        }
    }
}

#[cfg(feature = "settings-ui")]
fn run_settings() {
    settings::run();
}

#[cfg(not(feature = "settings-ui"))]
fn run_settings() {
    win::shell_open(&config::config_path());
}
