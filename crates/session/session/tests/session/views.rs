//! What a view answers while the project goes on.

use allsmith_session::{Actor, ProjectView};

use crate::common::{Rig, resize};

#[test]
fn t_session_35_a_view_goes_on_answering_from_its_version() {
    let rig = Rig::app();
    let lid = rig.add_box("Lid", [50.0, 30.0, 2.0]);
    let revision = rig.revision();
    let seen = |view: &ProjectView<'_>| {
        let snapshot = view.snapshot();
        assert_eq!(snapshot.revision, view.revision());
        let top = view.topology(lid.part).unwrap().bodies[0].bounds_max[2];
        (view.revision(), snapshot.undo.as_ref().map(|step| step.label.clone()), top)
    };
    let before = rig.session.view();
    let first = seen(&before);
    assert_eq!((first.0, first.2), (revision, 2.0));

    rig.user(vec![resize(&lid, 3.0)]).unwrap();
    let after = rig.session.view();
    let second = seen(&after);
    assert_eq!((second.0, second.2), (revision + 1, 3.0));
    assert_ne!(first.1, second.1);

    rig.session.undo(Actor::User, None).unwrap();
    assert_eq!((seen(&before), seen(&after)), (first.clone(), second));
    assert_eq!(seen(&rig.session.view()), (revision + 2, first.1, 2.0));
}
