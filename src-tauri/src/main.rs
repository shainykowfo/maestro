#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().any(|a| a == "--cleanup") {
        return maestro_lib::cleanup();
    }
    maestro_lib::run()
}
