//! Garantisce che la cartella dell'interfaccia esista, anche prima di averla compilata.

use std::io;

const INTERFACE_FOLDER: &str = "../../ui/dist-compressed";

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed={INTERFACE_FOLDER}");
    std::fs::create_dir_all(INTERFACE_FOLDER)
}
