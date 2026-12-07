fn main() {
    // Встраиваем иконку в .exe (нужно, чтобы ярлык и проводник показывали её)
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "Discord Launcher");
        res.set("FileDescription", "Discord Launcher");
        res.compile().expect("не удалось встроить иконку");
    }
    println!("cargo:rerun-if-changed=assets/icon.ico");
}
