// Без консольного окна: ярлык не мигает чёрным окном.
// Из терминала вывод работает за счёт AttachConsole.
#![cfg_attr(windows, windows_subsystem = "windows")]

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use std::{
    collections::HashSet,
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};
use sysinfo::System;

#[derive(Parser)]
#[command(name = "discord-launcher", version, about = "Быстрый лаунчер Discord на Rust")]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
    /// Вариант клиента: Discord, DiscordPTB, DiscordCanary
    #[arg(long, global = true, default_value = "Discord")]
    channel: String,
}

#[derive(Subcommand)]
enum Cmd {
    /// Запустить Discord (по умолчанию)
    Run(RunOpts),
    /// Закрыть Discord и запустить заново
    Restart(RunOpts),
    /// Полностью закрыть все процессы Discord
    Kill,
    /// Очистить кэш Discord (Cache, GPUCache, DawnCache)
    Clean,
    /// Показать, где найден Discord и размер кэша
    Info,
    /// Создать ярлык с иконкой на рабочем столе
    Shortcut,
    /// Включить автозапуск лаунчера (с задержкой, чтобы не тормозить загрузку ПК)
    AutostartOn,
    /// Выключить автозапуск лаунчера
    AutostartOff,
}

#[derive(Parser, Clone)]
struct RunOpts {
    /// Подождать N секунд перед запуском
    #[arg(long, default_value_t = 0)]
    delay: u64,
    /// Запустить свёрнутым (в трей)
    #[arg(long)]
    minimized: bool,
    /// Не повышать приоритет при старте
    #[arg(long)]
    no_boost: bool,
    /// Не чистить кэш автоматически
    #[arg(long)]
    no_clean: bool,
    /// Порог размера кэша для автоочистки, МБ
    #[arg(long, default_value_t = 500)]
    cache_limit_mb: u64,
    /// Доп. аргументы клиента (после --)
    #[arg(last = true)]
    args: Vec<String>,
}

const CACHE_AUTO: &[&str] = &["Cache"];
const CACHE_ALL: &[&str] = &["Cache", "GPUCache", "DawnCache"];

// ---------- поиск Discord ----------

fn exe_name(channel: &str) -> String {
    format!("{channel}.exe")
}

fn find_updater(channel: &str) -> Result<PathBuf> {
    let base = env::var_os("LOCALAPPDATA").context("LOCALAPPDATA не задана")?;
    let path = PathBuf::from(base).join(channel).join("Update.exe");
    if !path.exists() {
        bail!("Не найден {}. Discord установлен?", path.display());
    }
    Ok(path)
}

fn data_dir(channel: &str) -> Result<PathBuf> {
    let base = env::var_os("APPDATA").context("APPDATA не задана")?;
    Ok(PathBuf::from(base).join(channel.to_lowercase()))
}

fn discord_pids(sys: &System, channel: &str) -> Vec<u32> {
    let target = exe_name(channel).to_lowercase();
    sys.processes()
        .iter()
        .filter(|(_, p)| p.name().to_lowercase() == target)
        .map(|(pid, _)| pid.as_u32())
        .collect()
}

fn is_running(channel: &str) -> bool {
    let mut sys = System::new();
    sys.refresh_processes();
    !discord_pids(&sys, channel).is_empty()
}

// ---------- кэш ----------

fn dir_size(p: &Path) -> u64 {
    let mut total = 0;
    if let Ok(rd) = fs::read_dir(p) {
        for e in rd.flatten() {
            if let Ok(md) = e.metadata() {
                if md.is_dir() {
                    total += dir_size(&e.path());
                } else {
                    total += md.len();
                }
            }
        }
    }
    total
}

/// Возвращает освобождённые байты. Если задан limit_mb, чистит только при превышении.
fn clean_cache(channel: &str, names: &[&str], limit_mb: Option<u64>) -> Result<u64> {
    let base = data_dir(channel)?;
    let dirs: Vec<PathBuf> = names
        .iter()
        .map(|d| base.join(d))
        .filter(|p| p.exists())
        .collect();
    let size: u64 = dirs.iter().map(|d| dir_size(d)).sum();
    if let Some(l) = limit_mb {
        if size < l * 1024 * 1024 {
            return Ok(0);
        }
    }
    for d in &dirs {
        let _ = fs::remove_dir_all(d);
    }
    Ok(size)
}

// ---------- запуск ----------

fn run(channel: &str, o: &RunOpts) -> Result<()> {
    if o.delay > 0 {
        thread::sleep(Duration::from_secs(o.delay));
    }
    if is_running(channel) {
        println!("{channel} уже запущен.");
        return Ok(());
    }
    if !o.no_clean {
        if let Ok(freed) = clean_cache(channel, CACHE_AUTO, Some(o.cache_limit_mb)) {
            if freed > 0 {
                println!("Очищен кэш: {} МБ", freed / 1024 / 1024);
            }
        }
    }

    let updater = find_updater(channel)?;
    let mut cmd = Command::new(updater);
    cmd.arg("--processStart").arg(exe_name(channel));

    let mut start_args: Vec<String> = Vec::new();
    if o.minimized {
        start_args.push("--start-minimized".into());
    }
    start_args.extend(o.args.iter().cloned());
    if !start_args.is_empty() {
        cmd.arg("--process-start-args").arg(start_args.join(" "));
    }
    cmd.spawn().context("Не удалось запустить Discord")?;
    println!("Запускаю {channel}...");

    if !o.no_boost {
        boost_startup(channel);
    }
    Ok(())
}

/// Пока Discord стартует (~40 с), даём его процессам приоритет выше обычного,
/// потом возвращаем нормальный, чтобы не отбирать CPU у игр.
fn boost_startup(channel: &str) {
    let mut sys = System::new();
    let mut boosted: HashSet<u32> = HashSet::new();
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(40) {
        sys.refresh_processes();
        for pid in discord_pids(&sys, channel) {
            if boosted.insert(pid) {
                set_priority(pid, true);
            }
        }
        thread::sleep(Duration::from_millis(500));
    }
    for pid in boosted {
        set_priority(pid, false);
    }
}

fn kill(channel: &str) -> usize {
    let mut sys = System::new();
    sys.refresh_processes();
    let target = exe_name(channel).to_lowercase();
    let mut n = 0;
    for p in sys.processes().values() {
        if p.name().to_lowercase() == target && p.kill() {
            n += 1;
        }
    }
    n
}

// ---------- Windows-специфика ----------

#[cfg(windows)]
fn attach_console() -> bool {
    use windows_sys::Win32::System::Console::AttachConsole;
    // ATTACH_PARENT_PROCESS = (DWORD)-1
    unsafe { AttachConsole(u32::MAX) != 0 }
}
#[cfg(not(windows))]
fn attach_console() -> bool {
    true
}

#[cfg(windows)]
fn set_priority(pid: u32, high: bool) {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{
            OpenProcess, SetPriorityClass, ABOVE_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS,
            PROCESS_SET_INFORMATION,
        },
    };
    unsafe {
        let h = OpenProcess(PROCESS_SET_INFORMATION, 0, pid);
        if h != 0 {
            let class = if high { ABOVE_NORMAL_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS };
            SetPriorityClass(h, class);
            CloseHandle(h);
        }
    }
}
#[cfg(not(windows))]
fn set_priority(_pid: u32, _high: bool) {}

#[cfg(windows)]
fn error_box(msg: &str) {
    use std::{ffi::OsStr, iter::once, os::windows::ffi::OsStrExt};
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let w = |s: &str| OsStr::new(s).encode_wide().chain(once(0)).collect::<Vec<u16>>();
    let (title, text) = (w("Discord Launcher"), w(msg));
    unsafe {
        MessageBoxW(0, text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR);
    }
}
#[cfg(not(windows))]
fn error_box(msg: &str) {
    eprintln!("{msg}");
}

fn channel_arg(channel: &str) -> String {
    if channel == "Discord" {
        String::new()
    } else {
        format!("--channel {channel} ")
    }
}

#[cfg(windows)]
fn create_shortcut(channel: &str) -> Result<String> {
    use std::os::windows::process::CommandExt;
    let exe = env::current_exe()?;
    let arguments = format!("{}run", channel_arg(channel));
    let script = r#"
$d = [Environment]::GetFolderPath('Desktop')
$p = Join-Path $d ($env:DL_NAME + '.lnk')
$s = (New-Object -ComObject WScript.Shell).CreateShortcut($p)
$s.TargetPath = $env:DL_EXE
$s.Arguments = $env:DL_ARGS
$s.WorkingDirectory = Split-Path $env:DL_EXE
$s.IconLocation = $env:DL_EXE + ',0'
$s.Description = 'Discord Launcher'
$s.Save()
Write-Output $p
"#;
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .env("DL_EXE", &exe)
        .env("DL_ARGS", &arguments)
        .env("DL_NAME", format!("{channel} Turbo"))
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .context("Не удалось запустить PowerShell")?;
    if !out.status.success() {
        bail!("{}", String::from_utf8_lossy(&out.stderr));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}
#[cfg(not(windows))]
fn create_shortcut(_channel: &str) -> Result<String> {
    bail!("Ярлыки поддерживаются только в Windows")
}

#[cfg(windows)]
fn set_autostart(enable: bool, channel: &str) -> Result<()> {
    use winreg::{enums::*, RegKey};
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(
        r"Software\Microsoft\Windows\CurrentVersion\Run",
        KEY_SET_VALUE,
    )?;
    if enable {
        let exe = env::current_exe()?;
        let value = format!(
            "\"{}\" {}run --delay 20 --minimized",
            exe.display(),
            channel_arg(channel)
        );
        key.set_value("DiscordLauncher", &value)?;
    } else {
        let _ = key.delete_value("DiscordLauncher");
    }
    Ok(())
}
#[cfg(not(windows))]
fn set_autostart(_enable: bool, _channel: &str) -> Result<()> {
    bail!("Автозапуск поддерживается только в Windows")
}

// ---------- main ----------

fn main() {
    let has_console = attach_console();
    if let Err(e) = real_main() {
        if has_console {
            eprintln!("Ошибка: {e:#}");
        } else {
            error_box(&format!("{e:#}"));
        }
        std::process::exit(1);
    }
}

fn real_main() -> Result<()> {
    let cli = Cli::parse();
    let ch = cli.channel.clone();
    match cli.cmd {
        None => run(&ch, &RunOpts::parse_from(["run"])),
        Some(Cmd::Run(o)) => run(&ch, &o),
        Some(Cmd::Restart(mut o)) => {
            let n = kill(&ch);
            if n > 0 {
                println!("Закрыто процессов: {n}");
            }
            thread::sleep(Duration::from_millis(1500));
            o.delay = 0;
            run(&ch, &o)
        }
        Some(Cmd::Kill) => {
            println!("Закрыто процессов: {}", kill(&ch));
            Ok(())
        }
        Some(Cmd::Clean) => {
            if is_running(&ch) {
                bail!("Сначала закрой Discord (команда kill).");
            }
            let freed = clean_cache(&ch, CACHE_ALL, None)?;
            println!("Освобождено: {} МБ", freed / 1024 / 1024);
            Ok(())
        }
        Some(Cmd::Info) => {
            println!("Update.exe: {}", find_updater(&ch)?.display());
            let base = data_dir(&ch)?;
            let size: u64 = CACHE_ALL.iter().map(|d| dir_size(&base.join(d))).sum();
            println!("Кэш: {} МБ ({})", size / 1024 / 1024, base.display());
            Ok(())
        }
        Some(Cmd::Shortcut) => {
            let p = create_shortcut(&ch)?;
            println!("Ярлык создан: {p}");
            Ok(())
        }
        Some(Cmd::AutostartOn) => set_autostart(true, &ch),
        Some(Cmd::AutostartOff) => set_autostart(false, &ch),
    }
}
