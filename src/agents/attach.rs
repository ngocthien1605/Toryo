//! M19 (owner decision D-2): how a turn's attachments reach the agent, by profile kind.
//!
//! - **Codex:** one `--image=<absolute path>` per attachment on every fresh `exec` — with the
//!   equals sign, never `-i <path>`: the option takes a list and could swallow the trailing `-`
//!   (the prompt on stdin). Never on `exec resume`: the session already holds them.
//! - **Claude:** `--add-dir <run store>/attachments` (that folder only); the prompt lists the paths
//!   (the engine writes those lines, [`crate::engine::attachments`]).
//!
//! The real adapters ([`super::cli`]) and the fake one ([`super::fake`], which records it) take
//! the delivery from here, so a test of the fake sees what the real launch would add.

use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use crate::config::ProfileKind;

/// The Codex options for these attachments: one `--image=<path>` each on a fresh `exec`, none
/// on `exec resume`.
pub fn codex_images(attachments: &[PathBuf], resumed: bool) -> Result<Vec<String>> {
    if resumed {
        return Ok(Vec::new());
    }
    attachments
        .iter()
        .map(|p| {
            let s = p.display().to_string();
            // AC-8: Codex splits the value on `,` — refused at `task check` / `create`, and
            // never passed here either (fail closed)
            if s.contains(',') {
                bail!("attachment path {s} contains a comma: Codex would split it");
            }
            if !p.is_absolute() && !looks_absolute_on_windows(&s) {
                bail!("attachment path {s} is not absolute");
            }
            Ok(format!("--image={s}"))
        })
        .collect()
}

/// `C:\…` or `\\server\…`: absolute on Windows (checked as text, so a unit test on another
/// system can use Windows paths).
fn looks_absolute_on_windows(s: &str) -> bool {
    let b = s.as_bytes();
    (b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/'))
        || s.starts_with(r"\\")
}

/// The one folder that holds every attachment (Claude's `--add-dir`): `None` without any;
/// attachments in two folders are refused.
pub fn claude_dir(attachments: &[PathBuf]) -> Result<Option<PathBuf>> {
    let mut dir: Option<&Path> = None;
    for p in attachments {
        let Some(parent) = p.parent() else {
            bail!("attachment path {} has no folder", p.display());
        };
        match dir {
            None => dir = Some(parent),
            Some(d) if d == parent => {}
            Some(d) => bail!(
                "the attachments are in two folders ({} and {}) — one --add-dir holds them",
                d.display(),
                parent.display()
            ),
        }
    }
    Ok(dir.map(Path::to_path_buf))
}

/// The argv pieces the launch of `kind` adds for these attachments (what the fake records).
pub fn delivery(kind: ProfileKind, attachments: &[PathBuf], resumed: bool) -> Result<Vec<String>> {
    Ok(match kind {
        ProfileKind::Codex => codex_images(attachments, resumed)?,
        ProfileKind::Claude => match claude_dir(attachments)? {
            Some(d) => vec!["--add-dir".into(), d.display().to_string()],
            None => Vec::new(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codex_gets_one_image_option_per_attachment_on_a_fresh_exec_only() {
        let a = vec![
            PathBuf::from(r"C:\Users\Thi\.toryo\runs\T-1\attachments\att-1.png"),
            PathBuf::from(r"C:\Users\Thi\.toryo\runs\T-1\attachments\att-2.jpg"),
        ];
        assert_eq!(
            codex_images(&a, false).unwrap(),
            vec![
                r"--image=C:\Users\Thi\.toryo\runs\T-1\attachments\att-1.png".to_string(),
                r"--image=C:\Users\Thi\.toryo\runs\T-1\attachments\att-2.jpg".to_string(),
            ]
        );
        assert!(codex_images(&a, true).unwrap().is_empty());
        assert!(codex_images(&[PathBuf::from(r"C:\a,b\att-1.png")], false).is_err());
        assert!(codex_images(&[PathBuf::from("att-1.png")], false).is_err());
        assert!(codex_images(&[PathBuf::from(r"\\srv\share\att-1.png")], false).is_ok());
    }

    #[test]
    fn a_path_with_spaces_japanese_and_percent_stays_one_element() {
        let p = PathBuf::from(r"C:\Users\Thi Nguyen\データ 100%\runs\T-1\attachments\att-1.png");
        let v = codex_images(std::slice::from_ref(&p), false).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0], format!("--image={}", p.display()));
    }

    #[test]
    fn claude_gets_the_one_folder() {
        let a = vec![
            PathBuf::from(r"C:\r\T-1\attachments\att-1.png"),
            PathBuf::from(r"C:\r\T-1\attachments\att-2.png"),
        ];
        // on Linux `\` is no separator: the Windows case is the same text logic with `/`
        let u = vec![
            PathBuf::from("/r/T-1/attachments/att-1.png"),
            PathBuf::from("/r/T-1/attachments/att-2.png"),
        ];
        assert_eq!(
            claude_dir(&u).unwrap(),
            Some(PathBuf::from("/r/T-1/attachments"))
        );
        assert!(claude_dir(&[]).unwrap().is_none());
        assert!(claude_dir(&[u[0].clone(), PathBuf::from("/other/att-2.png")]).is_err());
        #[cfg(windows)]
        assert_eq!(
            claude_dir(&a).unwrap(),
            Some(PathBuf::from(r"C:\r\T-1\attachments"))
        );
        let _ = a;
        assert_eq!(
            delivery(ProfileKind::Claude, &u, true).unwrap(),
            vec!["--add-dir".to_string(), "/r/T-1/attachments".into()]
        );
        assert!(delivery(ProfileKind::Codex, &u, true).unwrap().is_empty());
    }
}
