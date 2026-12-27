//! Reads any camera, webcam or video file through ffmpeg.

use crate::{Result, see::Picture};
use std::{
    fs,
    io::{BufRead, BufReader, Read},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    thread::{JoinHandle, sleep, spawn},
    time::{Duration, Instant},
};

/// Pictures taken from each camera every second.
pub const RATE: u32 = 5;

#[derive(Clone, Debug, PartialEq)]
pub struct Camera {
    pub name: String,
    pub address: String,
}

const HELP: &str = "\
# One camera on each line: a name, an equals sign and its address.
# Front door = rtsp://user:password@192.168.1.20/stream1
# Desk = webcam:Integrated Camera
# Test = C:\\Videos\\visit.mp4
#
# `doorlist webcams` prints the names of the webcams on this computer.
";

/// Reads `cameras.txt`, and writes an example the first time.
pub fn all(home: &Path) -> Result<Vec<Camera>> {
    let file = home.join("cameras.txt");
    if !file.exists() {
        fs::create_dir_all(home)?;
        fs::write(&file, HELP)?;
    }
    parse(&fs::read_to_string(&file)?)
}

fn parse(text: &str) -> Result<Vec<Camera>> {
    let mut all: Vec<Camera> = vec![];
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (name, address) = line.split_once('=').ok_or(format!("cameras.txt, line {}: write a name = an address", n + 1))?;
        let (name, address) = (name.trim(), address.trim());
        if name.is_empty() || address.is_empty() || address.starts_with('-') {
            return Err(format!("cameras.txt, line {}: write a name = an address", n + 1).into());
        }
        if all.iter().any(|c| c.name == name) {
            return Err(format!("cameras.txt: two cameras are called {name}").into());
        }
        all.push(Camera {
            name: name.into(),
            address: address.into(),
        });
    }
    Ok(all)
}

/// What ffmpeg needs for this address. `slow` plays a file at its real speed.
fn ffmpeg(address: &str, slow: bool) -> Command {
    let mut c = Command::new("ffmpeg");
    c.args(["-hide_banner", "-loglevel", "error", "-nostdin"]);
    if let Some(name) = address.strip_prefix("webcam:") {
        if cfg!(windows) {
            c.args(["-f", "dshow", "-i", &format!("video={name}")]);
        } else {
            c.args(["-f", "v4l2", "-i", name]);
        }
    } else {
        if address.starts_with("rtsp") {
            // Lost packets smear the picture, so ask for a steady connection.
            c.args(["-rtsp_transport", "tcp", "-timeout", "10000000"]);
        } else if slow && Path::new(address).exists() {
            c.arg("-re");
        }
        c.args(["-i", address]);
    }
    let shape = format!("fps={RATE},scale='min(1920,iw)':-2");
    c.args(["-an", "-vf", &shape, "-c:v", "ppm", "-f", "image2pipe", "-"]);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // no black window
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    c
}

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start(c: &mut Command) -> Result<Running> {
    c.spawn().map(Running).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            "ffmpeg is not installed. See \"Install\" in the README".into()
        } else {
            e.into()
        }
    })
}

/// Reads one PPM picture, or nothing at the end.
fn next(from: &mut impl BufRead) -> Result<Option<Picture>> {
    let mut parts = [0usize; 3];
    let mut kind = [0; 2];
    if from.read_exact(&mut kind).is_err() {
        return Ok(None);
    }
    if &kind != b"P6" {
        return Err("ffmpeg sent something unexpected".into());
    }
    for part in &mut parts {
        let mut digits = String::new();
        loop {
            let mut b = [0];
            from.read_exact(&mut b)?;
            match b[0] {
                d @ b'0'..=b'9' if digits.len() < 6 => digits.push(d as char),
                _ if digits.is_empty() => {}
                _ => break,
            }
        }
        *part = digits.parse()?;
    }
    let [w, h, _] = parts;
    if w == 0 || h == 0 || w > 8000 || h > 8000 {
        return Err("the picture has an impossible size".into());
    }
    let mut bgr = vec![0; w * h * 3];
    if from.read_exact(&mut bgr).is_err() {
        return Ok(None); // cut in the middle
    }
    bgr.as_chunks_mut::<3>().0.iter_mut().for_each(|p| p.swap(0, 2));
    Ok(Some(Picture { w, h, bgr }))
}

/// Every picture of a video file, as fast as possible.
pub fn whole(file: &Path, mut each: impl FnMut(f64, Picture) -> Result<()>) -> Result<()> {
    let mut run = start(&mut ffmpeg(&file.to_string_lossy(), false))?;
    let mut out = BufReader::with_capacity(1 << 20, run.0.stdout.take().ok_or("no output")?);
    let mut n = 0u32;
    while let Some(p) = next(&mut out)? {
        each(n as f64 / RATE as f64, p)?;
        n += 1;
    }
    if n == 0 { Err("ffmpeg cannot read this video".into()) } else { Ok(()) }
}

/// The newest picture of a camera, and how the camera is doing.
#[derive(Default)]
pub struct Newest {
    pub picture: Option<(Instant, Arc<Picture>)>,
    pub problem: Option<String>,
}

pub struct Feed {
    pub newest: Arc<Mutex<Newest>>,
    stop: Arc<AtomicBool>,
    child: Arc<Mutex<Option<Running>>>,
    thread: Option<JoinHandle<()>>,
}

impl Feed {
    /// Keeps reading, and connects again whenever the camera goes away.
    pub fn start(camera: &Camera) -> Feed {
        let (newest, stop, child) = (
            Arc::new(Mutex::new(Newest::default())),
            Arc::new(AtomicBool::new(false)),
            Arc::new(Mutex::new(None)),
        );
        let (to, ending, holder, address) = (newest.clone(), stop.clone(), child.clone(), camera.address.clone());
        let thread = spawn(move || {
            let mut wait = 1;
            while !ending.load(Relaxed) {
                let began = Instant::now();
                let why = read(&address, &to, &holder, &ending).err().map(|e| e.to_string());
                *holder.lock().unwrap() = None;
                if ending.load(Relaxed) {
                    return;
                }
                to.lock().unwrap().problem = Some(why.unwrap_or("the picture stopped".into()));
                wait = if began.elapsed().as_secs() > 30 { 1 } else { (wait * 2).min(30) };
                for _ in 0..wait * 10 {
                    if ending.load(Relaxed) {
                        return;
                    }
                    sleep(Duration::from_millis(100));
                }
            }
        });
        Feed {
            newest,
            stop,
            child,
            thread: Some(thread),
        }
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        // Ending ffmpeg also ends a read that is waiting for a picture.
        if let Some(run) = self.child.lock().unwrap().as_mut() {
            let _ = run.0.kill();
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn read(address: &str, to: &Mutex<Newest>, holder: &Mutex<Option<Running>>, ending: &AtomicBool) -> Result<()> {
    let mut run = start(&mut ffmpeg(address, true))?;
    let mut out = BufReader::with_capacity(1 << 20, run.0.stdout.take().ok_or("no output")?);
    let mut errors = run.0.stderr.take().ok_or("no output")?;
    let said = spawn(move || {
        let mut text = vec![];
        let _ = errors.by_ref().take(4000).read_to_end(&mut text);
        let _ = std::io::copy(&mut errors, &mut std::io::sink()); // never let it fill up
        String::from_utf8_lossy(&text).to_string()
    });
    {
        let mut hold = holder.lock().unwrap();
        *hold = Some(run);
        if ending.load(Relaxed) {
            return Ok(());
        }
    }
    let mut any = false;
    while let Some(p) = next(&mut out)? {
        any = true;
        let mut n = to.lock().unwrap();
        n.picture = Some((Instant::now(), Arc::new(p)));
        n.problem = None;
    }
    *holder.lock().unwrap() = None;
    let said = said.join().unwrap_or_default();
    if any { Ok(()) } else { Err(reason(&said).into()) }
}

/// A plain reason. ffmpeg's own words can hold the camera's password.
fn reason(said: &str) -> &'static str {
    let has = |t: &str| said.contains(t);
    if has("401") || has("403") || has("nauthorized") {
        "the camera refused the user or the password"
    } else if has("404") || has("Stream not found") {
        "the camera has no such stream. Check the end of the address"
    } else if has("No such file") || has("Could not find video device") {
        "nothing was found at this address"
    } else if has("already in use") || has("Could not run graph") || has("resource busy") {
        "another program is using this webcam"
    } else {
        "the camera does not answer"
    }
}

/// The names of the webcams here. It does not turn them on.
pub fn webcams() -> Result<Vec<String>> {
    if !cfg!(windows) {
        let mut all: Vec<String> = fs::read_dir("/dev")?
            .flatten()
            .map(|e| e.path().display().to_string())
            .filter(|p| p.starts_with("/dev/video"))
            .collect();
        all.sort();
        return Ok(all);
    }
    let mut run = start(
        Command::new("ffmpeg")
            .args(["-hide_banner", "-nostdin", "-list_devices", "true", "-f", "dshow", "-i", "dummy"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped()),
    )?;
    let mut text = vec![];
    run.0.stderr.take().ok_or("no output")?.read_to_end(&mut text)?;
    Ok(String::from_utf8_lossy(&text)
        .lines()
        .filter(|l| l.ends_with("(video)"))
        .filter_map(|l| l.split('"').nth(1))
        .map(String::from)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_lines() {
        let all = parse("# note\n\nFront door = rtsp://u:p=1@host/a?b=c\nDesk=webcam:Cam").unwrap();
        assert_eq!(
            all[0],
            Camera {
                name: "Front door".into(),
                address: "rtsp://u:p=1@host/a?b=c".into()
            }
        );
        assert_eq!(all.len(), 2);
        assert!(parse("nothing here").is_err());
        assert!(parse("A = -version").is_err(), "an address is never an option for ffmpeg");
        assert!(parse("A = x\nA = y").is_err());
        assert!(parse(HELP).unwrap().is_empty());
    }

    #[test]
    fn passwords_never_reach_the_screen() {
        assert!(!reason("rtsp://user:secret@host: 401 Unauthorized").contains("secret"));
    }

    #[test]
    fn reads_pictures_and_stops_at_a_cut() {
        let mut data = b"P6\n2 1\n255\n".to_vec();
        data.extend([1, 2, 3, 4, 5, 6]);
        let mut twice = data.clone();
        twice.extend(&data[..data.len() - 2]);
        let mut from = &twice[..];
        assert_eq!(next(&mut from).unwrap().unwrap().bgr, [3, 2, 1, 6, 5, 4]);
        assert!(next(&mut from).unwrap().is_none());
    }
}
