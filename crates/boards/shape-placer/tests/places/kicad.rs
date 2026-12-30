//! T-SEAT-02: parts of KiCad, whose places are known, find back after another program has turned and moved them.

use std::{
    fs,
    path::{Path, PathBuf},
    thread,
    time::Instant,
};

use allsmith_electronics_model::{Board, Length, ShapePlace};
use allsmith_kernel_proto::{KernelRequest, KernelResponse, ShapeFile, StateId};
use allsmith_kicad_format::{Source, read_footprint, testing::kicad};
use allsmith_shape_placer::places;
use kernel_worker::Worker;

use crate::support::{TIME, corners, distance, rotations, stood, turned_and_moved};

/// Every so many of KiCad's footprints one is tried. About half of them have exactly one shape that KiCad brings along.
const STEP: usize = 50;
const READERS: usize = 4;

struct Tried {
    footprint: String,
    /// The first of the places that is right.
    rank: Option<usize>,
}

fn entries(folder: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<_> = fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path()).collect();
    paths.sort();
    paths
}

/// Nothing for a footprint without a shape, or with several.
fn tried(number: usize, file: &Path, shapes: &Path) -> Option<Tried> {
    let text = fs::read_to_string(file).unwrap();
    let footprint = read_footprint(Source { file: "part", text: &text }).unwrap().item.part;
    let [model] = &footprint.models[..] else { return None };
    let shape = ShapeFile::Step { file: fs::read(shapes.join(&model.file)).ok()?, scale: model.scale.map(f64::from) };
    let request = KernelRequest::LoadShape { output: StateId([1; 32]), shape };
    let Ok(KernelResponse::Shape { mesh, .. }) = Worker::default().handle(request) else {
        panic!("{} cannot be read", model.file)
    };
    let mesh = turned_and_moved(&mesh, &model.place());
    let rotation = rotations().nth(37 * number % 64).unwrap();
    let offset = [17, 29, 43].map(|step| Length::from_um((1_000 * step * number as i64) % 80_000 - 40_000));
    let foreign = turned_and_moved(&mesh, &ShapePlace { rotation, offset, ..ShapePlace::default() });

    let start = Instant::now();
    let found = places(&footprint, &foreign, Board::USUAL_THICKNESS);
    let took = start.elapsed();
    assert!(took <= TIME, "{took:?} for {}", file.display());
    let truth = corners(&mesh);
    let rank = found.iter().position(|place| covers(&stood(&foreign, place), &truth));
    Some(Tried { footprint: file.file_stem().unwrap().to_string_lossy().into_owned(), rank })
}

/// Whether nine of ten corners are where the other shape has some as well. What is left may be a mark on its top.
fn covers(shape: &[[f64; 3]], truth: &[[f64; 3]]) -> bool {
    let step = truth.len().div_ceil(20_000);
    let looked_at: Vec<_> = shape.iter().step_by(step * truth.len().div_ceil(300 * step)).collect();
    let is_near = |corner: &[f64; 3]| truth.iter().step_by(step).any(|other| distance(corner, other) <= 0.25);
    10 * looked_at.iter().filter(|corner| is_near(corner)).count() >= 9 * looked_at.len()
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_seat_02_parts_of_kicad_find_back_to_their_places() {
    let folder = kicad().join("share/kicad");
    let shapes = folder.join("3dmodels");
    let files = entries(&folder.join("footprints")).into_iter().flat_map(|library| entries(&library));
    let files: Vec<_> = files.step_by(STEP).enumerate().collect();
    let tried: Vec<Tried> = thread::scope(|scope| {
        let read = |reader| {
            let files = files.iter().skip(reader).step_by(READERS);
            files.filter_map(|(number, file)| tried(*number, file, &shapes)).collect::<Vec<_>>()
        };
        let readers: Vec<_> = (0..READERS).map(|reader| scope.spawn(move || read(reader))).collect();
        readers.into_iter().flat_map(|reader| reader.join().unwrap()).collect()
    });
    assert!(tried.len() > 100, "only {} footprints have a shape", tried.len());
    let share = |is_right: fn(usize) -> bool| {
        100 * tried.iter().filter(|part| part.rank.is_some_and(is_right)).count() / tried.len()
    };
    let (first, any) = (share(|rank| rank == 0), share(|_| true));
    let lost: Vec<_> = tried.iter().filter(|part| part.rank.is_none()).map(|part| &part.footprint).collect();
    assert!(first >= 80 && any >= 92, "{first} % are right at once and {any} % at all, not so {lost:?}");
}
