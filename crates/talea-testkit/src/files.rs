//! File e cartelle per le prove.

use std::fs;
use std::io;
use std::path::Path;
#[cfg(windows)]
use std::path::PathBuf;
#[cfg(windows)]
use std::process::Command;

/// Scrive uno script che git può avviare, anche su Unix.
pub fn write_script(path: &Path, commands: &str) {
    let folder = path.parent().expect("folder of the script");
    fs::create_dir_all(folder).expect("folder of the script");
    fs::write(path, format!("#!/bin/sh\n{commands}\n")).expect("test script");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let executable = fs::Permissions::from_mode(0o755);
        fs::set_permissions(path, executable).expect("executable script");
    }
}

/// Mette in `link` un collegamento alla cartella `target`.
#[cfg(unix)]
pub fn link_folder(target: &Path, link: &Path) {
    std::os::unix::fs::symlink(target, link).expect("link to a folder");
}

/// Mette in `link` una giunzione verso la cartella `target`: a differenza dei collegamenti non richiede
/// permessi speciali.
#[cfg(windows)]
pub fn link_folder(target: &Path, link: &Path) {
    // Per l'interprete dei comandi una `/` dentro un percorso è un'opzione.
    let plain = |path: &Path| path.components().collect::<PathBuf>();
    let made = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .args([plain(link), plain(target)])
        .output()
        .expect("command interpreter");
    assert!(made.status.success(), "{} was not created", link.display());
}

pub(crate) fn copy_folder(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).expect("readable folder") {
        let entry = entry.expect("entry of the folder");
        let (place, kind) = (to.join(entry.file_name()), entry.file_type().expect("kind"));
        if kind.is_dir() {
            fs::create_dir_all(&place).expect("copied folder");
            copy_folder(&entry.path(), &place);
        } else {
            copy_file(&entry.path(), &place).expect("copied file");
        }
    }
}

#[cfg(windows)]
fn copy_file(from: &Path, to: &Path) -> io::Result<()> {
    fs::copy(from, to).map(drop)
}

/// Pezzo per pezzo: in WSL il sistema non riesce a copiare da sé un file che più prove leggono insieme.
#[cfg(unix)]
fn copy_file(from: &Path, to: &Path) -> io::Result<()> {
    fs::write(to, fs::read(from)?)?;
    fs::set_permissions(to, fs::metadata(from)?.permissions())
}
