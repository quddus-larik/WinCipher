// Prevents additional console window on Windows in both debug and release builds, DO NOT REMOVE!!
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

fn main() {
    win_cipher_lib::run()
}
