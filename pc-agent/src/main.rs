#![windows_subsystem = "windows"]

mod audio;
mod board_setup;
mod collectors;
mod config;
mod daemon;
mod discovery_logic;
mod fw_ota;
mod gaming;
mod i18n;
mod media;
mod media_meta;
mod notifications;
mod nvml;
mod supervise;
mod tray;
mod ui;
mod updater;
mod weather;

use serde_json::json;
use std::env;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

fn main() {
    supervise::install_panic_log();
    let args: Vec<String> = env::args().collect();

    let dump_ui_path = args
        .iter()
        .position(|a| a == "--dump-ui")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);

    let dump_dark = args.iter().any(|a| a == "--dark");
    let is_demo = args.iter().any(|a| a == "--demo");
    let dump_page = args
        .iter()
        .position(|a| a == "--page")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| s.parse::<usize>().ok());
    let start_wizard_step = args
        .iter()
        .position(|a| a == "--wizard-step")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| s.parse::<usize>().ok())
        .or_else(|| if args.iter().any(|a| a == "--wizard") { Some(1) } else { None });
    let lang_override = args
        .iter()
        .position(|a| a == "--lang")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| match s.to_ascii_lowercase().as_str() {
            "it" | "ita" => Some(i18n::AppLang::It),
            "en" | "eng" => Some(i18n::AppLang::En),
            _ => None,
        });

    let is_settings =
        args.iter().any(|a| a == "--settings" || a == "--wizard") || dump_ui_path.is_some();
    let is_autostart = args.iter().any(|a| a == "--autostart" || a == "--tray" || a == "--silent");
    let is_once = args.iter().any(|a| a == "--once");

    if is_once {
        let cfg = config::load_config();
        let media = media::MediaWatcher::new();
        let weather = weather::WeatherWatcher::new(cfg.weather_location());
        let audio = audio::AudioController::new();
        let ping = collectors::PingWatcher::new();
        let cpu_temp = collectors::PawnIOCpuTempReader::new();
        let mut sampler = collectors::Sampler::new();
        thread::sleep(Duration::from_millis(900));
        let pkt = sampler.sample(
            &cfg,
            &media,
            &weather,
            &audio,
            &cpu_temp,
            &ping,
            collectors::DetailMode::None,
            false,
        );
        if let Some(out_idx) = args.iter().position(|a| a == "--out") {
            if let Some(p) = args.get(out_idx + 1) {
                if let Ok(js) = serde_json::to_string_pretty(&pkt) {
                    let _ = std::fs::write(p, js);
                }
            }
        }
        return;
    }

    let up_to_date_running = if is_demo {
        true
    } else {
        daemon::stop_legacy_daemon_if_needed()
    };

    if is_settings {
        if !is_demo && !up_to_date_running {
            if let Ok(exe) = env::current_exe() {
                let _ = std::process::Command::new(exe).arg("--autostart").spawn();
                for _ in 0..15 {
                    thread::sleep(Duration::from_millis(100));
                    if daemon::is_daemon_running() {
                        break;
                    }
                }
            }
        }
        ui::run_settings_window(
            dump_ui_path,
            dump_dark,
            dump_page,
            start_wizard_step,
            is_demo,
            lang_override,
        );
        return;
    }

    if up_to_date_running {
        if !is_autostart {
            let _ = daemon::ipc_request(&json!({"op": "open_settings"}));
        }
        return;
    }

    if let Some(shared) = daemon::start_daemon_threads(!is_autostart) {
        tray::run_win32_tray_loop(shared);
    }
}
