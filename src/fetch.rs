//! Gets the three models once, and checks that each is the expected file.

use crate::{Result, home};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf, process::Command};

/// File, address, SHA-256 and megabytes.
const ITEMS: [(&str, &str, &str, u32); 3] = [
    (
        "face.onnx",
        "https://media.githubusercontent.com/media/opencv/opencv_zoo/48b10fa505aeb51fbd127fc60a5c660040e823b7/models/face_detection_yunet/face_detection_yunet_2023mar.onnx",
        "8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4",
        1,
    ),
    (
        "name.onnx",
        "https://media.githubusercontent.com/media/opencv/opencv_zoo/48b10fa505aeb51fbd127fc60a5c660040e823b7/models/face_recognition_sface/face_recognition_sface_2021dec.onnx",
        "0ba9fbfa01b5270c96627c4ef784da859931e02f04419c829e83484087c34e79",
        37,
    ),
    (
        "people.onnx",
        "https://github.com/Megvii-BaseDetection/YOLOX/releases/download/0.1.1rc0/yolox_tiny.onnx",
        "427cc366d34e27ff7a03e2899b5e3671425c262ea2291f88bb942bc1cc70b0f7",
        20,
    ),
];

pub fn folder() -> PathBuf {
    std::env::var_os("DOORLIST_MODELS").map_or_else(|| home().join("models"), PathBuf::from)
}

pub fn ready() -> bool {
    ITEMS.iter().all(|i| folder().join(i.0).is_file())
}

/// Downloads what is missing. `tell` hears about each step.
pub fn get(mut tell: impl FnMut(String)) -> Result<()> {
    let folder = folder();
    fs::create_dir_all(&folder)?;
    for (name, address, sum, megabytes) in ITEMS {
        let file = folder.join(name);
        if file.is_file() {
            continue;
        }
        tell(format!("Getting {name} ({megabytes} MB)"));
        let part = folder.join(format!("{name}.part"));
        let mut curl = Command::new("curl");
        curl.args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--output",
        ])
        .arg(&part)
        .arg(address);
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut curl, 0x0800_0000); // no black window
        let done = curl.output().map_err(|e| format!("cannot start curl: {e}"))?;
        if !done.status.success() {
            return Err(format!("could not get {name}: {}", String::from_utf8_lossy(&done.stderr).trim()).into());
        }
        let got: String = Sha256::digest(fs::read(&part)?).iter().map(|b| format!("{b:02x}")).collect();
        if got != sum {
            fs::remove_file(&part)?;
            return Err(format!("{name} arrived damaged or changed, so it was thrown away").into());
        }
        fs::rename(&part, &file)?;
    }
    Ok(())
}
