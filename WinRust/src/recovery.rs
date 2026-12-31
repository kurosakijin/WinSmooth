#[path = "install/explorer/backup.rs"]
#[allow(dead_code)]
mod backup;

use std::{io::{self, Write}, path::PathBuf, process::ExitCode};

fn prompt(message: &str) -> io::Result<String> {
    print!("{message} ");
    io::stdout().flush()?;
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    Ok(line.trim().to_owned())
}

fn run() -> io::Result<()> {
    println!("WinSmooth Recovery  |  Windows Explorer");
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let drive = match args.as_slice() {
        [] => {
            let mut found = Vec::new();
            for letter in 'A'..='Z' {
                let win = PathBuf::from(format!(r"{letter}:\Windows"));
                if backup::active(&win).unwrap_or(false) { found.push(format!("{letter}:")); }
            }
            println!("Volumes with a WinSmooth backup: {}",found.join(" "));
            prompt("Enter the Windows volume letter, or press Enter to cancel.")?
        }
        [op, drive] if op == "--check" => drive.clone(),
        _ => return Err(io::Error::other("Usage: WinSmooth-Recovery.exe [--check C:]")),
    };
    let letter = drive.trim_end_matches(':').to_ascii_uppercase();
    if letter.is_empty() { return Ok(()); }
    if letter.len() != 1 || !letter.as_bytes()[0].is_ascii_uppercase() {
        return Err(io::Error::other("Expected one drive letter."));
    }
    let win = PathBuf::from(format!(r"{letter}:\Windows"));
    if !win.join(r"System32\config\SYSTEM").is_file() || win.symlink_metadata()?.is_symlink() {
        return Err(io::Error::other("Windows installation missing or volume locked."));
    }
    if backup::verify(&win)? {
        println!("Verified: explorer.exe matches the recorded SHA-256 and explorer.exe.bak. No changes needed.");
        return Ok(());
    }
    println!("Verified explorer.exe.bak. The original is missing from {}.",win.display());
    if !args.is_empty() { return Err(io::Error::other("Check only. No files changed.")); }
    let system = std::env::var_os("SystemRoot").map(PathBuf::from).ok_or_else(||io::Error::other("No Windows runtime."))?;
    if !system.join(r"System32\wpeutil.exe").is_file() || system.to_string_lossy().to_ascii_uppercase().starts_with(&format!("{letter}:")) {
        return Err(io::Error::other("Restore requires a separate Windows recovery or setup environment."));
    }
    if prompt("Type RESTORE to return the verified backup to its original name.")? != "RESTORE" { return Ok(()); }
    if backup::verify(&win)? { return Err(io::Error::other("Explorer is present. No changes made.")); }
    backup::restore_checked(&win, || false)?;
    println!("Explorer restored and verified. No sign-in settings were changed.");
    Ok(())
}

fn main() -> ExitCode {
    let status = match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => { eprintln!("{e}"); ExitCode::FAILURE }
    };
    if std::env::args().len() == 1 { let _ = prompt("Press Enter to exit."); }
    status
}
