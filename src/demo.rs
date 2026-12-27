//! An invented front door, drawn like the figures on a road sign, so the
//! window can be seen without a camera and without anybody's face.

use chrono::{Duration, Local};
use doorlist::{
    door::Verdict,
    guard::{Entry, Shown, State, View},
    see::{Picture, Rect},
};
use std::sync::Arc;

struct Paper(Picture);

impl Paper {
    fn new(color: [u8; 3]) -> Paper {
        let (w, h) = (960, 540);
        Paper(Picture {
            w,
            h,
            bgr: (0..w * h).flat_map(|_| [color[2], color[1], color[0]]).collect(),
        })
    }

    /// A box with round corners.
    fn round(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: [u8; 3]) {
        for py in y.max(0.0) as usize..((y + h) as usize).min(self.0.h) {
            for px in x.max(0.0) as usize..((x + w) as usize).min(self.0.w) {
                let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
                let (dx, dy) = (fx - fx.clamp(x + r, x + w - r), fy - fy.clamp(y + r, y + h - r));
                let cover = (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
                let i = (py * self.0.w + px) * 3;
                for k in 0..3 {
                    let b = &mut self.0.bgr[i + k];
                    *b = (*b as f32 * (1.0 - cover) + c[2 - k] as f32 * cover) as u8;
                }
            }
        }
    }

    fn person(&mut self, x: f32, feet: f32, tall: f32, c: [u8; 3]) -> (Rect, Rect) {
        let u = tall / 10.0;
        self.round(x - u * 0.85, feet - tall, u * 1.7, u * 1.7, u * 0.85, c);
        self.round(x - u * 1.7, feet - u * 8.0, u * 3.4, u * 4.2, u * 0.7, c);
        self.round(x - u * 1.15, feet - u * 5.0, u, u * 5.0, u * 0.45, c);
        self.round(x + u * 0.15, feet - u * 5.0, u, u * 5.0, u * 0.45, c);
        let face = Rect {
            x: x - u * 0.85,
            y: feet - tall,
            w: u * 1.7,
            h: u * 1.7,
        };
        (
            Rect {
                x: x - u * 1.9,
                y: feet - tall - u * 0.2,
                w: u * 3.8,
                h: tall + u * 0.4,
            },
            face,
        )
    }
}

const WHITE: [u8; 3] = [240, 243, 238];

fn door() -> View {
    let mut p = Paper::new([126, 148, 140]);
    p.round(0.0, 410.0, 960.0, 140.0, 0.0, [94, 113, 106]);
    p.round(370.0, 90.0, 220.0, 322.0, 6.0, [58, 74, 69]);
    p.round(384.0, 104.0, 192.0, 308.0, 4.0, [88, 60, 48]);
    p.round(548.0, 262.0, 14.0, 14.0, 7.0, [214, 178, 92]);
    let known = p.person(270.0, 500.0, 330.0, WHITE);
    let other = p.person(690.0, 505.0, 345.0, WHITE);
    let shown = |(at, face): (Rect, Rect), verdict| Shown {
        at,
        face: Some(face),
        verdict: Some(verdict),
    };
    View {
        name: "Front door".into(),
        people: vec![shown(known, Verdict::OnList("Ana".into())), shown(other, Verdict::NotOnList)],
        picture: Some(Arc::new(p.0)),
        problem: None,
    }
}

fn garage() -> View {
    let mut p = Paper::new([70, 82, 80]);
    p.round(0.0, 420.0, 960.0, 130.0, 0.0, [52, 61, 59]);
    p.round(250.0, 120.0, 460.0, 302.0, 8.0, [104, 118, 114]);
    for i in 0..5 {
        p.round(262.0, 134.0 + i as f32 * 57.0, 436.0, 48.0, 4.0, [88, 101, 97]);
    }
    View {
        name: "Garage".into(),
        picture: Some(Arc::new(p.0)),
        ..Default::default()
    }
}

pub fn state() -> (State, Vec<String>) {
    let entry = |minutes, camera: &str, visit, verdict| Entry {
        at: Local::now() - Duration::minutes(minutes),
        camera: camera.into(),
        visit,
        verdict,
        picture: None,
    };
    let known = |n: &str| Verdict::OnList(n.into());
    let entries = [
        entry(0, "Front door", 9, Verdict::NotOnList),
        entry(1, "Front door", 8, known("Ana")),
        entry(47, "Garage", 7, known("Mr. Osei")),
        entry(95, "Front door", 6, Verdict::CouldNotTell),
        entry(128, "Front door", 5, known("Ana")),
        entry(214, "Garage", 4, known("Lucía")),
        entry(301, "Front door", 3, known("Mr. Osei")),
    ];
    let people = ["Ana", "Lucía", "Mr. Osei"].map(String::from).to_vec();
    (
        State {
            views: vec![door(), garage()],
            entries: entries.into(),
            problem: None,
        },
        people,
    )
}
