//! Follows each person in view and decides who they are.
//!
//! One picture is never enough. A name needs several clear looks that agree,
//! and a face that was never seen clearly is reported as such.

use crate::{
    list::{List, OTHER, SAME},
    see::{Print, Rect},
};

/// Clear looks needed before saying anything about a face.
const LOOKS: usize = 3;
/// Only the latest looks count, in case two people crossed.
const LATEST: usize = 8;
/// Someone here this long without a clear look is reported anyway.
const PATIENCE: f64 = 6.0;
/// Someone unseen for this long has left.
const GONE: f64 = 4.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Verdict {
    OnList(String),
    NotOnList,
    CouldNotTell,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub visit: u64,
    pub verdict: Verdict,
}

/// One person in one picture.
pub struct Seen {
    pub at: Rect,
    /// Their face, if it was clear.
    pub print: Option<Print>,
}

#[derive(Clone, Debug)]
pub struct Visit {
    pub id: u64,
    pub at: Rect,
    pub verdict: Option<Verdict>,
    since: f64,
    last: f64,
    looks: Vec<Print>,
}

#[derive(Default)]
pub struct Door {
    pub visits: Vec<Visit>,
    next: u64,
}

impl Door {
    /// Takes everyone seen at one moment, and returns what changed.
    pub fn step(&mut self, now: f64, seen: Vec<Seen>, list: &List) -> Vec<Event> {
        self.visits.retain(|v| now - v.last < GONE);
        let mut free: Vec<bool> = vec![true; self.visits.len()];
        let mut pairs: Vec<(f32, usize, usize)> = vec![];
        for (s, one) in seen.iter().enumerate() {
            for (v, visit) in self.visits.iter().enumerate() {
                let how = nearness(&visit.at, &one.at);
                if how > 0.0 {
                    pairs.push((how, s, v));
                }
            }
        }
        pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut whose: Vec<Option<usize>> = vec![None; seen.len()];
        for (_, s, v) in pairs {
            if whose[s].is_none() && free[v] {
                (whose[s], free[v]) = (Some(v), false);
            }
        }
        for (one, whose) in seen.into_iter().zip(whose) {
            let v = whose.unwrap_or_else(|| {
                self.next += 1;
                self.visits.push(Visit {
                    id: self.next,
                    at: one.at,
                    verdict: None,
                    since: now,
                    last: now,
                    looks: vec![],
                });
                self.visits.len() - 1
            });
            let visit = &mut self.visits[v];
            (visit.at, visit.last) = (one.at, now);
            if let Some(p) = one.print {
                visit.looks.push(p);
                if visit.looks.len() > LATEST {
                    visit.looks.remove(0);
                }
            }
        }
        let mut events = vec![];
        for visit in self.visits.iter_mut().filter(|v| v.last == now) {
            let told = judge(&visit.looks, list).or_else(|| (visit.verdict.is_none() && now - visit.since >= PATIENCE).then_some(Verdict::CouldNotTell));
            if let Some(told) = told.filter(|t| visit.verdict.as_ref() != Some(t)) {
                visit.verdict = Some(told.clone());
                events.push(Event {
                    visit: visit.id,
                    verdict: told,
                });
            }
        }
        events
    }
}

/// Decides from the latest clear looks, or says nothing yet.
fn judge(looks: &[Print], list: &List) -> Option<Verdict> {
    if looks.len() < LOOKS {
        return None;
    }
    // The mean of several looks has less noise than any of them.
    let mut mean: Print = std::array::from_fn(|i| looks.iter().map(|p| p[i]).sum());
    let long = mean.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9);
    mean.iter_mut().for_each(|v| *v /= long);
    let Some((person, how)) = list.nearest(&mean) else {
        return Some(Verdict::NotOnList);
    };
    let agree = looks
        .iter()
        .filter(|p| list.nearest(p).is_some_and(|n| n.0.name == person.name && n.1 >= OTHER))
        .count();
    if how >= SAME && agree * 3 >= looks.len() * 2 {
        return Some(Verdict::OnList(person.name.clone()));
    }
    (how < OTHER).then_some(Verdict::NotOnList)
}

/// How likely two boxes hold the same person, a moment apart.
fn nearness(a: &Rect, b: &Rect) -> f32 {
    let over = a.overlap(b);
    if over > 0.1 {
        return 1.0 + over;
    }
    let far = ((a.x + a.w / 2.0 - b.x - b.w / 2.0).powi(2) + (a.y + a.h / 2.0 - b.y - b.h / 2.0).powi(2)).sqrt();
    let size = a.w.max(b.w);
    let alike = (a.h / b.h).min(b.h / a.h);
    if alike > 0.6 { 1.0 - far / size } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::list::tests::invented;

    fn list() -> (List, std::path::PathBuf) {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        let home = std::env::temp_dir().join(format!("doorlist-door-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let mut l = List::open(&home).unwrap();
        l.add("Ana", vec![invented(1, 0.95, 1)]).unwrap();
        l.add("Bo", vec![invented(2, 0.95, 2)]).unwrap();
        (l, home)
    }

    /// Walks someone past at 4 pictures a second and collects the verdicts.
    fn walk(door: &mut Door, list: &List, from: f64, looks: &[Option<Print>]) -> Vec<Verdict> {
        let mut all = vec![];
        for (i, p) in looks.iter().enumerate() {
            let at = Rect {
                x: 100.0 + i as f32 * 15.0,
                y: 50.0,
                w: 80.0,
                h: 200.0,
            };
            all.extend(door.step(from + i as f64 / 4.0, vec![Seen { at, print: *p }], list));
        }
        all.into_iter().map(|e| e.verdict).collect()
    }

    #[test]
    fn names_need_several_looks() {
        let (l, home) = list();
        let ana = |n| Some(invented(1, 0.6, n));
        assert_eq!(walk(&mut Door::default(), &l, 0.0, &[ana(5), ana(6)]), []);
        assert_eq!(
            walk(&mut Door::default(), &l, 0.0, &[ana(5), ana(6), ana(7), ana(8)]),
            [Verdict::OnList("Ana".into())]
        );
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn strangers_and_hidden_faces_are_different_things() {
        let (l, home) = list();
        let other = |n| Some(invented(9, 0.9, n));
        assert_eq!(
            walk(&mut Door::default(), &l, 0.0, &[other(1), other(2), other(3), other(4)]),
            [Verdict::NotOnList]
        );
        assert_eq!(walk(&mut Door::default(), &l, 0.0, &[None; 40]), [Verdict::CouldNotTell]);
        // One lucky look among strangers' looks is not a name.
        let lucky = [other(11), Some(invented(1, 0.6, 12)), other(13), other(14)];
        assert_eq!(walk(&mut Door::default(), &l, 0.0, &lucky), [Verdict::NotOnList]);
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_stranger_cannot_keep_a_name_after_crossing_someone_known() {
        let (l, home) = list();
        let mut door = Door::default();
        let ana: Vec<_> = (0..8).map(|n| Some(invented(1, 0.6, n))).collect();
        let other: Vec<_> = (0..12).map(|n| Some(invented(9, 0.9, n))).collect();
        assert_eq!(walk(&mut door, &l, 0.0, &ana), [Verdict::OnList("Ana".into())]);
        door.visits[0].at.x = 100.0;
        assert_eq!(walk(&mut door, &l, 2.0, &other), [Verdict::NotOnList]);
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn two_people_are_two_visits() {
        let (l, home) = list();
        let mut door = Door::default();
        let mut said = vec![];
        for i in 0..5 {
            let at = |x| Rect { x, y: 50.0, w: 80.0, h: 200.0 };
            let seen = vec![
                Seen {
                    at: at(50.0 + i as f32 * 10.0),
                    print: Some(invented(1, 0.6, i)),
                },
                Seen {
                    at: at(400.0 - i as f32 * 10.0),
                    print: Some(invented(9, 0.9, i)),
                },
            ];
            said.extend(door.step(i as f64 / 4.0, seen, &l));
        }
        assert_eq!(said.len(), 2);
        assert_ne!(said[0].visit, said[1].visit);
        std::fs::remove_dir_all(home).unwrap();
    }
}
