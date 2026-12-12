// Release builds are GUI apps with no console window on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    docugrid_desktop::run();
}
