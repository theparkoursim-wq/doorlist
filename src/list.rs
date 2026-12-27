//! The people on the list. Only numbers are kept, never their photos.

use crate::{
    Result,
    see::{Eyes, Face, Picture, Print, alike, upright},
};
use std::{fs, path::Path, path::PathBuf};

/// Two faces at least this alike are the same person.
/// Measured with the scripts in `measure`; the README has the numbers.
pub const SAME: f32 = 0.44;
/// Below this, a clear face belongs to nobody on the list.
pub const OTHER: f32 = 0.30;
/// Faces narrower than this many points are too small to judge.
pub const SMALLEST: f32 = 40.0;

#[derive(Clone, Debug)]
pub struct Person {
    pub name: String,
    pub prints: Vec<Print>,
    file: PathBuf,
}

#[derive(Clone, Debug, Default)]
pub struct List {
    pub people: Vec<Person>,
    folder: PathBuf,
}

impl Person {
    /// The nearest of this person's photos.
    pub fn like(&self, p: &Print) -> f32 {
        self.prints.iter().map(|q| alike(p, q)).fold(-1.0, f32::max)
    }
}

impl List {
    pub fn open(home: &Path) -> Result<List> {
        let folder = home.join("people");
        fs::create_dir_all(&folder)?;
        let mut people = vec![];
        for entry in fs::read_dir(&folder)? {
            let file = entry?.path();
            if file.extension().is_some_and(|e| e == "txt") {
                let text = fs::read_to_string(&file)?;
                people.push(read(&text, file.clone()).ok_or_else(|| format!("{} is damaged", file.display()))?);
            }
        }
        people.sort_by_key(|p| p.name.to_lowercase());
        Ok(List { people, folder })
    }

    /// The most alike person, and how alike.
    pub fn nearest(&self, p: &Print) -> Option<(&Person, f32)> {
        self.people.iter().map(|q| (q, q.like(p))).max_by(|a, b| a.1.total_cmp(&b.1))
    }

    pub fn add(&mut self, name: &str, prints: Vec<Print>) -> Result<()> {
        let name = name.trim();
        if name.is_empty() || name.contains(['\n', '\r', '\t']) {
            return Err("write a name first".into());
        }
        if self.people.iter().any(|p| p.name.eq_ignore_ascii_case(name)) {
            return Err(format!("{name} is already on the list").into());
        }
        if prints.is_empty() {
            return Err("none of the photos can be used".into());
        }
        // Two people this alike would be mistaken for each other.
        for p in &prints {
            if let Some((other, how)) = self.nearest(p).filter(|n| n.1 >= SAME) {
                return Err(format!("this face is too much like {} ({:.0}%), who is already on the list", other.name, how * 100.0).into());
            }
        }
        let mut n = 1;
        let file = loop {
            let file = self.folder.join(format!("person-{n}.txt"));
            if !file.exists() {
                break file;
            }
            n += 1;
        };
        let mut text = format!("{name}\n");
        for p in &prints {
            text += &p.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(" ");
            text.push('\n');
        }
        fs::write(&file, text)?;
        self.people.push(Person {
            name: name.into(),
            prints,
            file,
        });
        self.people.sort_by_key(|p| p.name.to_lowercase());
        Ok(())
    }

    /// Forgets a person: the file with their numbers is the only copy.
    pub fn remove(&mut self, name: &str) -> Result<()> {
        let at = self
            .people
            .iter()
            .position(|p| p.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| format!("{name} is not on the list"))?;
        fs::remove_file(&self.people[at].file)?;
        self.people.remove(at);
        Ok(())
    }
}

fn read(text: &str, file: PathBuf) -> Option<Person> {
    let mut lines = text.lines();
    let name = lines.next()?.to_string();
    let prints = lines
        .map(|l| l.split(' ').map(|v| v.parse().ok()).collect::<Option<Vec<f32>>>()?.try_into().ok())
        .collect::<Option<Vec<Print>>>()?;
    (!name.is_empty() && !prints.is_empty()).then_some(Person { name, prints, file })
}

/// Why a face cannot be judged, if so.
pub fn trouble(p: &Picture, f: &Face, smallest: f32) -> Option<&'static str> {
    let [left, right, nose, ..] = f.marks;
    let eyes = ((right[0] - left[0]).powi(2) + (right[1] - left[1]).powi(2)).sqrt();
    if f.at.w < smallest {
        return Some("the face is too small");
    }
    // Seen from the front, the nose is halfway between the eyes.
    if eyes < f.at.w * 0.25 || ((nose[0] - (left[0] + right[0]) / 2.0) / eyes).abs() > 0.35 {
        return Some("the face is turned away");
    }
    let (light, detail) = light_and_detail(&upright(p, &f.marks));
    if light < 35.0 {
        return Some("it is too dark");
    }
    (detail < 12.0).then_some("it is blurred")
}

/// The mean light, and how much it changes from point to point.
fn light_and_detail(p: &Picture) -> (f32, f32) {
    let grey: Vec<f32> = p
        .bgr
        .as_chunks::<3>()
        .0
        .iter()
        .map(|c| (c[0] as f32 + c[1] as f32 * 2.0 + c[2] as f32) / 4.0)
        .collect();
    let (mut sum, mut square, mut n) = (0.0, 0.0, 0.0);
    for y in 1..p.h - 1 {
        for x in 1..p.w - 1 {
            let i = y * p.w + x;
            let edge = grey[i - 1] + grey[i + 1] + grey[i - p.w] + grey[i + p.w] - 4.0 * grey[i];
            (sum, square, n) = (sum + edge, square + edge * edge, n + 1.0);
        }
    }
    (grey.iter().sum::<f32>() / grey.len() as f32, square / n - (sum / n) * (sum / n))
}

/// Reads photos of one person. Returns their prints, and why others were left out.
pub fn study(eyes: &Eyes, photos: &[PathBuf]) -> Result<(Vec<Print>, Vec<String>)> {
    let (mut prints, mut left_out): (Vec<Print>, Vec<String>) = (vec![], vec![]);
    for path in photos {
        let mut no = |why: &str| left_out.push(format!("{}: {why}", path.file_name().unwrap_or_default().to_string_lossy()));
        let Ok(p) = Picture::load(path) else {
            no("it is not a JPEG or PNG photo");
            continue;
        };
        let mut faces = eyes.faces(&p, 0.8)?;
        faces.sort_by(|a, b| b.at.w.total_cmp(&a.at.w));
        // Small faces in the background are not a doubt about whose photo it is.
        let face = match faces.as_slice() {
            [] => {
                no("no face was found");
                continue;
            }
            [a, b, ..] if b.at.w > a.at.w * 0.6 => {
                no("there is more than one face");
                continue;
            }
            [a, ..] => a,
        };
        if let Some(why) = trouble(&p, face, 80.0) {
            no(why);
            continue;
        }
        let print = eyes.print(&p, face)?;
        if !prints.is_empty() && prints.iter().all(|q| alike(q, &print) < OTHER) {
            no("it looks like someone else");
            continue;
        }
        prints.push(print);
    }
    Ok((prints, left_out))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// An invented face: mostly along one direction, plus a little of another.
    pub fn invented(who: usize, how: f32, noise: usize) -> Print {
        let mut p = [0.0; 128];
        p[who] = how;
        p[64 + noise % 64] = (1.0 - how * how).sqrt();
        p
    }

    fn folder(name: &str) -> PathBuf {
        let f = std::env::temp_dir().join(format!("doorlist-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&f);
        f
    }

    #[test]
    fn people_are_kept_and_really_forgotten() {
        let home = folder("kept");
        let mut l = List::open(&home).unwrap();
        l.add("Ana", vec![invented(1, 0.9, 1), invented(1, 0.8, 2)]).unwrap();
        l.add("Bo", vec![invented(2, 0.9, 3)]).unwrap();
        assert!(l.add("ana", vec![invented(3, 0.9, 1)]).is_err(), "the same name twice");
        assert!(l.add("Cy", vec![invented(1, 0.9, 1)]).is_err(), "the same face twice");
        let again = List::open(&home).unwrap();
        assert_eq!(again.people.len(), 2);
        assert_eq!(again.nearest(&invented(1, 0.9, 9)).unwrap().0.name, "Ana");
        l.remove("Ana").unwrap();
        assert_eq!(List::open(&home).unwrap().people.len(), 1);
        for f in fs::read_dir(home.join("people")).unwrap() {
            assert!(!fs::read_to_string(f.unwrap().path()).unwrap().contains("Ana"));
        }
        fs::remove_dir_all(home).unwrap();
    }
}
