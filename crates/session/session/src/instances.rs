//! Another part in the place of one, and one part at more places in an assembly (D153).

use std::{collections::BTreeMap, iter};

use allsmith_assembly_solver::{CarriedOver, Places, carry_over, displaced, equal_places, sort_places};
use allsmith_doc_model::{
    Assembly, AssemblyId, Command, DocError, FrameRef, Instance, InstanceId, Joint, JointFrame, JointId, PartId,
    Project, apply, limits::MAX_PATTERN_COUNT, next_name, without_number,
};
use serde::Serialize;
use serde_json::json;
use ts_rs::TS;

use crate::{
    ChangeOutcome, ErrorCode, ExchangeRequest, RepeatRequest, Repetition, Session, SessionError,
    assemblies::{shape_of, state_of},
    labels::{EXCHANGE_PART, REPEAT_INSTANCE},
    model::{Model, not_found},
    session::logged,
};

/// What became of the joints of instances that have another part now.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Exchanged {
    pub outcome: ChangeOutcome,
    pub kept: Vec<JointId>,
    /// They are broken now. What they held stays where it was.
    pub lost: Vec<LostJoint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct LostJoint {
    pub joint: JointId,
    pub reason: String,
}

/// What came of repeating an instance.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Repeated {
    pub outcome: ChangeOutcome,
    pub made: Vec<InstanceId>,
    /// Those of the same part or board that were at one of the places already.
    pub taken: Vec<InstanceId>,
}

impl Session {
    pub fn exchange_part(&self, request: ExchangeRequest) -> Result<Exchanged, SessionError> {
        let ExchangeRequest { actor, base_revision, assembly, instances, part } = request;
        logged(actor, "exchange_part", || {
            let mut writer = self.begin(actor, base_revision)?;
            let Exchange { commands, kept, lost } = exchange(&writer.model, assembly, &instances, part)?;
            let outcome = self.change(&mut writer, actor, &commands, Some(EXCHANGE_PART.to_owned()))?;
            Ok(Exchanged { outcome, kept, lost })
        })
    }

    pub fn repeat_instance(&self, request: RepeatRequest) -> Result<Repeated, SessionError> {
        let RepeatRequest { actor, base_revision, assembly, repetition } = request;
        logged(actor, "repeat_instance", || {
            let mut writer = self.begin(actor, base_revision)?;
            let Repeat { commands, made, taken } = repeat(&writer.model, assembly, &repetition)?;
            let outcome = self.change(&mut writer, actor, &commands, Some(REPEAT_INSTANCE.to_owned()))?;
            Ok(Repeated { outcome, made, taken })
        })
    }
}

pub(crate) struct Exchange {
    pub commands: Vec<Command>,
    pub kept: Vec<JointId>,
    pub lost: Vec<LostJoint>,
}

pub(crate) fn exchange(
    model: &Model,
    assembly: AssemblyId,
    instances: &[InstanceId],
    part: PartId,
) -> Result<Exchange, SessionError> {
    if instances.is_empty() {
        return Err(refused("name at least one instance"));
    }
    let mut changing = Changing { project: Project::clone(&model.project), commands: Vec::new() };
    // The joints that the exchange is about, with why some of them are lost.
    let mut fate: BTreeMap<JointId, Option<String>> = BTreeMap::new();
    for instance in instances {
        let before = assembly_in(&changing.project, assembly)?.clone();
        changing.apply(Command::ExchangePart { assembly, instance: *instance, part })?;
        let old = before.instances.iter().find(|one| one.id == *instance).map(|one| one.member);
        let old = old.and_then(|old| shape_of(&model.built, old).ok());
        let CarriedOver { joints, lost } = carry_over(&before, *instance, old, &model.built_part(part)?.topology);
        for joint in joints {
            let its_fate = fate.entry(joint.id).or_default();
            let is_new = its_fate.is_none() && !before.joints.contains(&joint);
            // Its other side can name a step that was deleted.
            if is_new && changing.apply(Command::EditJoint { assembly, joint }).is_err() {
                *its_fate = Some("it was broken before".to_owned());
            }
        }
        fate.extend(lost.into_iter().map(|(joint, reason)| (joint, Some(reason))));
    }

    let after = assembly_in(&changing.project, assembly)?.clone();
    let stands = state_of(&changing.project, &after, &model.built).placements;
    let stood = model.built.assemblies.get(&assembly).map(|state| state.placements.clone()).unwrap_or_default();
    // What a lost joint held would otherwise go back to where it was before it had that joint.
    for (instance, placement) in displaced(&stood, &stands) {
        let grounded = after.instances.iter().any(|one| one.id == instance && one.grounded);
        changing.apply(Command::PlaceInstance { assembly, instance, placement, grounded })?;
    }

    let mut exchange = Exchange { commands: changing.commands, kept: Vec::new(), lost: Vec::new() };
    for joint in after.joints.iter().map(|joint| joint.id) {
        match fate.remove(&joint) {
            Some(Some(reason)) => exchange.lost.push(LostJoint { joint, reason }),
            Some(None) => exchange.kept.push(joint),
            None => {}
        }
    }
    Ok(exchange)
}

struct Changing {
    project: Project,
    commands: Vec<Command>,
}

impl Changing {
    fn apply(&mut self, command: Command) -> Result<(), DocError> {
        self.project = apply(&self.project, &command)?;
        self.commands.push(command);
        Ok(())
    }
}

pub(crate) struct Repeat {
    pub commands: Vec<Command>,
    pub made: Vec<InstanceId>,
    pub taken: Vec<InstanceId>,
}

pub(crate) fn repeat(model: &Model, assembly: AssemblyId, repetition: &Repetition) -> Result<Repeat, SessionError> {
    let document = model.assembly(assembly)?;
    let first = instance_in(document, repetition.instance)?;
    let joint = joint_to_repeat(document, repetition)?;
    let is_child = joint.child.instance == first.id;
    let (own, other) = if is_child { (&joint.child, &joint.parent) } else { (&joint.parent, &joint.child) };
    let places = places(model, document, other, repetition)?;
    if places.is_empty() {
        let nothing = "no other place is like this one: round, with the same radius and direction, at the same level";
        return Err(refused(nothing));
    }
    let limit = MAX_PATTERN_COUNT as usize;
    if places.len() > limit {
        return Err(DocError::LimitReached { what: "instances that are added at once", limit }.into());
    }

    let stand = model.built.assemblies.get(&assembly).map(|state| &state.placements);
    let stand = stand.ok_or_else(|| not_found("assembly", assembly))?;
    let sorted = sort_places(document, stand, (first, joint), &places, &|member| shape_of(&model.built, member));
    let Places { free, taken } = sorted.map_err(refused)?;
    if free.is_empty() {
        return Err(refused("there is one at every such place already").with_details(json!({ "taken": taken })));
    }

    let mut names: Vec<String> = document.instances.iter().map(|instance| instance.name.clone()).collect();
    let mut repeat = Repeat { commands: Vec::new(), made: Vec::new(), taken };
    for (place, placement) in free {
        let id = InstanceId::new();
        let name = match without_number(&first.name) {
            "" => String::new(),
            label => next_name(label, names.iter().map(String::as_str)),
        };
        names.push(name.clone());
        let instance = Instance { id, name, member: first.member, grounded: false, placement };
        let held = JointFrame { instance: id, at: own.at.clone() };
        let (parent, child) = if is_child { (place, held) } else { (held, place) };
        let joint = Joint { id: JointId::new(), name: String::new(), parent, child, ..joint.clone() };
        repeat.commands.push(Command::AddInstance { assembly, instance });
        repeat.commands.push(Command::AddJoint { assembly, joint });
        repeat.made.push(id);
    }
    Ok(repeat)
}

fn joint_to_repeat<'a>(assembly: &'a Assembly, repetition: &Repetition) -> Result<&'a Joint, SessionError> {
    let instance = repetition.instance;
    let is_its_own = |joint: &&Joint| joint.parent.instance == instance || joint.child.instance == instance;
    let own: Vec<&Joint> = assembly.joints.iter().filter(is_its_own).collect();
    if let Some(wanted) = repetition.joint {
        return own.into_iter().find(|joint| joint.id == wanted).ok_or_else(|| not_found("joint", wanted));
    }
    // The one that puts it in its place, rather than those by which it holds others.
    let holding: Vec<&Joint> = own.iter().filter(|joint| joint.child.instance == instance).copied().collect();
    match (&holding[..], &own[..]) {
        ([only], _) | ([], [only]) => Ok(only),
        (_, []) => Err(refused("no joint holds it yet, so nothing tells where else it could be")),
        (_, several) => {
            let ids: Vec<JointId> = several.iter().map(|joint| joint.id).collect();
            Err(refused("it has several joints; say which one is to be repeated")
                .with_details(json!({ "joints": ids })))
        }
    }
}

/// Where the repetition wants to put more, seen from what holds the first one at `held`.
fn places(
    model: &Model,
    assembly: &Assembly,
    held: &JointFrame,
    repetition: &Repetition,
) -> Result<Vec<JointFrame>, SessionError> {
    let holder = instance_in(assembly, held.instance)?.member;
    let at = |shape| FrameRef::Shape { shape };
    let is_given = repetition.places.is_some();
    let on_the_same: Vec<FrameRef> = match (&repetition.places, &held.at) {
        (Some(places), _) => places.iter().cloned().map(at).collect(),
        (None, FrameRef::Shape { shape }) => {
            match shape_of(&model.built, holder).and_then(|topology| equal_places(shape, topology)) {
                Ok(places) => places.into_iter().map(at).collect(),
                Err(_) if repetition.on_every_copy => Vec::new(),
                Err(reason) => return Err(refused(format!("no other place is like this one: {reason}"))),
            }
        }
        (None, FrameRef::Origin) => Vec::new(),
    };
    let on_the_others: Vec<FrameRef> =
        iter::once(&held.at).filter(|_| !is_given).chain(&on_the_same).cloned().collect();
    let others = assembly.instances.iter().filter(|instance| instance.member == holder && instance.id != held.instance);
    let others = others.filter(|_| repetition.on_every_copy);
    let on = |instance, places: &[FrameRef]| {
        places.iter().map(|at| JointFrame { instance, at: at.clone() }).collect::<Vec<_>>()
    };
    let mut places = on(held.instance, &on_the_same);
    places.extend(others.flat_map(|other| on(other.id, &on_the_others)));
    Ok(places)
}

fn assembly_in(project: &Project, assembly: AssemblyId) -> Result<&Assembly, SessionError> {
    project.assembly(assembly).ok_or_else(|| not_found("assembly", assembly))
}

fn instance_in(assembly: &Assembly, instance: InstanceId) -> Result<&Instance, SessionError> {
    assembly.instances.iter().find(|one| one.id == instance).ok_or_else(|| not_found("instance", instance))
}

fn refused(reason: impl Into<String>) -> SessionError {
    SessionError::new(ErrorCode::InvalidArgs, reason)
}
