#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod demo;
mod sign;

use doorlist::{
    Result, camera,
    door::Verdict,
    fetch,
    guard::{Entry, Guard, Watch},
    home,
    list::{List, study},
    see::Eyes,
};
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    thread::sleep,
    time::Duration,
};

const HELP: &str = "\
doorlist                                   open the window
doorlist demo                              open it with an invented front door
doorlist get                               download the models (58 MB), once
doorlist add <name> <photos...> --agreed   put someone on the list, with their permission
doorlist remove <name>                     forget someone
doorlist list                              who is on the list
doorlist webcams                           the webcams here, without turning them on
doorlist watch                             watch without a window
doorlist check <video>                     who appears in a video file
doorlist sign <file.svg>                   a sign that tells visitors about the camera";

fn main() {
    #[cfg(windows)]
    attach_console();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = run(&args.iter().map(String::as_str).collect::<Vec<_>>()) {
        eprintln!("doorlist: {e}");
        std::process::exit(1);
    }
}

/// Lets a window program still print when it is started from a terminal.
#[cfg(windows)]
fn attach_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(process: u32) -> i32;
    }
    // SAFETY: takes no pointers; it fails harmlessly when there is no terminal.
    unsafe { AttachConsole(u32::MAX) };
}

fn eyes() -> Result<Eyes> {
    if !fetch::ready() {
        return Err("run `doorlist get` first, to download the models".into());
    }
    Eyes::open(&fetch::folder())
}

/// Runs the user's own `alert.cmd` or `alert.sh`, if there is one.
pub fn alert(e: &Entry) {
    let file = home().join(if cfg!(windows) { "alert.cmd" } else { "alert.sh" });
    if !file.exists() {
        return;
    }
    let mut c = Command::new(file);
    c.arg(&e.camera).arg(e.verdict.words()).arg(e.picture.clone().unwrap_or_default());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // no black window
    if let Ok(mut child) = c.spawn() {
        std::thread::spawn(move || child.wait());
    }
}

fn run(args: &[&str]) -> Result<()> {
    match args {
        [] => app::open(false),
        ["demo"] => app::open(true),
        ["get"] => {
            fetch::get(|t| println!("{t}"))?;
            println!("The models are ready.");
            Ok(())
        }
        ["add", name, photos @ .., "--agreed"] if !photos.is_empty() => {
            let photos: Vec<PathBuf> = photos.iter().map(PathBuf::from).collect();
            let (prints, left_out) = study(&eyes()?, &photos)?;
            left_out.iter().for_each(|l| println!("Not used, {l}"));
            let used = prints.len();
            List::open(&home())?.add(name, prints)?;
            println!(
                "{name} is on the list, from {used} photos.{}",
                if used < 3 { " Three or more work better." } else { "" }
            );
            Ok(())
        }
        ["add", ..] => Err("write a name, the photos and --agreed. It means that this person said yes".into()),
        ["remove", name] => {
            List::open(&home())?.remove(name)?;
            println!("{name} is forgotten.");
            Ok(())
        }
        ["list"] => {
            for p in List::open(&home())?.people {
                println!("{} ({} photos)", p.name, p.prints.len());
            }
            Ok(())
        }
        ["webcams"] => {
            camera::webcams()?.iter().for_each(|w| println!("webcam:{w}"));
            Ok(())
        }
        ["watch"] => watch(),
        ["check", video] => check(Path::new(video)),
        ["sign", file] => Ok(std::fs::write(file, sign::SVG)?),
        ["help" | "--help" | "-h"] => {
            println!("{HELP}");
            Ok(())
        }
        _ => Err(format!("unknown command\n\n{HELP}").into()),
    }
}

fn watch() -> Result<()> {
    let cameras = camera::all(&home())?;
    if cameras.is_empty() {
        return Err(format!("write your cameras in {}", home().join("cameras.txt").display()).into());
    }
    let guard = Guard::start(&home(), Arc::new(eyes()?), cameras, alert)?;
    let (mut told, mut troubles) = (vec![], vec![]);
    loop {
        sleep(Duration::from_millis(300));
        let s = guard.state.lock().unwrap().clone();
        for v in s.views {
            let t = (v.name, v.problem);
            if !troubles.contains(&t) {
                if let Some(p) = &t.1 {
                    println!("{}: {p}", t.0);
                }
                troubles.retain(|o: &(String, _)| o.0 != t.0);
                troubles.push(t);
            }
        }
        for e in s.entries.iter().rev() {
            let id = (e.camera.clone(), e.visit, e.verdict.clone());
            if !told.contains(&id) {
                println!("{}  {}  {}", e.at.format("%H:%M:%S"), e.camera, e.verdict.words());
                told.push(id);
                if told.len() > 1000 {
                    told.remove(0);
                }
            }
        }
    }
}

fn check(video: &Path) -> Result<()> {
    let (eyes, list) = (eyes()?, List::open(&home())?);
    let (mut watch, mut ends) = (Watch::default(), std::collections::BTreeMap::new());
    camera::whole(video, |at, p| {
        if let Some((events, _)) = watch.look(&eyes, &list, at, &p)? {
            for e in events {
                println!("{:02}:{:02}  visit {}  {}", at as u64 / 60, at as u64 % 60, e.visit, e.verdict.words());
                ends.insert(e.visit, e.verdict);
            }
        }
        Ok(())
    })?;
    let count = |f: fn(&Verdict) -> bool| ends.values().filter(|v| f(v)).count();
    println!(
        "{} visits: {} on the list, {} not on the list, {} could not be seen",
        ends.len(),
        count(|v| matches!(v, Verdict::OnList(_))),
        count(|v| *v == Verdict::NotOnList),
        count(|v| *v == Verdict::CouldNotTell)
    );
    Ok(())
}
