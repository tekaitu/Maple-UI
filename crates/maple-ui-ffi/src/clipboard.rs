//! Puts a picture on the system's clipboard. Text goes through the game, which has a clipboard for that.
use std::path::Path;

/// Copies a PNG file. The error is written for a log.
#[cfg(not(target_os = "macos"))]
pub(crate) fn copy_picture(path: &Path) -> Result<(), String> {
    use std::sync::Mutex;

    // On Linux the program that copied something hands it to whoever pastes, so the clipboard stays open.
    static CLIPBOARD: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);

    let picture = image::open(path)
        .map_err(|error| error.to_string())?
        .into_rgba8();
    let picture = arboard::ImageData {
        width: picture.width() as usize,
        height: picture.height() as usize,
        bytes: picture.into_raw().into(),
    };
    let mut clipboard = CLIPBOARD
        .lock()
        .unwrap_or_else(|broken| broken.into_inner());
    if clipboard.is_none() {
        *clipboard = Some(arboard::Clipboard::new().map_err(|error| error.to_string())?);
    }
    let copied = clipboard.as_mut().map(|open| open.set_image(picture));
    match copied {
        Some(Err(error)) => {
            // The next try starts over, in case the connection is gone.
            *clipboard = None;
            Err(error.to_string())
        }
        _ => Ok(()),
    }
}

/// macOS does it with its own command line tool. The path is an argument, so nothing in it can become part of the script.
#[cfg(target_os = "macos")]
pub(crate) fn copy_picture(path: &Path) -> Result<(), String> {
    let done = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", "on run argv"])
        .args([
            "-e",
            "set the clipboard to (read (POSIX file (item 1 of argv)) as \u{ab}class PNGf\u{bb})",
        ])
        .args(["-e", "end run"])
        .arg(path)
        .output()
        .map_err(|error| error.to_string())?;
    if done.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&done.stderr).trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::copy_picture;

    /// A red and a blue pixel, as a PNG file.
    const PICTURE: [u8; 70] = [
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x7B,
        0x40, 0xE8, 0xDD, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8,
        0xCF, 0x00, 0x04, 0xFF, 0x01, 0x07, 0x00, 0x01, 0xFF, 0xE2, 0x23, 0x9E, 0x59, 0x00, 0x00,
        0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];

    #[test]
    fn a_file_that_is_no_picture_is_refused() {
        let path = std::env::temp_dir().join(format!("maple-{}-text.png", std::process::id()));
        assert!(copy_picture(&path).is_err(), "there is no such file");
        std::fs::write(&path, "not a picture").unwrap();
        #[cfg(not(target_os = "macos"))]
        assert!(copy_picture(&path).is_err());
        std::fs::remove_file(path).unwrap();
    }

    /// Replaces what is on the clipboard, so it runs only when asked: `cargo test -p maple-ui-ffi -- --ignored`.
    #[test]
    #[ignore = "uses the real clipboard"]
    fn a_copied_picture_can_be_pasted() {
        let path = std::env::temp_dir().join(format!("maple \"{}\" ü.png", std::process::id()));
        #[cfg(windows)]
        let path = path.with_file_name(format!("maple {} ü.png", std::process::id()));
        std::fs::write(&path, PICTURE).unwrap();
        // The second one goes through the clipboard that is already open.
        for _ in 0..2 {
            copy_picture(&path).unwrap();
        }
        std::fs::remove_file(path).unwrap();
        #[cfg(not(target_os = "macos"))]
        {
            let pasted = arboard::Clipboard::new().unwrap().get_image().unwrap();
            assert_eq!((pasted.width, pasted.height), (2, 1));
            assert_eq!(pasted.bytes[..4], [255, 0, 0, 255]);
            assert_eq!(pasted.bytes[4..], [0, 0, 255, 255]);
        }
        #[cfg(target_os = "macos")]
        {
            let info = std::process::Command::new("/usr/bin/osascript")
                .args(["-e", "clipboard info"])
                .output()
                .unwrap();
            let info = String::from_utf8_lossy(&info.stdout).into_owned();
            assert!(info.contains("PNGf"), "{info}");
        }
    }
}
