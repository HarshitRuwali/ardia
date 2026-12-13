use super::*;

pub fn drop_index(slots: &[Slot], from: usize, dx: f32) -> usize {
    let Some(moving) = slots.get(from) else {
        return 0;
    };
    let left = moving.left + dx;
    let right = left + moving.width;
    slots
        .iter()
        .enumerate()
        .filter(|(i, slot)| {
            let centre = slot.left + slot.width / 2.0;
            if *i < from {
                centre < left
            } else {
                *i > from && centre < right
            }
        })
        .count()
}

#[derive(Clone, Debug, PartialEq)]
pub struct DropLane {
    pub root: GroupId,
    pub members: Vec<TabId>,
    pub anchor: TabId,
    pub before_group: Option<TabId>,
    pub after_group: Option<TabId>,
    pub late: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StripDrop {
    Onto {
        before: TabId,
        group: Option<GroupId>,
    },
    Beside {
        before: Option<TabId>,
    },
}

pub fn drop_lane(state: &BrowserState, window: &str, target: &TabId) -> Option<DropLane> {
    let groups = &state.groups;
    let inner = ardia_state::groups::innermost_group_of(groups, target.as_str())?;
    let root = ardia_state::groups::root(groups, inner.as_str())?;
    let order = &state.window(window)?.tab_ids;
    let root_set: HashSet<&TabId> = groups
        .get(root.as_str())
        .map(|g| g.tab_ids.iter().collect())
        .unwrap_or_default();
    let mut members: Vec<TabId> = Vec::with_capacity(root_set.len());
    let mut last: Option<usize> = None;
    for (i, t) in order.iter().enumerate() {
        if root_set.contains(t) {
            members.push(t.clone());
            last = Some(i);
        }
    }
    let folder = groups
        .values()
        .find(|g| g.parent_id.as_ref() == Some(&root) && g.tab_ids.contains(target));
    let anchor = folder
        .and_then(|f| {
            let folder_set: HashSet<&TabId> = f.tab_ids.iter().collect();
            order.iter().find(|t| folder_set.contains(t)).cloned()
        })
        .unwrap_or_else(|| target.clone());
    let at = members.iter().position(|t| t == target).unwrap_or(0);
    Some(DropLane {
        late: at * 2 >= members.len(),
        before_group: members.first().cloned(),
        after_group: last.and_then(|last| order.get(last + 1).cloned()),
        root,
        members,
        anchor,
    })
}

pub fn strip_drop(lane: Option<&DropLane>, dragged: &TabId, target: &TabId) -> StripDrop {
    match lane {
        None => StripDrop::Onto {
            before: target.clone(),
            group: None,
        },
        Some(lane) if lane.members.contains(dragged) => StripDrop::Onto {
            before: lane.anchor.clone(),
            group: Some(lane.root.clone()),
        },
        Some(lane) => StripDrop::Beside {
            before: if lane.late {
                lane.after_group.clone()
            } else {
                lane.before_group.clone()
            },
        },
    }
}
