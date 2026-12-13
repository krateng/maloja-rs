use crate::configuration::app_state::{AppState, ApplicationFolders};
use chrono::Utc;
use colored::{ColoredString, Colorize};
use fern;
use log::LevelFilter;
use std::path::PathBuf;

fn get_logfile_path(folders: &ApplicationFolders) -> PathBuf {
    folders.logs.join("maloja.log")
}

pub fn setup_logger(state: &AppState) -> Result<(), fern::InitError> {
    let logfile = match fern::log_file(get_logfile_path(&state.folders)) {
        Ok(logfile) => logfile,
        Err(e) => {
            println!(
                "Cannot set up log file {}: {}",
                display_path(&get_logfile_path(&state.folders)),
                e
            );
            panic!("Failed to setup logging");
        }
    };
    let filter_level = if cfg!(test) { log::LevelFilter::Off } else { log::LevelFilter::Debug };
    fern::Dispatch::new()
        .format(|out, message, record| {
            out.finish(format_args!(
                "[{} {} {}] {}",
                Utc::now().format("%Y-%m-%d %H:%M:%S"),
                record.level(),
                record.target(),
                message
            ))
        })
        .level(filter_level)
        .level_for("h2", LevelFilter::Warn)
        .level_for("hyper", LevelFilter::Warn)
        .level_for("hyper_util", LevelFilter::Warn)
        .level_for("reqwest", LevelFilter::Warn)
        .chain(std::io::stdout())
        .chain(logfile)
        .apply()?;
    Ok(())
}

// Define common colors when various types of info are logged
pub fn display_path(path: &PathBuf) -> ColoredString {
    ColoredString::from(path.to_string_lossy().to_string()).bright_yellow()
}
pub fn display_envvar(var: &str) -> ColoredString {
    ColoredString::from(var).bright_purple()
}

pub fn display_url(var: &str) -> ColoredString {
    ColoredString::from(var).bright_blue()
}
