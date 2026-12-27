//! Watches all cameras, decides, and writes down each visit.

use crate::{
    Result,
    camera::{Camera, Feed},
    door::{Door, Event, Seen, Verdict},
    list::{List, SMALLEST, trouble},
    see::{Eyes, Picture, Rect},
};
use chrono::{DateTime, Local};
use std::{
    collections::VecDeque,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    thread::{JoinHandle, sleep, spawn},
    time::{Duration, Instant},
};

/// Visits and their pictures are deleted after this many days.
pub const KEEP_DAYS: i64 = 7;

/// Notices that something moved, so that the models can rest the other times.
#[derive(Default)]
struct Motion {
    usual: Vec<f32>,
}

const ACROSS: usize = 64;
const DOWN: usize = 36;

impl Motion {
    fn moved(&mut self, p: &Picture) -> bool {
        let now: Vec<f32> = (0..DOWN * ACROSS)
            .map(|i| {
                let (cx, cy) = (i % ACROSS, i / ACROSS);
                let (mut sum, mut n) = (0u32, 0u32);
                for y in (cy * p.h / DOWN..(cy + 1) * p.h / DOWN).step_by(4) {
                    for x in (cx * p.w / ACROSS..(cx + 1) * p.w / ACROSS).step_by(4) {
                        sum += p.bgr[(y * p.w + x) * 3 + 1] as u32;
                        n += 1;
                    }
                }
                sum as f32 / n.max(1) as f32
            })
            .collect();
        if self.usual.is_empty() {
            self.usual = now;
            return true;
        }
        // A cloud changes everything a little, and a person changes a part a lot.
        let shift = now.iter().zip(&self.usual).map(|(a, b)| a - b).sum::<f32>() / now.len() as f32;
        let changed = now.iter().zip(&self.usual).filter(|(a, b)| (*a - *b - shift).abs() > 10.0).count();
        self.usual.iter_mut().zip(&now).for_each(|(u, n)| *u += (n - *u) * 0.1);
        changed >= 4
    }
}

/// Someone in the newest picture.
#[derive(Clone, Debug)]
pub struct Shown {
    pub at: Rect,
    pub face: Option<Rect>,
    pub verdict: Option<Verdict>,
}

/// One camera, from pictures to verdicts.
#[derive(Default)]
pub struct Watch {
    motion: Motion,
    pub door: Door,
    looked: Option<f64>,
}

impl Watch {
    /// Studies one picture taken at `now` seconds.
    /// Returns nothing if the picture was not worth studying.
    pub fn look(&mut self, eyes: &Eyes, list: &List, now: f64, p: &Picture) -> Result<Option<(Vec<Event>, Vec<Shown>)>> {
        let moved = self.motion.moved(p);
        let rested = self.looked.is_none_or(|l| now - l > 5.0);
        if !moved && self.door.visits.is_empty() && !rested {
            return Ok(None);
        }
        self.looked = Some(now);
        let (mut seen, mut faces): (Vec<Seen>, Vec<Option<Rect>>) = (vec![], vec![]);
        for (at, _) in eyes.people(p, 0.5)? {
            // The face is in the upper part of a standing person.
            let tall = if at.h > at.w * 1.5 { 0.55 } else { 1.0 };
            let above = Rect {
                x: at.x - at.w * 0.1,
                y: at.y - at.h * 0.08,
                w: at.w * 1.2,
                h: at.h * (tall + 0.08),
            };
            let (part, dx, dy) = p.part(&above);
            let (mut print, mut face) = (None, None);
            if part.w > 20 && part.h > 20 {
                let middle = part.w as f32 / 2.0;
                let off = |f: &Rect| (f.x + f.w / 2.0 - middle).abs();
                let best = eyes.faces(&part, 0.7)?.into_iter().min_by(|a, b| off(&a.at).total_cmp(&off(&b.at)));
                if let Some(f) = best {
                    let whole = Rect {
                        x: f.at.x + dx,
                        y: f.at.y + dy,
                        ..f.at
                    };
                    let taken = faces.iter().flatten().any(|g: &Rect| g.overlap(&whole) > 0.3);
                    if !taken {
                        face = Some(whole);
                        if trouble(&part, &f, SMALLEST).is_none() {
                            print = Some(eyes.print(&part, &f)?);
                        }
                    }
                }
            }
            seen.push(Seen { at, print });
            faces.push(face);
        }
        let places: Vec<Rect> = seen.iter().map(|s| s.at).collect();
        let events = self.door.step(now, seen, list);
        let shown = places
            .into_iter()
            .zip(faces)
            .map(|(at, face)| Shown {
                at,
                face,
                verdict: self.door.visits.iter().find(|v| v.at == at).and_then(|v| v.verdict.clone()),
            })
            .collect();
        Ok(Some((events, shown)))
    }
}

/// What is saved of a visit: the visitor, with every known face covered.
fn visitor(p: &Picture, at: &Rect, people: &[Shown]) -> Picture {
    let mut p = p.clone();
    for one in people.iter().filter(|o| matches!(o.verdict, Some(Verdict::OnList(_)))) {
        // Without a face to cover, the upper part of the person goes.
        let f = one.face.unwrap_or(Rect { h: one.at.h * 0.35, ..one.at });
        p.cover(&Rect {
            x: f.x - f.w * 0.25,
            y: f.y - f.h * 0.25,
            w: f.w * 1.5,
            h: f.h * 1.5,
        });
    }
    p.part(&Rect {
        x: at.x - at.w * 0.1,
        y: at.y - at.h * 0.1,
        w: at.w * 1.2,
        h: at.h * 1.2,
    })
    .0
}

/// One line of the diary.
#[derive(Clone, Debug)]
pub struct Entry {
    pub at: DateTime<Local>,
    pub camera: String,
    pub visit: u64,
    pub verdict: Verdict,
    pub picture: Option<PathBuf>,
}

impl Verdict {
    pub fn words(&self) -> &str {
        match self {
            Verdict::OnList(name) => name,
            Verdict::NotOnList => "Not on the list",
            Verdict::CouldNotTell => "Could not see the face",
        }
    }
}

/// The visits, on the disk. People on the list never get a picture.
pub struct Diary {
    folder: PathBuf,
}

impl Diary {
    pub fn open(home: &Path) -> Result<Diary> {
        let folder = home.join("visits");
        fs::create_dir_all(&folder)?;
        let d = Diary { folder };
        d.clean(Local::now())?;
        Ok(d)
    }

    fn file(&self, day: DateTime<Local>) -> PathBuf {
        self.folder.join(format!("{}.txt", day.format("%Y-%m-%d")))
    }

    /// Writes a visit down. `before` is what was said about it earlier.
    pub fn write(&self, e: &mut Entry, picture: &Picture, before: Option<&Entry>) -> Result<()> {
        let old = before.and_then(|b| b.picture.clone());
        if matches!(e.verdict, Verdict::OnList(_)) {
            // It was someone known after all, so the picture goes.
            if let Some(old) = old {
                fs::remove_file(old)?;
            }
        } else if old.is_some() {
            e.picture = old;
        } else {
            let safe: String = e.camera.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
            let path = self.folder.join(format!("{} {safe} {}.jpg", e.at.format("%Y-%m-%d %H-%M-%S"), e.visit));
            fs::write(&path, picture.jpeg()?)?;
            e.picture = Some(path);
        }
        let mut f = fs::OpenOptions::new().create(true).append(true).open(self.file(e.at))?;
        writeln!(f, "{}\t{}\t{}", e.at.format("%H:%M:%S"), e.camera, e.verdict.words())?;
        Ok(())
    }

    /// Deletes what is older than `KEEP_DAYS`. Only touches files named by this program.
    pub fn clean(&self, now: DateTime<Local>) -> Result<()> {
        let oldest = (now - chrono::Duration::days(KEEP_DAYS)).format("%Y-%m-%d").to_string();
        for f in fs::read_dir(&self.folder)?.flatten() {
            let name = f.file_name().to_string_lossy().to_string();
            let ours = name.ends_with(".txt") || name.ends_with(".jpg");
            let day = name.get(..10).filter(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok());
            if ours && day.is_some_and(|d| d < oldest.as_str()) {
                fs::remove_file(f.path())?;
            }
        }
        Ok(())
    }
}

#[derive(Clone, Default)]
pub struct View {
    pub name: String,
    pub picture: Option<Arc<Picture>>,
    pub people: Vec<Shown>,
    pub problem: Option<String>,
}

#[derive(Clone, Default)]
pub struct State {
    pub views: Vec<View>,
    /// The newest first.
    pub entries: VecDeque<Entry>,
    pub problem: Option<String>,
}

pub struct Guard {
    pub state: Arc<Mutex<State>>,
    pub list: Arc<Mutex<List>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Guard {
    /// `alert` hears about everyone who is not on the list, once per visit.
    pub fn start(home: &Path, eyes: Arc<Eyes>, cameras: Vec<Camera>, alert: impl Fn(&Entry) + Send + 'static) -> Result<Guard> {
        let list = Arc::new(Mutex::new(List::open(home)?));
        let diary = Diary::open(home)?;
        let views = cameras
            .iter()
            .map(|c| View {
                name: c.name.clone(),
                ..Default::default()
            })
            .collect();
        let state = Arc::new(Mutex::new(State { views, ..Default::default() }));
        let stop = Arc::new(AtomicBool::new(false));
        let (to, people, ending) = (state.clone(), list.clone(), stop.clone());
        let thread = spawn(move || {
            let feeds: Vec<Feed> = cameras.iter().map(Feed::start).collect();
            let mut watches: Vec<Watch> = cameras.iter().map(|_| Watch::default()).collect();
            let mut last: Vec<Option<Instant>> = vec![None; cameras.len()];
            let (start, mut cleaned) = (Instant::now(), Instant::now());
            while !ending.load(Relaxed) {
                let mut idle = true;
                for (i, feed) in feeds.iter().enumerate() {
                    let (new, problem) = {
                        let n = feed.newest.lock().unwrap();
                        (n.picture.clone().filter(|p| last[i] != Some(p.0)), n.problem.clone())
                    };
                    to.lock().unwrap().views[i].problem = problem;
                    let Some((at, picture)) = new else { continue };
                    (last[i], idle) = (Some(at), false);
                    let list = people.lock().unwrap().clone();
                    let looked = eyes.clone();
                    let result = watches[i].look(&looked, &list, (at - start).as_secs_f64(), &picture);
                    let mut s = to.lock().unwrap();
                    s.views[i].picture = Some(picture.clone());
                    match result {
                        Ok(None) => s.views[i].people.clear(),
                        Err(e) => s.problem = Some(e.to_string()),
                        Ok(Some((events, shown))) => {
                            s.views[i].people = shown.clone();
                            for e in events {
                                let mut entry = Entry {
                                    at: Local::now(),
                                    camera: cameras[i].name.clone(),
                                    visit: e.visit,
                                    verdict: e.verdict,
                                    picture: None,
                                };
                                let same = |b: &Entry| b.camera == entry.camera && b.visit == entry.visit;
                                let before = s.entries.iter().position(same).and_then(|k| s.entries.remove(k));
                                let at = watches[i].door.visits.iter().find(|v| v.id == entry.visit).map_or(Rect::default(), |v| v.at);
                                let saved = visitor(&picture, &at, &shown);
                                if let Err(e) = diary.write(&mut entry, &saved, before.as_ref()) {
                                    s.problem = Some(format!("cannot write the visit down: {e}"));
                                }
                                let already = before.is_some_and(|b| !matches!(b.verdict, Verdict::OnList(_)));
                                if !matches!(entry.verdict, Verdict::OnList(_)) && !already {
                                    alert(&entry);
                                }
                                s.entries.push_front(entry);
                                s.entries.truncate(200);
                            }
                        }
                    }
                }
                if cleaned.elapsed().as_secs() > 3600 {
                    cleaned = Instant::now();
                    if let Err(e) = diary.clean(Local::now()) {
                        to.lock().unwrap().problem = Some(format!("cannot delete old visits: {e}"));
                    }
                }
                if idle {
                    sleep(Duration::from_millis(30));
                }
            }
        });
        Ok(Guard {
            state,
            list,
            stop,
            thread: Some(thread),
        })
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grey(light: u8) -> Picture {
        Picture {
            w: 640,
            h: 360,
            bgr: vec![light; 640 * 360 * 3],
        }
    }

    #[test]
    fn clouds_are_not_people() {
        let mut m = Motion::default();
        m.moved(&grey(100));
        assert!(!m.moved(&grey(100)));
        assert!(!m.moved(&grey(130)), "the whole picture got lighter");
        let mut p = grey(130);
        for y in 100..250 {
            p.bgr[(y * 640 + 200) * 3..(y * 640 + 260) * 3].fill(20);
        }
        assert!(m.moved(&p));
    }

    #[test]
    fn someone_known_is_covered_in_the_picture_of_a_stranger() {
        let at = |x: f32| Rect {
            x,
            y: 100.0,
            w: 80.0,
            h: 200.0,
        };
        let face = |x: f32| Rect {
            x: x + 20.0,
            y: 110.0,
            w: 40.0,
            h: 40.0,
        };
        let people = [
            Shown {
                at: at(100.0),
                face: Some(face(100.0)),
                verdict: Some(Verdict::NotOnList),
            },
            Shown {
                at: at(160.0),
                face: Some(face(160.0)),
                verdict: Some(Verdict::OnList("Ana".into())),
            },
        ];
        let saved = visitor(&grey(200), &people[0].at, &people);
        assert_eq!((saved.w, saved.h), (96, 240));
        let dark = |x: usize, y: usize| saved.bgr[(y * saved.w + x) * 3] == 0;
        assert!(dark(80, 45) && !dark(48, 45), "only the known face is covered");
    }

    #[test]
    fn known_people_keep_no_picture_and_old_visits_go() {
        let home = std::env::temp_dir().join(format!("doorlist-diary-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        let d = Diary::open(&home).unwrap();
        let entry = |verdict| Entry {
            at: Local::now(),
            camera: "Front/door".into(),
            visit: 4,
            verdict,
            picture: None,
        };
        let pictures = || {
            fs::read_dir(home.join("visits"))
                .unwrap()
                .flatten()
                .filter(|f| f.path().extension().is_some_and(|e| e == "jpg"))
                .count()
        };
        let mut first = entry(Verdict::CouldNotTell);
        d.write(&mut first, &grey(9), None).unwrap();
        assert_eq!(pictures(), 1);
        d.write(&mut entry(Verdict::OnList("Ana".into())), &grey(9), Some(&first)).unwrap();
        assert_eq!(pictures(), 0, "it was Ana after all");
        fs::write(home.join("visits/my notes.txt"), "keep").unwrap();
        d.clean(Local::now() + chrono::Duration::days(KEEP_DAYS + 2)).unwrap();
        assert_eq!(fs::read_dir(home.join("visits")).unwrap().count(), 1, "only the user's own file is left");
        fs::remove_dir_all(home).unwrap();
    }
}
