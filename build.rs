const COMMANDS: &[&str] = &["save_file", "open_file", "open_files"];

fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .ios_path("ios")
        .build();
}
