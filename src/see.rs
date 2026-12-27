//! Finds people and faces in a picture, and turns a face into numbers.

use crate::Result;
use rten::{Model, NodeId, RunOptions, ThreadPool, ValueOrView};
use rten_tensor::{NdTensor, prelude::*};
use std::{path::Path, sync::Arc};

/// A picture with 3 bytes for each point: blue, green, red.
#[derive(Clone, Default)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub bgr: Vec<u8>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Face {
    pub at: Rect,
    /// Eyes, nose and corners of the mouth, from left to right in the picture.
    pub marks: [[f32; 2]; 5],
    pub score: f32,
}

/// 128 numbers that are close together for pictures of the same person.
pub type Print = [f32; 128];

impl Rect {
    /// How much two boxes cover each other, from 0 to 1.
    pub fn overlap(&self, o: &Rect) -> f32 {
        let w = (self.x + self.w).min(o.x + o.w) - self.x.max(o.x);
        let h = (self.y + self.h).min(o.y + o.h) - self.y.max(o.y);
        if w <= 0.0 || h <= 0.0 {
            return 0.0;
        }
        w * h / (self.w * self.h + o.w * o.h - w * h)
    }
}

impl Picture {
    pub fn load(path: &Path) -> Result<Picture> {
        let i = image::open(path)?.to_rgb8();
        let (w, h) = (i.width() as usize, i.height() as usize);
        let mut bgr = i.into_raw();
        bgr.as_chunks_mut::<3>().0.iter_mut().for_each(|p| p.swap(0, 2));
        Ok(Picture { w, h, bgr })
    }

    /// A part of the picture, and where it begins.
    pub fn part(&self, r: &Rect) -> (Picture, f32, f32) {
        let clip = |v: f32, most: usize| (v.max(0.0) as usize).min(most);
        let (x0, y0) = (clip(r.x, self.w), clip(r.y, self.h));
        let (x1, y1) = (clip(r.x + r.w, self.w), clip(r.y + r.h, self.h));
        let bgr = (y0..y1)
            .flat_map(|y| &self.bgr[(y * self.w + x0) * 3..(y * self.w + x1) * 3])
            .copied()
            .collect();
        (Picture { w: x1 - x0, h: y1 - y0, bgr }, x0 as f32, y0 as f32)
    }

    /// Paints over a part.
    pub fn cover(&mut self, r: &Rect) {
        let clip = |v: f32, most: usize| (v.max(0.0) as usize).min(most);
        let (x0, x1) = (clip(r.x, self.w), clip(r.x + r.w, self.w));
        for y in clip(r.y, self.h)..clip(r.y + r.h, self.h) {
            self.bgr[(y * self.w + x0) * 3..(y * self.w + x1) * 3].fill(0);
        }
    }

    pub fn jpeg(&self) -> Result<Vec<u8>> {
        let mut rgb = self.bgr.clone();
        rgb.as_chunks_mut::<3>().0.iter_mut().for_each(|p| p.swap(0, 2));
        let mut out = vec![];
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82).encode(&rgb, self.w as u32, self.h as u32, image::ExtendedColorType::Rgb8)?;
        Ok(out)
    }

    fn at(&self, x: isize, y: isize, c: usize) -> f32 {
        if x < 0 || y < 0 || x >= self.w as isize || y >= self.h as isize {
            return 0.0;
        }
        self.bgr[(y as usize * self.w + x as usize) * 3 + c] as f32
    }

    fn between(&self, x: f32, y: f32, c: usize) -> f32 {
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy, x0, y0) = (x - x0, y - y0, x0 as isize, y0 as isize);
        let top = self.at(x0, y0, c) * (1.0 - fx) + self.at(x0 + 1, y0, c) * fx;
        let low = self.at(x0, y0 + 1, c) * (1.0 - fx) + self.at(x0 + 1, y0 + 1, c) * fx;
        top * (1.0 - fy) + low * fy
    }

    /// Fits the picture into the top left of a square and returns the scale.
    /// Shrinking averages all the points it covers, so small faces survive.
    fn square(&self, side: usize, empty: f32) -> (NdTensor<f32, 4>, f32) {
        let scale = (side as f32 / self.w.max(self.h) as f32).min(1.0);
        let (w, h) = ((self.w as f32 * scale) as usize, (self.h as f32 * scale) as usize);
        let mut t = NdTensor::full([1, 3, side, side], empty);
        let data = t.data_mut().unwrap();
        let step = 1.0 / scale;
        let span = |i: usize, most: usize| {
            let a = (i as f32 * step) as usize;
            (a.min(most - 1), (((i + 1) as f32 * step).ceil() as usize).clamp(a + 1, most))
        };
        for y in 0..h {
            let (y0, y1) = span(y, self.h);
            for x in 0..w {
                let (x0, x1) = span(x, self.w);
                let mut sum = [0u32; 3];
                for row in y0..y1 {
                    for p in self.bgr[(row * self.w + x0) * 3..(row * self.w + x1) * 3].as_chunks::<3>().0 {
                        for c in 0..3 {
                            sum[c] += p[c] as u32;
                        }
                    }
                }
                let n = ((y1 - y0) * (x1 - x0)) as f32;
                for c in 0..3 {
                    data[(c * side + y) * side + x] = sum[c] as f32 / n;
                }
            }
        }
        (t, scale)
    }
}

struct Net {
    model: Model,
    input: NodeId,
    options: RunOptions,
}

impl Net {
    fn load(path: &Path, threads: &Arc<ThreadPool>) -> Result<Net> {
        let model = Model::load_file(path).map_err(|e| format!("cannot open {}: {e}", path.display()))?;
        let input = *model.input_ids().first().ok_or("the model has no input")?;
        let mut options = RunOptions::default();
        options.thread_pool = Some(threads.clone());
        Ok(Net { model, input, options })
    }

    fn run(&self, input: &NdTensor<f32, 4>, names: &[&str]) -> Result<Vec<Vec<f32>>> {
        let out = names.iter().map(|n| self.model.node_id(n)).collect::<std::result::Result<Vec<_>, _>>()?;
        let input: Vec<(NodeId, ValueOrView)> = vec![(self.input, input.view().into())];
        let mut all = vec![];
        for v in self.model.run(input, &out, Some(self.options.clone()))? {
            let t: rten_tensor::Tensor<f32> = v.try_into()?;
            all.push(t.to_vec());
        }
        Ok(all)
    }
}

pub struct Eyes {
    faces: Net,
    prints: Net,
    people: Net,
}

const FACE_SIDE: usize = 640;
const PEOPLE_SIDE: usize = 416;

impl Eyes {
    pub fn open(folder: &Path) -> Result<Eyes> {
        // It runs all day beside other programs, so it never takes every core.
        let threads = Arc::new(ThreadPool::with_num_threads(4));
        Ok(Eyes {
            faces: Net::load(&folder.join("face.onnx"), &threads)?,
            prints: Net::load(&folder.join("name.onnx"), &threads)?,
            people: Net::load(&folder.join("people.onnx"), &threads)?,
        })
    }

    pub fn faces(&self, p: &Picture, least: f32) -> Result<Vec<Face>> {
        let (input, scale) = p.square(FACE_SIDE, 0.0);
        let names: Vec<String> = ["cls", "obj", "bbox", "kps"]
            .iter()
            .flat_map(|n| [8, 16, 32].map(|s| format!("{n}_{s}")))
            .collect();
        let out = self.faces.run(&input, &names.iter().map(|n| n.as_str()).collect::<Vec<_>>())?;
        let mut found = vec![];
        for (level, stride) in [8, 16, 32].into_iter().enumerate() {
            let (cls, obj, bbox, kps) = (&out[level], &out[level + 3], &out[level + 6], &out[level + 9]);
            let (wide, s) = (FACE_SIDE / stride, stride as f32 / scale);
            for i in 0..cls.len() {
                let score = (cls[i].clamp(0.0, 1.0) * obj[i].clamp(0.0, 1.0)).sqrt();
                if score < least {
                    continue;
                }
                let (c, r) = ((i % wide) as f32, (i / wide) as f32);
                let b = &bbox[i * 4..];
                let (w, h) = (b[2].exp() * s, b[3].exp() * s);
                let at = Rect {
                    x: (c + b[0]) * s - w / 2.0,
                    y: (r + b[1]) * s - h / 2.0,
                    w,
                    h,
                };
                let marks = std::array::from_fn(|m| [(kps[i * 10 + m * 2] + c) * s, (kps[i * 10 + m * 2 + 1] + r) * s]);
                found.push(Face { at, marks, score });
            }
        }
        Ok(keep_best(found, |f| (f.score, f.at), 0.3))
    }

    pub fn people(&self, p: &Picture, least: f32) -> Result<Vec<(Rect, f32)>> {
        let (input, scale) = p.square(PEOPLE_SIDE, 114.0);
        let out = self.people.run(&input, &["output"])?.remove(0);
        let mut found = vec![];
        let mut i = 0;
        for stride in [8, 16, 32] {
            let wide = PEOPLE_SIDE / stride;
            let s = stride as f32 / scale;
            for cell in 0..wide * wide {
                let v = &out[i * 85..];
                i += 1;
                let score = v[4] * v[5];
                if score < least {
                    continue;
                }
                let (w, h) = (v[2].exp() * s, v[3].exp() * s);
                let (x, y) = ((v[0] + (cell % wide) as f32) * s, (v[1] + (cell / wide) as f32) * s);
                found.push((
                    Rect {
                        x: x - w / 2.0,
                        y: y - h / 2.0,
                        w,
                        h,
                    },
                    score,
                ));
            }
        }
        Ok(keep_best(found, |f| (f.1, f.0), 0.45))
    }

    pub fn print(&self, p: &Picture, f: &Face) -> Result<Print> {
        let face = upright(p, &f.marks);
        let mut input = NdTensor::zeros([1, 3, CROP, CROP]);
        let data = input.data_mut().unwrap();
        for (i, point) in face.bgr.as_chunks::<3>().0.iter().enumerate() {
            for c in 0..3 {
                data[(2 - c) * CROP * CROP + i] = point[c] as f32; // red first
            }
        }
        let out = self.prints.run(&input, &["fc1"])?.remove(0);
        let long = out.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9);
        Ok(std::array::from_fn(|i| out[i] / long))
    }
}

/// How alike two faces are, from -1 to 1.
pub fn alike(a: &Print, b: &Print) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

fn keep_best<T>(mut all: Vec<T>, of: impl Fn(&T) -> (f32, Rect), most: f32) -> Vec<T> {
    all.sort_by(|a, b| of(b).0.total_cmp(&of(a).0));
    let mut kept: Vec<T> = vec![];
    for t in all {
        if kept.iter().all(|k| of(k).1.overlap(&of(&t).1) < most) {
            kept.push(t);
        }
    }
    kept
}

pub const CROP: usize = 112;
/// Where the model expects the eyes, the nose and the mouth.
const PLACES: [[f32; 2]; 5] = [
    [38.2946, 51.6963],
    [73.5318, 51.5014],
    [56.0252, 71.7366],
    [41.5493, 92.3655],
    [70.7299, 92.2041],
];

/// Turns, moves and scales a face so that its marks land on `PLACES`.
pub fn upright(p: &Picture, marks: &[[f32; 2]; 5]) -> Picture {
    let mean = |m: &[[f32; 2]; 5], i: usize| m.iter().map(|p| p[i]).sum::<f32>() / 5.0;
    let (fx, fy, tx, ty) = (mean(marks, 0), mean(marks, 1), mean(&PLACES, 0), mean(&PLACES, 1));
    // The least squares turn and scale, from the places back to the picture.
    let (mut a, mut b, mut size) = (0.0, 0.0, 0.0);
    for (m, t) in marks.iter().zip(&PLACES) {
        let (x, y, u, v) = (m[0] - fx, m[1] - fy, t[0] - tx, t[1] - ty);
        a += x * u + y * v;
        b += x * v - y * u;
        size += x * x + y * y;
    }
    let (a, b) = (a / size, b / size);
    let whole = (a * a + b * b).max(1e-9);
    let mut bgr = Vec::with_capacity(CROP * CROP * 3);
    for y in 0..CROP {
        for x in 0..CROP {
            let (u, v) = (x as f32 - tx, y as f32 - ty);
            let (sx, sy) = ((a * u + b * v) / whole + fx, (a * v - b * u) / whole + fy);
            for c in 0..3 {
                bgr.push(p.between(sx, sy, c).round() as u8);
            }
        }
    }
    Picture { w: CROP, h: CROP, bgr }
}
