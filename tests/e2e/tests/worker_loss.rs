//! Alone in its process, because it ends every geometry worker that the process started.

#[path = "flows/support/mod.rs"]
mod support;

use std::{process::Command as Program, thread, time::Duration};

use allsmith_doc_model::{AxisRef, EntityId, FeatureKind, HoleDepth, PlaneRef, Sketch, SketchEntity, SketchGeometry};
use allsmith_session::{ErrorCode, HostMode, testing::samples::box_part};
use support::*;

fn end_workers() {
    let own = format!("ParentProcessId={} AND Name='kernel-worker.exe'", std::process::id());
    let script = format!(
        "$found = @(Get-CimInstance Win32_Process -Filter \"{own}\"); \
         $found | ForEach-Object {{ Stop-Process -Id $_.ProcessId -Force }}; exit [int]($found.Count -ne 1)"
    );
    let ended = Program::new("powershell").args(["-NoProfile", "-Command", &script]).status().unwrap();
    assert!(ended.success(), "there was no single worker to end");
}

#[test]
#[ignore = "slow"]
fn t_e2e_04_a_worker_that_dies_during_a_build_costs_only_that_change() {
    let folder = tempfile::tempdir().unwrap();
    let session = open(folder.path(), HostMode::App);
    let part = box_part("Plate", [2100.0, 20.0, 5.0]);
    user(&session, part.commands.clone()).unwrap();
    let at =
        SketchEntity { id: EntityId::new(), construction: false, geometry: SketchGeometry::Point { at: [10.0, 10.0] } };
    let sketch = Sketch { plane: PlaneRef::Xy { offset: 5.0 }, entities: vec![at], constraints: vec![] };
    let (sketch, draw) = add(part.part, FeatureKind::Sketch { sketch });
    let hole = FeatureKind::Hole {
        sketch,
        diameter: 1.0,
        depth: HoleDepth::Through,
        style: Default::default(),
        thread: None,
        target: None,
    };
    let (source, drill) = add(part.part, hole);
    user(&session, vec![draw, drill]).unwrap();
    let before = (session.snapshot(), body(&session, part.part));

    let slow = FeatureKind::LinearPattern { source, axis: AxisRef::X, spacing: 2.0, count: 1000 };
    let result = thread::scope(|scope| {
        let change = scope.spawn(|| user(&session, vec![add(part.part, slow).1]));
        thread::sleep(Duration::from_millis(500));
        end_workers();
        change.join().unwrap()
    });
    assert_eq!(result.unwrap_err().code, ErrorCode::KernelCrash);
    let after = session.snapshot();
    assert_eq!((after.revision, &after.project), (before.0.revision, &before.0.project));
    assert_eq!(body(&session, part.part), before.1);

    user(&session, vec![resize(&part, 6.0)]).unwrap();
    session.save().unwrap();
    assert_near(body(&session, part.part).bounds_max[2], 6.0);
}
