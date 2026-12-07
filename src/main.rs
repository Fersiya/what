use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use std::{env, path::PathBuf, process::Command};
use sysinfo::System;

#[derive(Parser)]
#[command(name = "discord-launcher", about = "Лёгкий лаунчер Discord на Rust")]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
    /// Вариант клиента: Discord, DiscordPTB, DiscordCanary
    #[arg(long, default_value = "Discord")]
    channel: String,
}

#[derive(Subcommand)]
enum Cmd {
    /// Запустить Discord (по умолчанию)
    Run {
        /// Дополнительные аргументы для клиента
        #[arg(trailing_var_arg = true)]
        args: Vec<String>,
    },
    /// Показать, где найден Discord
    Info,
    /// Включить автозапуск лаунчера
    AutostartOn,
    /// Выключить автозапуск лаунчера
    AutostartOff,
}

fn find_updater(channel: &str) -> Result<PathBuf> {
    let base = env::var_os("LOCALAPPDATA").context("LOCALAPPDATA не задана")?;
    let path = PathBuf::from(base).join(channel).join("Update.exe");
    if !path.exists() {
        bail!("Не найден {}. Discord установлен?", path.display());
    }
    Ok(path)
}

fn is_running(channel: &str) -> bool {
    let target = format!("{}.exe", channel).to_lowercase();
    let mut sys = System::new();
    sys.refresh_processes();
    sys.processes()
        .values()
        .any(|p| p.name().to_lowercase() == target)
}

fn run(channel: &str, extra: &[String]) -> Result<()> {
    if is_running(channel) {
        println!("{channel} уже запущен.");
        return Ok(());
    }
    let updater = find_updater(channel)?;
    Command::new(updater)
        .arg("--processStart")
        .arg(format!("{channel}.exe"))
        .args(extra)
        .spawn()
        .context("Не удалось запустить Discord")?;
    println!("Запускаю {channel}...");
    Ok(())
}

#[cfg(windows)]
fn set_autostart(enable: bool) -> Result<()> {
    use winreg::{enums::*, RegKey};
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(
        r"Software\Microsoft\Windows\CurrentVersion\Run",
        KEY_SET_VALUE,
    )?;
    if enable {
        let exe = env::current_exe()?;
        key.set_value("DiscordLauncher", &exe.to_string_lossy().to_string())?;
    } else {
        let _ = key.delete_value("DiscordLauncher");
    }
    Ok(())
}

#[cfg(not(windows))]
fn set_autostart(_enable: bool) -> Result<()> {
    bail!("Автозапуск пока реализован только для Windows")
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd.unwrap_or(Cmd::Run { args: vec![] }) {
        Cmd::Run { args } => run(&cli.channel, &args),
        Cmd::Info => {
            println!("{}", find_updater(&cli.channel)?.display());
            Ok(())
        }
        Cmd::AutostartOn => set_autostart(true),
        Cmd::AutostartOff => set_autostart(false),
    }
}
