// Reads "half label kind size file" lines, writes the same with the face width, what is wrong with it, and its numbers.
use doorlist::see::*;
use std::{io::Write, path::Path};
fn main() -> doorlist::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let eyes = Eyes::open(Path::new(&a[0]))?;
    let mut out = std::io::BufWriter::new(std::fs::File::create(&a[2])?);
    for line in std::fs::read_to_string(&a[1])?.lines() {
        let p = Picture::load(Path::new(line.split(' ').nth(4).unwrap()))?;
        let mid = |f: &Face| (f.at.x + f.at.w / 2.0 - p.w as f32 / 2.0).abs() + (f.at.y + f.at.h / 2.0 - p.h as f32 / 2.0).abs();
        let faces = eyes.faces(&p, 0.6)?;
        let Some(f) = faces.iter().min_by(|a, b| mid(a).total_cmp(&mid(b))) else {
            writeln!(out, "{line} none")?;
            continue;
        };
        let v = eyes.print(&p, f)?;
        let clear = doorlist::list::trouble(&p, f, 40.0).unwrap_or("clear").replace(' ', "-");
        writeln!(
            out,
            "{line} {:.1} {clear} {}",
            f.at.w,
            v.iter().map(|v| format!("{v:.5}")).collect::<Vec<_>>().join(",")
        )?;
    }
    Ok(())
}
