#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{env, path::PathBuf, process::Command};

fn main() {
    let Ok(executable) = env::current_exe() else {
        return;
    };
    let Some(directory) = executable.parent().map(PathBuf::from) else {
        return;
    };
    let app = directory.join("obsidian-db.exe");
    if !app.is_file() {
        return;
    }

    let args: Vec<String> = env::args().skip(1).collect();
    let silent = args.iter().any(|argument| argument == "--silent");
    let delete_data = args.iter().any(|argument| argument == "--delete-data");

    let mut command = Command::new(app);
    command.arg(if silent {
        "--uninstall-silent"
    } else {
        "--uninstall"
    });
    if silent && delete_data {
        command.arg("--delete-data");
    }
    let _ = command.spawn();
}
