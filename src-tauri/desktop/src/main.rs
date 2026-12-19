// RQO920: the release shell must not pop a console window on double-click.
// Debug builds keep the console so `cargo run` still shows daemon logs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    maestro_desktop::run();
}
