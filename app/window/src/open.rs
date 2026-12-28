//! Opens pages and folders with the programs that the player has for them.

use onesona_installer::{Result, Trouble};

pub fn show(target: &str) -> Result<()> {
    open(target).map_err(|error| Trouble::failed(target, error))
}

#[cfg(windows)]
fn open(target: &str) -> Result<(), tauri_plugin_opener::Error> {
    tauri_plugin_opener::open_url(target, None::<&str>)
}

#[cfg(not(windows))]
fn open(target: &str) -> std::io::Result<()> {
    let mut program = sona_convert::outside(std::process::Command::new("xdg-open").arg(target)).spawn()?;
    std::thread::spawn(move || program.wait());
    Ok(())
}
