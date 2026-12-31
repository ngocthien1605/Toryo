//! Directory links for unit and integration tests.

use std::path::Path;

#[cfg(unix)]
pub fn create(link: &Path, target: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

// cmd can interpret a forward slash anywhere in a path as the start of a switch.
#[cfg(windows)]
pub fn cmd_path(path: &Path) -> String {
    path.to_str().expect("UTF-8 test path").replace('/', "\\")
}

#[cfg(windows)]
pub fn create(link: &Path, target: &Path) -> std::io::Result<()> {
    let output = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(cmd_path(link))
        .arg(cmd_path(target))
        .output()?;
    if !output.status.success() {
        return Err(std::io::Error::other(format!(
            "mklink /J {} {}: {}",
            link.display(),
            target.display(),
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    Ok(())
}
