//! Scrive i tipi TypeScript usati dall'interfaccia.

use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let file = talea_typescript::output_file();
    std::fs::write(&file, talea_typescript::generate()?)?;
    println!("written {}", file.display());
    Ok(())
}
