//! Lanes and track assignment (section 8.1 step 5).
//!
//! Every track constraint is folded into one *wanted track* per node, and then one packing pass
//! turns those wants into whole, non-overlapping tracks. Keeping the two apart is what stops the
//! rules interfering with each other: a rule says where a node would like to be, and exactly one
//! piece of code decides where it actually goes.

use crate::layer::Ranked;
use quad_geom::{AxisExtent, Ranks, Tracks};
use quad_model::{
    Conflict, ConflictKind, Document, GroupId, Member, NodeId, Reason, SideChoice,
};
use indexmap::IndexMap;

/// The document with a track and a track span for every node.
#[derive(Clone, Debug)]
pub struct Placed {
    pub ranked: Ranked,
    /// The first track of each node, indexed by `NodeId`.
    pub track: Vec<i32>,
    /// How many tracks each node's footprint takes: the size class its kind settled on, widened
    /// where `covers` reaches further. This is the one place a node's width is stated, so what
    /// packing reserved and what a backend draws cannot differ.
    pub track_span: Vec<i32>,
    /// The statement that fixed a node's track, where one did.
    pub why: Vec<Option<Reason>>,
    /// The first track of each lane, indexed by `LaneId`.
    pub lane_first_track: Vec<i32>,
    /// The tracks each lane was given: as many as its own members need (section 4.4).
    pub lane_widths: Vec<i32>,
    pub extent: AxisExtent,
}

impl Placed {
    pub fn document(&self) -> &Document {
        self.ranked.document()
    }
}

/// What a constraint asks for, before anything decides whether it can have it.
#[derive(Clone)]
struct Want {
    track: i32,
    reason: Option<Reason>,
}

/// One thing packed on a rank.
///
/// Section 5.4 places a group as one unit with its members contiguous, so a group is packed as
/// one item and its members are packed inside the tracks it took. Nothing outside a group can
/// then land in the middle of it, because those tracks are taken before anything else is placed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Item {
    Node(NodeId),
    Group(GroupId),
}

/// A rule that reads tracks: it asks where a node would like to be, having seen where the last
/// pack put the ones it names.
type ReadsTracks = fn(&mut Placer) -> Result<(), Conflict>;

pub fn place(ranked: Ranked) -> Result<Placed, Conflict> {
    let count = ranked.document().nodes.len();
    let span: Vec<i32> =
        (0..count).map(|i| ranked.sized.span_of(ranked.document().nodes[i].kind)).collect();
    let mut state = Placer {
        want: vec![None; count],
        track: vec![0; count],
        track_span: span.clone(),
        span,
        why: vec![None; count],
        group_width: vec![0; ranked.document().groups.len()],
        group_track: vec![None; ranked.document().groups.len()],
        group_ranks: vec![None; ranked.document().groups.len()],
        ranked,
    };

    state.measure_groups();
    let mut lane_widths = state.lay_out_lanes();
    let lanes = lane_widths.len();
    let mut lane_first_track = starts(&lane_widths);

    // A lane is as wide as its own members need, and a band holds them (section 4.4). Where one
    // does not fit, that lane grows and the ones after it move over. Each round widens at least
    // one lane by at least a track, so this cannot run away.
    for _ in 0..=lanes {
        state.settle(&lane_first_track, &lane_widths)?;
        let needed = state.tracks_each_lane_needs(&lane_first_track, &lane_widths);
        if needed == lane_widths {
            break;
        }
        lane_widths = needed;
        lane_first_track = starts(&lane_widths);
    }

    state.centre_bands(&lane_first_track, &lane_widths);
    state.check_same_line_holds()?;
    state.check_apart_holds()?;
    state.check_lanes_hold(&lane_first_track, &lane_widths)?;

    let extent = state.extent(&lane_first_track, &lane_widths);
    Ok(Placed {
        track: state.track,
        track_span: state.track_span,
        why: state.why,
        lane_first_track,
        lane_widths,
        extent,
        ranked: state.ranked,
    })
}

/// Where each band starts, given how wide each one is.
fn starts(widths: &[i32]) -> Vec<i32> {
    widths
        .iter()
        .scan(0, |first, width| {
            let start = *first;
            *first += width;
            Some(start)
        })
        .collect()
}

struct Placer {
    ranked: Ranked,
    /// The size class each node's kind settled on, which is the width it falls back to when no
    /// `covers` widens it.
    span: Vec<i32>,
    want: Vec<Option<Want>>,
    track: Vec<i32>,
    track_span: Vec<i32>,
    why: Vec<Option<Reason>>,
    /// How many tracks each group needs, which one it starts on once a pack has decided, and the
    /// ranks it reaches across.
    group_width: Vec<i32>,
    group_track: Vec<Option<i32>>,
    group_ranks: Vec<Option<(i32, i32)>>,
}

impl Placer {
    fn document(&self) -> &Document {
        self.ranked.document()
    }

    /// Runs every rule, in the order their answers depend on one another, and settles the
    /// extents once they are all in.
    ///
    /// Rules that read only the source go first. The two that read tracks follow, each after a
    /// pack has given the nodes they name a real track to be measured against, and in the order
    /// they depend on one another: `between` takes the centre of an extent that `apart` sets, so
    /// it reads that extent after `apart` has had it.
    fn settle(&mut self, lane_first_track: &[i32], widths: &[i32]) -> Result<(), Conflict> {
        self.forget_wants();
        self.want_from_lanes(lane_first_track);
        self.want_from_sides(lane_first_track, widths);
        self.want_from_subtrees();
        self.tie_and_pack();

        let reading_tracks: [ReadsTracks; 2] =
            [Placer::want_from_apart, Placer::want_from_between];
        for rule in reading_tracks {
            rule(self)?;
            self.tie_and_pack();
        }
        self.apply_covers()
    }

    /// Ties every `sameline` back onto one track, then packs.
    ///
    /// A node another rule has just moved may also be named by an `sameline`, and moving one
    /// member of those without the rest would break the very thing they promise.
    fn tie_and_pack(&mut self) {
        self.want_from_same_line();
        self.pack();
    }

    /// Clears what the last round asked for, so widening the lanes starts from the source again
    /// rather than from tracks the narrower bands produced.
    fn forget_wants(&mut self) {
        self.want.iter_mut().for_each(|w| *w = None);
        self.track.iter_mut().for_each(|t| *t = 0);
        self.track_span.clone_from(&self.span);
        self.why.iter_mut().for_each(|w| *w = None);
    }

    /// Centres what each band holds in the room the band was given.
    ///
    /// Every lane is as wide as the widest one needed (I9), so a lane with less in it has room to
    /// spare, and its contents against one edge read as a mistake rather than as space. The whole
    /// band moves together — everything whose tracks fall in it, whether a lane named it or not —
    /// so every gap and every along inside the band comes through unchanged. That is the global
    /// freedom section 4.5 allows rather than a nudge on any one node.
    fn centre_bands(&mut self, lane_first_track: &[i32], widths: &[i32]) {
        for (band, (&start, &width)) in lane_first_track.iter().zip(widths).enumerate() {
            let holds = |track: i32| {
                track >= start && (band + 1 == widths.len() || track < start + width)
            };
            let held: Vec<NodeId> = self
                .document()
                .node_ids()
                .filter(|id| holds(self.track[id.index()]))
                .collect();
            let first = held.iter().map(|id| self.track[id.index()]).min();
            let last = held.iter().map(|id| self.track[id.index()] + self.width_of(*id)).max();
            let (Some(first), Some(last)) = (first, last) else { continue };
            let shift = (width - (last - first)) / 2 - (first - start);
            for id in held {
                self.track[id.index()] += shift;
            }
        }
    }

    /// How many tracks a node's footprint takes, `covers` included.
    fn width_of(&self, node: NodeId) -> i32 {
        self.track_span[node.index()]
    }

    /// Refuses an `apart` whose distance did not survive packing.
    ///
    /// The statement names an exact number of tracks, so a diagram where something else took the
    /// track it wanted is two statements that cannot both hold rather than a picture that is
    /// quietly a track out.
    fn check_apart_holds(&self) -> Result<(), Conflict> {
        for rule in &self.document().constraints.tracks.apart {
            let (first, second, tracks) = &rule.value;
            let (Some(anchor), Some(mover)) = (self.first_node_of(*first), self.first_node_of(*second))
            else {
                continue;
            };
            let apart = self.track[mover.index()] - self.track[anchor.index()];
            if apart != *tracks {
                return Err(Conflict::new(
                    ConflictKind::ApartCannotHold {
                        first: self.document().node(anchor).name.clone(),
                        second: self.document().node(mover).name.clone(),
                        tracks: *tracks,
                    },
                    rule.span,
                    self.document().node(mover).span,
                ));
            }
        }
        Ok(())
    }

    /// Refuses an `sameline` whose members did not all end on one track.
    ///
    /// Both statements promise a track shared by everything they name, so two members that could
    /// not take it is two statements that cannot both hold rather than a picture where the
    /// promise quietly did not apply.
    fn check_same_line_holds(&self) -> Result<(), Conflict> {
        let tracks = &self.document().constraints.tracks;
        let rules = tracks.same_line.iter().map(|rule| ("sameline", rule));
        for (statement, rule) in rules {
            let Some(first) = rule.value.first() else { continue };
            let track = self.track[first.index()];
            let Some(stray) = rule.value.iter().find(|n| self.track[n.index()] != track) else {
                continue;
            };
            return Err(Conflict::new(
                ConflictKind::ColumnCannotHold {
                    statement,
                    first: self.document().node(*first).name.clone(),
                    second: self.document().node(*stray).name.clone(),
                },
                rule.span,
                self.document().node(*stray).span,
            ));
        }
        Ok(())
    }

    /// Refuses a diagram where a node cannot both sit where a statement puts it and stay in its
    /// lane.
    ///
    /// Widening every lane answers a band that is merely too narrow. It cannot answer two
    /// statements that disagree — an `sameline` across two lanes pins one track for nodes two bands
    /// apart — and section 4.5 says the compiler refuses rather than drawing the wrong actor
    /// owning a step.
    fn check_lanes_hold(&self, lane_first_track: &[i32], widths: &[i32]) -> Result<(), Conflict> {
        for id in self.document().node_ids() {
            let Some(lane) = self.document().node(id).lane else { continue };
            let Some(&first) = lane_first_track.get(lane.index()) else { continue };
            let end = self.track[id.index()] + self.width_of(id);
            if self.track[id.index()] < first || end > first + widths[lane.index()] {
                let node = self.document().node(id);
                let lane = self.document().lane(lane);
                return Err(Conflict::new(
                    ConflictKind::LaneCannotHold {
                        node: node.name.clone(),
                        lane: lane.name.clone(),
                    },
                    self.why[id.index()].as_ref().map_or(node.span, |reason| reason.span),
                    lane.span,
                ));
            }
        }
        Ok(())
    }

    /// How many tracks each lane turned out to need, measured from where its band starts.
    ///
    /// Never less than it already has: a band that grew to hold something keeps the room, so the
    /// rounds settle rather than circling.
    fn tracks_each_lane_needs(&self, lane_first_track: &[i32], widths: &[i32]) -> Vec<i32> {
        let mut needed = widths.to_vec();
        for id in self.document().node_ids() {
            let Some(lane) = self.document().node(id).lane else { continue };
            let Some(first) = lane_first_track.get(lane.index()) else { continue };
            let end = self.track[id.index()] + self.width_of(id) - first;
            let room = &mut needed[lane.index()];
            *room = (*room).max(end);
        }
        // Lanes partition the cross axis, so nothing may sit past the last band either. A node
        // belonging to no lane still belongs to whichever band its tracks fall in, and the last
        // band reaches the edge of the diagram.
        let banded: i32 = lane_first_track.first().copied().unwrap_or(0) + needed.iter().sum::<i32>();
        let over = (self.used_tracks() - banded).max(0);
        if let Some(last) = needed.last_mut() {
            *last += over;
        }
        needed
    }

    fn used_tracks(&self) -> i32 {
        self.document()
            .node_ids()
            .map(|id| self.track[id.index()] + self.width_of(id))
            .max()
            .unwrap_or(0)
    }

    fn ask(&mut self, node: NodeId, track: i32, reason: Option<Reason>) {
        let slot = &mut self.want[node.index()];
        // The later, more specific statement wins, and a bare lane request never overrides one.
        if slot.is_none() || reason.is_some() {
            *slot = Some(Want { track: track.max(0), reason });
        }
    }

    /// Gives every lane the tracks its own members need (section 4.4).
    ///
    /// One width for all of them was the rule until it was tried: a lane holding a group of three
    /// forced three empty tracks on every lane beside it, and half the page was band with nothing
    /// in it. A lane is not a size class — two lanes are two actors rather than two boxes of one
    /// kind — so there is no comparison to protect by making them equal.
    fn lay_out_lanes(&mut self) -> Vec<i32> {
        let document = self.document();
        document
            .lanes
            .iter()
            .map(|lane| {
                lane.members
                    .iter()
                    .map(|member| match member {
                        Member::Node(id) => self.span[id.index()],
                        Member::Group(id) => self.group_width[id.index()],
                    })
                    .max()
                    .unwrap_or(1)
                    .max(1)
            })
            .collect()
    }

    fn want_from_lanes(&mut self, lane_first_track: &[i32]) {
        if lane_first_track.is_empty() {
            return;
        }
        for id in self.document().node_ids().collect::<Vec<_>>() {
            if let Some(lane) = self.document().node(id).lane {
                self.ask(id, lane_first_track[lane.index()], None);
            }
        }
    }

    /// Puts the members of every `sameline` on one track. Where those nodes form a path, I5 then
    /// holds the edges between them to a single straight segment each.
    fn want_from_same_line(&mut self) {
        let tracks = &self.document().constraints.tracks;
        let rules: Vec<(Vec<NodeId>, Reason)> = tracks
            .same_line
            .iter()
            .map(|r| (r.value.clone(), Reason { statement: "sameline", span: r.span }))
            .collect();
        for (members, reason) in rules {
            let shared = members
                .iter()
                .map(|n| self.want[n.index()].as_ref().map_or(0, |w| w.track))
                .max()
                .unwrap_or(0);
            for node in members {
                self.ask(node, shared, Some(reason.clone()));
            }
        }
    }

    /// `side` puts a node on one side of the first `sameline`, which is the line it is measured
    /// against.
    fn want_from_sides(&mut self, lane_first_track: &[i32], widths: &[i32]) {
        let rules: Vec<(NodeId, SideChoice, Reason)> = self
            .document()
            .constraints
            .tracks
            .sides
            .iter()
            .map(|r| (r.value.0, r.value.1, Reason { statement: "side", span: r.span }))
            .collect();
        let aligned_track = self
            .document()
            .constraints
            .tracks
            .same_line
            .first()
            .and_then(|s| s.value.first().map(|n| self.want[n.index()].as_ref().map_or(0, |w| w.track)))
            .unwrap_or(0);
        for (node, choice, reason) in rules {
            let wanted = match choice {
                SideChoice::Left => aligned_track - self.span[node.index()],
                SideChoice::Right => aligned_track + 1,
            };
            let clamped = match self.document().node(node).lane {
                Some(lane) if !lane_first_track.is_empty() => {
                    let first = lane_first_track[lane.index()];
                    wanted.clamp(first, first + widths[lane.index()] - 1)
                }
                _ => wanted,
            };
            self.ask(node, clamped, Some(reason));
        }
    }

    /// `between` puts a node on the track at the centre of the nodes it names, exactly or not
    /// at all: the author asked for a specific track, so a gutter is a conflict rather than a
    /// tie to break (section 5.4).
    fn want_from_between(&mut self) -> Result<(), Conflict> {
        let rules: Vec<_> = self.document().constraints.tracks.between.clone();
        for rule in rules {
            let (subject, members) = &rule.value;
            let Some(first) = members.iter().map(|n| self.track[n.index()]).min() else {
                continue;
            };
            let last = members
                .iter()
                .map(|n| self.track[n.index()] + self.span[n.index()].max(1))
                .max()
                .unwrap_or(first);
            let extent = last - first;
            if extent % 2 == 0 {
                // An even number of tracks has its centre in a gutter, and `between` names an
                // exact track, so this is a conflict rather than a tie to break.
                return Err(Conflict::new(
                    ConflictKind::BetweenCentreFallsInAGutter {
                        subject: self.document().node(*subject).name.clone(),
                    },
                    rule.span,
                    rule.span,
                ));
            }
            let centre = first + (extent - 1) / 2;
            self.ask(*subject, centre, Some(Reason { statement: "between", span: rule.span }));
        }
        Ok(())
    }

    /// `apart` fixes the distance between two things, in whole tracks.
    fn want_from_apart(&mut self) -> Result<(), Conflict> {
        let rules: Vec<_> = self.document().constraints.tracks.apart.clone();
        for rule in rules {
            let (first, second, tracks) = &rule.value;
            let anchor = self.first_node_of(*first);
            let mover = self.first_node_of(*second);
            let (Some(anchor), Some(mover)) = (anchor, mover) else { continue };
            let wanted = self.track[anchor.index()] + tracks;
            if wanted < 0 {
                return Err(Conflict::new(
                    ConflictKind::ApartCannotHold {
                        first: self.document().node(anchor).name.clone(),
                        second: self.document().node(mover).name.clone(),
                        tracks: *tracks,
                    },
                    rule.span,
                    rule.span,
                ));
            }
            self.ask(mover, wanted, Some(Reason { statement: "apart", span: rule.span }));
        }
        Ok(())
    }

    fn first_node_of(&self, member: Member) -> Option<NodeId> {
        match member {
            Member::Node(id) => Some(id),
            Member::Group(id) => self.document().group_nodes(id).first().copied(),
        }
    }

    /// Gives every subtree a block of tracks of its own (section 8.1 step 5).
    ///
    /// Widths are accumulated bottom-up and the blocks handed out top-down, so two branches
    /// never crowd one another: a branch that needs three tracks gets three, and the branch
    /// beside it starts after them. Packing each rank on its own instead is what squeezes a
    /// diagram — a node lands beside its neighbour's subtree with no room for an edge to leave
    /// between them, however much space the page has.
    ///
    /// A parent sits at the centre of its own block, which is the centring rule: where the block
    /// is an even number of tracks the centre falls in a gutter, and the node takes the track
    /// toward its first successor in source order.
    fn want_from_subtrees(&mut self) {
        let successors = self.successors();
        let mut width = vec![0i32; self.document().nodes.len()];
        let mut claimed = vec![false; self.document().nodes.len()];

        // A node belongs to the first parent that reaches it in source order, so a node two
        // branches share is counted once and the second branch does not reserve it twice.
        let roots: Vec<NodeId> = self.roots(&successors, &mut claimed);
        for root in &roots {
            self.measure_subtree(*root, &successors, &mut width, &mut claimed);
        }

        let mut claimed_again = vec![false; self.document().nodes.len()];
        let mut next_block = 0;
        for root in roots {
            if claimed_again[root.index()] {
                continue;
            }
            self.hand_out_block(root, next_block, &successors, &width, &mut claimed_again);
            next_block += width[root.index()];
        }
    }

    /// Each node's successors, in source order, each counted under one parent only.
    fn successors(&self) -> IndexMap<NodeId, Vec<NodeId>> {
        let mut out: IndexMap<NodeId, Vec<NodeId>> = IndexMap::new();
        let mut taken = vec![false; self.document().nodes.len()];
        for id in self.document().edge_ids() {
            let edge = self.document().edge(id);
            let (quad_model::Endpoint::Node(from), quad_model::Endpoint::Node(to)) =
                (edge.from, edge.to)
            else {
                continue;
            };
            let later = self.ranked.rank[to.index()] > self.ranked.rank[from.index()];
            if from == to || !later || taken[to.index()] {
                continue;
            }
            taken[to.index()] = true;
            out.entry(from).or_default().push(to);
        }
        // `order` names the left-to-right order of one parent's successors, and the blocks are
        // handed out in that order, so this is where it applies.
        for rule in &self.document().constraints.order.orders {
            let (parent, wanted) = &rule.value;
            if let Some(children) = out.get_mut(parent) {
                children.sort_by_key(|child| {
                    wanted.iter().position(|id| id == child).unwrap_or(usize::MAX)
                });
            }
        }
        out
    }

    /// The nodes nothing claims as a successor, in source order.
    fn roots(&self, successors: &IndexMap<NodeId, Vec<NodeId>>, claimed: &mut [bool]) -> Vec<NodeId> {
        let mut is_successor = vec![false; self.document().nodes.len()];
        for children in successors.values() {
            for child in children {
                is_successor[child.index()] = true;
            }
        }
        claimed.iter_mut().for_each(|seen| *seen = false);
        self.document().node_ids().filter(|id| !is_successor[id.index()]).collect()
    }

    /// How many tracks a subtree needs: its own width, or its children's put together.
    fn measure_subtree(
        &self,
        node: NodeId,
        successors: &IndexMap<NodeId, Vec<NodeId>>,
        width: &mut [i32],
        seen: &mut [bool],
    ) -> i32 {
        if seen[node.index()] {
            return 0;
        }
        seen[node.index()] = true;
        let mine = self.span[node.index()].max(1);
        let children: i32 = successors
            .get(&node)
            .map(|children| {
                children
                    .iter()
                    .map(|child| self.measure_subtree(*child, successors, width, seen))
                    .sum()
            })
            .unwrap_or(0);
        width[node.index()] = mine.max(children);
        width[node.index()]
    }

    /// Places a subtree in the block starting at `first`, and its children in blocks of theirs.
    fn hand_out_block(
        &mut self,
        node: NodeId,
        first: i32,
        successors: &IndexMap<NodeId, Vec<NodeId>>,
        width: &[i32],
        seen: &mut [bool],
    ) {
        if seen[node.index()] {
            return;
        }
        seen[node.index()] = true;

        // The node sits at the centre of its own block. Where the room either side of it is an
        // odd number of tracks the centre falls in a gutter, and it takes the track toward its
        // first successor, which is the side the block was filled from.
        let block = width[node.index()].max(1);
        let mine = self.span[node.index()].max(1);
        self.ask(node, first + (block - mine) / 2, None);

        let mut next = first;
        if let Some(children) = successors.get(&node) {
            for child in children {
                self.hand_out_block(*child, next, successors, width, seen);
                next += width[child.index()].max(1);
            }
        }
    }

    /// Turns wants into whole, non-overlapping tracks, one rank at a time.
    ///
    /// Nodes are taken in wanted-track order with source order breaking ties, so the result is a
    /// pure function of the source and I7 holds. A group is one item rather than several, which
    /// is what keeps its members contiguous.
    fn pack(&mut self) {
        self.group_track = vec![None; self.document().groups.len()];
        for rank in 0..self.ranked.ranks.get() {
            let mut taken = Vec::new();
            self.pack_within(Ranks(rank), None, None, &mut taken);
        }
    }

    /// Works out how many tracks each group needs and which ranks it reaches across.
    ///
    /// Both follow from the spans and the ranks, and packing changes neither, so this runs once.
    /// It runs before the lanes are sized because a lane holding a group has to be as wide as
    /// that group turns out to be — measured the way `pack` will measure it, not by counting its
    /// members, which would give a chain of three the width of three.
    fn measure_groups(&mut self) {
        self.group_ranks = self
            .group_ids()
            .into_iter()
            .map(|group| {
                let ranks = self
                    .document()
                    .group_nodes(group)
                    .into_iter()
                    .map(|node| self.ranked.rank[node.index()].get());
                ranks.clone().min().zip(ranks.max())
            })
            .collect();
        self.group_width = vec![0; self.document().groups.len()];
        for id in self.group_ids() {
            self.measure_group(id);
        }
    }

    fn group_ids(&self) -> Vec<GroupId> {
        (0..self.document().groups.len() as u32).map(GroupId).collect()
    }

    /// The groups directly inside `inside` whose region reaches across this rank.
    fn groups_reaching(&self, rank: Ranks, inside: Option<GroupId>) -> Vec<GroupId> {
        self.group_ids()
            .into_iter()
            .filter(|group| self.document().group(*group).parent == inside)
            .filter(|group| {
                self.group_ranks[group.index()]
                    .is_some_and(|(first, last)| first <= rank.get() && rank.get() <= last)
            })
            .collect()
    }

    /// Places everything on one rank that sits directly inside `inside`.
    fn pack_within(
        &mut self,
        rank: Ranks,
        inside: Option<GroupId>,
        bounds: Option<(i32, i32)>,
        taken: &mut Vec<(i32, i32)>,
    ) {
        let items = self.items_on(rank, inside);

        // A group's region is a rectangle over every rank it reaches across, so it holds its
        // tracks on the ranks between its members as well as the ones they sit on, before
        // anything else here is placed. Without that a node on a rank the group merely spans
        // lands in the middle of it.
        for group in self.groups_reaching(rank, inside) {
            if let Some(at) = self.group_track[group.index()] {
                taken.push((at, at + self.group_width[group.index()]));
            }
        }
        taken.sort_unstable();

        // A track a statement asked for is claimed first, in track order, so the items that
        // asked for nothing fill in around them rather than pushing them aside.
        let mut claimed: Vec<Item> =
            items.iter().copied().filter(|item| self.wanted(*item).reason.is_some()).collect();
        claimed.sort_by_key(|item| (self.wanted(*item).track, self.first_node_in(*item).index()));
        let rest: Vec<Item> =
            items.iter().copied().filter(|item| self.wanted(*item).reason.is_none()).collect();

        for item in claimed.into_iter().chain(rest) {
            self.place_item(rank, item, bounds, taken);
        }
    }

    fn place_item(
        &mut self,
        rank: Ranks,
        item: Item,
        bounds: Option<(i32, i32)>,
        taken: &mut Vec<(i32, i32)>,
    ) {
        match item {
            Item::Node(node) => {
                let want = self.wanted(item);
                let width = self.span[node.index()].max(1);
                let at = Self::free_at(taken, want.track, width, bounds);
                self.why[node.index()] = want.reason;
                self.track[node.index()] = at;
                taken.push((at, at + width));
                taken.sort_unstable();
            }
            Item::Group(group) => {
                let width = self.group_width[group.index()];
                let at = match self.group_track[group.index()] {
                    Some(at) => at,
                    None => {
                        let want = self.wanted(item);
                        let at = Self::free_at(taken, want.track, width, bounds);
                        self.group_track[group.index()] = Some(at);
                        taken.push((at, at + width));
                        taken.sort_unstable();
                        at
                    }
                };
                let mut inside = Vec::new();
                self.pack_within(rank, Some(group), Some((at, at + width)), &mut inside);
            }
        }
    }

    /// What an item asks for: a node's own want, or the leftmost its members asked for.
    fn wanted(&self, item: Item) -> Want {
        match item {
            Item::Node(node) => {
                self.want[node.index()].clone().unwrap_or(Want { track: 0, reason: None })
            }
            Item::Group(group) => {
                let members = self.document().group_nodes(group);
                let track = members
                    .iter()
                    .filter_map(|node| self.want[node.index()].as_ref().map(|w| w.track))
                    .min()
                    .unwrap_or(0);
                let reason = members
                    .iter()
                    .find_map(|node| self.want[node.index()].as_ref().and_then(|w| w.reason.clone()));
                Want { track, reason }
            }
        }
    }

    /// The item's first node in source order, which breaks ties between two that want one track.
    fn first_node_in(&self, item: Item) -> NodeId {
        match item {
            Item::Node(node) => node,
            Item::Group(group) => {
                self.document().group_nodes(group).first().copied().unwrap_or(NodeId(0))
            }
        }
    }

    /// The items on one rank that sit directly inside `inside`, in the order the rank reads.
    ///
    /// A group whose own flow runs across the diagram's puts its members on one rank, so the
    /// order they read in is the order along that flow rather than source order.
    fn items_on(&self, rank: Ranks, inside: Option<GroupId>) -> Vec<Item> {
        let mut out: Vec<Item> = Vec::new();
        for node in self.ordered_on_rank(rank) {
            if let Some(item) = self.item_under(node, inside) {
                if !out.contains(&item) {
                    out.push(item);
                }
            }
        }
        out.sort_by_key(|item| self.ranked.across_in_group[self.first_node_in(*item).index()]);
        out
    }

    /// What a node counts as when packing the tracks directly inside `inside`: itself, or the
    /// outermost group between the two. `None` where the node is not inside `inside` at all.
    fn item_under(&self, node: NodeId, inside: Option<GroupId>) -> Option<Item> {
        let nesting = self.document().groups_of(node);
        match inside {
            None => Some(nesting.last().map_or(Item::Node(node), |&outer| Item::Group(outer))),
            Some(inside) => match nesting.iter().position(|&id| id == inside)? {
                0 => Some(Item::Node(node)),
                at => Some(Item::Group(nesting[at - 1])),
            },
        }
    }

    /// How many tracks a group needs: on the rank where it holds the most, the room its items
    /// take side by side.
    fn measure_group(&mut self, group: GroupId) -> i32 {
        if self.group_width[group.index()] > 0 {
            return self.group_width[group.index()];
        }
        let mut widest = 1;
        for rank in 0..self.ranked.ranks.get() {
            let mut needed = 0;
            for item in self.items_on(Ranks(rank), Some(group)) {
                needed += match item {
                    Item::Node(node) => self.span[node.index()].max(1),
                    Item::Group(inner) => self.measure_group(inner),
                };
            }
            widest = widest.max(needed);
        }
        self.group_width[group.index()] = widest;
        widest
    }

    /// The first free track of `width` at or after `from`, inside `bounds` where there are any.
    ///
    /// A member cannot leave the group it belongs to, so a want pointing outside the group's
    /// tracks is pulled back to the nearest one inside them.
    fn free_at(
        taken: &[(i32, i32)],
        from: i32,
        width: i32,
        bounds: Option<(i32, i32)>,
    ) -> i32 {
        let Some((low, high)) = bounds else {
            return Self::first_free(taken, from.max(0), width);
        };
        let last = (high - width).max(low);
        Self::first_free(taken, from.clamp(low, last), width).min(last)
    }

    /// The first track at or after `from` where a footprint of `width` fits without overlapping.
    fn first_free(taken: &[(i32, i32)], from: i32, width: i32) -> i32 {
        let width = width.max(1);
        let mut at = from.max(0);
        loop {
            match taken.iter().find(|(start, end)| at < *end && start < &(at + width)) {
                Some((_, end)) => at = *end,
                None => return at,
            }
        }
    }

    /// The nodes of one rank in the order they should be read across the flow: source order,
    /// unless an `order` statement overrode it for a parent's successors.
    fn ordered_on_rank(&self, rank: Ranks) -> Vec<NodeId> {
        let mut nodes = self.ranked.on_rank(rank);
        for rule in &self.document().constraints.order.orders {
            let (_, wanted) = &rule.value;
            let mut positions: Vec<usize> = nodes
                .iter()
                .enumerate()
                .filter(|(_, id)| wanted.contains(id))
                .map(|(at, _)| at)
                .collect();
            positions.sort_unstable();
            let in_wanted_order: Vec<NodeId> =
                wanted.iter().copied().filter(|id| nodes.contains(id)).collect();
            for (at, node) in positions.into_iter().zip(in_wanted_order) {
                nodes[at] = node;
            }
        }
        nodes
    }

    /// `covers` widens a node across every track the nodes it names occupy (section 5.4).
    fn apply_covers(&mut self) -> Result<(), Conflict> {
        let rules: Vec<_> = self.document().constraints.extents.covers.clone();
        for rule in rules {
            let (subject, members) = &rule.value;
            let Some(first) = members.iter().map(|n| self.track[n.index()]).min() else { continue };
            let last = members
                .iter()
                .map(|n| self.track[n.index()] + self.width_of(*n))
                .max()
                .unwrap_or(first);
            if last <= first {
                return Err(Conflict::new(
                    ConflictKind::CoveredNodesNotReachable {
                        subject: self.document().node(*subject).name.clone(),
                    },
                    rule.span,
                    rule.span,
                ));
            }
            self.track[subject.index()] = first;
            self.track_span[subject.index()] = (last - first).max(self.span[subject.index()]);
            self.why[subject.index()] = Some(Reason { statement: "covers", span: rule.span });
        }
        Ok(())
    }

    /// How many tracks the diagram occupies.
    ///
    /// Lanes partition the whole cross axis, so where a diagram has them the extent is the bands
    /// rather than the nodes: the last lane is as wide as the first even when nothing fills it.
    fn extent(&self, lane_first_track: &[i32], widths: &[i32]) -> AxisExtent {
        let banded = lane_first_track.last().zip(widths.last()).map_or(0, |(a, b)| a + b);
        let tracks = self.used_tracks().max(banded);
        AxisExtent { ranks: self.ranked.ranks, tracks: Tracks(tracks) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{layer, measure};
    use quad_model::resolve;
    use quad_syntax::parse;
    use quad_theme::{FixedMetrics, Theme};

    fn placed(source: &str) -> Placed {
        let document = resolve(&parse(source).expect("parses")).expect("resolves").document;
        let sized = measure(document, &Theme::default(), &FixedMetrics::new()).expect("sizes");
        place(layer(sized).expect("layers")).expect("places")
    }

    fn track_of(placed: &Placed, name: &str) -> i32 {
        let id = placed
            .document()
            .node_ids()
            .find(|id| placed.document().node(*id).name == name)
            .expect("the node exists");
        placed.track[id.index()]
    }

    fn span_of(placed: &Placed, name: &str) -> i32 {
        let id = placed
            .document()
            .node_ids()
            .find(|id| placed.document().node(*id).name == name)
            .expect("the node exists");
        placed.track_span[id.index()]
    }

    #[test]
    fn a_chain_stacks_on_one_track() {
        let placed = placed("a -> b -> c");
        assert_eq!(track_of(&placed, "a"), track_of(&placed, "b"));
        assert_eq!(track_of(&placed, "b"), track_of(&placed, "c"));
    }

    #[test]
    fn siblings_take_neighbouring_tracks_in_source_order() {
        let placed = placed("box a\nbox b\nbox c\na -> b\na -> c");
        assert!(track_of(&placed, "b") < track_of(&placed, "c"));
    }

    #[test]
    fn nothing_on_a_rank_overlaps() {
        let placed = placed("box a\nbox b\nbox c\na -> b\na -> c");
        assert_ne!(track_of(&placed, "b"), track_of(&placed, "c"));
    }

    #[test]
    fn a_column_puts_unconnected_nodes_on_one_track() {
        let placed = placed(
            r#"
box receive
box transform
box audit
box metrics
receive -> transform
receive -> audit
transform -> metrics
sameline audit metrics
"#,
        );
        assert_eq!(track_of(&placed, "audit"), track_of(&placed, "metrics"));
    }

    #[test]
    fn two_disjoint_alignments_each_hold_a_track() {
        let placed = placed(
            r#"
box ingest
box pa
box ea
box pb
box eb
ingest -> pa -> ea
ingest -> pb -> eb
sameline pa ea
sameline pb eb
"#,
        );
        assert_eq!(track_of(&placed, "pa"), track_of(&placed, "ea"));
        assert_eq!(track_of(&placed, "pb"), track_of(&placed, "eb"));
        assert_ne!(track_of(&placed, "pa"), track_of(&placed, "pb"));
    }

    #[test]
    fn between_puts_a_node_at_the_centre_of_what_it_names() {
        let placed = placed(
            r#"
box ingest
box near
box far
ingest -> near
ingest -> far
apart near far: 2 tracks
between near far: ingest
"#,
        );
        let (l, r) = (track_of(&placed, "near"), track_of(&placed, "far"));
        assert_eq!(track_of(&placed, "ingest"), (l + r) / 2);
    }

    #[test]
    fn apart_moves_a_whole_alignment_rather_than_one_member_of_it() {
        let placed = placed(
            r#"
box pa
box ea
box pb
box eb
pa -> ea
pb -> eb
sameline pa ea
sameline pb eb
apart pa pb: 2 tracks
"#,
        );
        assert_eq!(track_of(&placed, "pb"), track_of(&placed, "eb"), "the alignment still holds");
        assert_eq!(track_of(&placed, "pb") - track_of(&placed, "pa"), 2);
    }

    #[test]
    fn apart_holds_the_distance_it_was_given() {
        let placed = placed("box a\nbox b\nbox p\np -> a\np -> b\napart a b: 2 tracks");
        assert_eq!(track_of(&placed, "b") - track_of(&placed, "a"), 2);
    }

    #[test]
    fn covers_spans_every_track_its_members_occupy() {
        let placed = placed(
            r#"
diagram "Fan out" { flow right }
box broker
box wa
box wb
box wc
broker -> wa
broker -> wb
broker -> wc
covers broker: wa wb wc
"#,
        );
        assert_eq!(span_of(&placed, "broker"), 3, "one track per worker");
        assert_eq!(track_of(&placed, "broker"), track_of(&placed, "wa"));
    }

    #[test]
    fn every_lane_takes_its_own_tracks_and_no_node_leaves_its_band() {
        let placed = placed(
            r#"
box place
box validate
box authorize
place -> validate -> authorize
lane customer "Customer" { place }
lane system "System" { validate }
lane bank "Bank" { authorize }
"#,
        );
        assert_eq!(placed.lane_first_track, [0, 1, 2]);
        assert_eq!(placed.lane_widths, [1, 1, 1]);
        assert_eq!(track_of(&placed, "place"), 0);
        assert_eq!(track_of(&placed, "validate"), 1);
        assert_eq!(track_of(&placed, "authorize"), 2);
    }

    #[test]
    fn a_wide_lane_member_widens_its_own_lane_and_leaves_the_rest_alone() {
        let placed = placed(
            r#"
box one
box a
box b
box c
one -> a
one -> b
one -> c
lane first "First" { one }
lane second "Second" { wide }
group wide "Wide" { a b c }
"#,
        );
        assert_eq!(placed.lane_widths, [1, 3], "each lane takes the tracks its own members need");
    }

    #[test]
    fn a_lane_is_only_as_wide_as_its_group_turns_out_to_be() {
        // The group is a chain, so it takes one track however many members it holds. Counting
        // the members instead gave the band a track it never used.
        let placed = placed(
            r#"
box a
box x
box y
x -> y
a -> pair
lane one "One" { a }
lane two "Two" { pair }
group pair "Pair" { x y }
"#,
        );
        assert_eq!(placed.lane_widths, [1, 1]);
    }

    #[test]
    fn order_overrides_source_order_within_a_rank() {
        let natural = placed("box p\nbox a\nbox b\np -> a\np -> b");
        let overridden = placed("box p\nbox a\nbox b\np -> a\np -> b\norder p: b a");
        assert!(track_of(&natural, "a") < track_of(&natural, "b"));
        assert!(track_of(&overridden, "b") < track_of(&overridden, "a"));
    }

    #[test]
    fn a_parent_centres_over_an_odd_extent_of_successors() {
        let placed = placed("box p\nbox a\nbox b\nbox c\np -> a\np -> b\np -> c");
        assert_eq!(track_of(&placed, "p"), track_of(&placed, "b"), "the middle of three");
    }

    #[test]
    fn a_group_keeps_its_members_on_neighbouring_tracks() {
        // `b` is written between them and belongs to no group, so without this it lands between
        // the two members and the region drawn round them encloses it.
        let placed = placed(
            r#"
box p
box a
box b
box c
p -> a
p -> b
p -> c
group pair "Pair" { a c }
"#,
        );
        let (a, c) = (track_of(&placed, "a"), track_of(&placed, "c"));
        assert_eq!((a - c).abs(), 1, "the two members are neighbours");
        let b = track_of(&placed, "b");
        assert!(b < a.min(c) || b > a.max(c), "and the outsider is not between them");
    }

    #[test]
    fn a_group_holds_its_members_together_on_every_rank_it_spans() {
        let placed = placed(
            r#"
box p
box a
box b
box x
box y
p -> a
p -> b
a -> x
b -> y
group pair "Pair" { a x }
"#,
        );
        assert_eq!(track_of(&placed, "a"), track_of(&placed, "x"));
        assert_ne!(track_of(&placed, "b"), track_of(&placed, "a"));
        assert_ne!(track_of(&placed, "y"), track_of(&placed, "x"));
    }

    #[test]
    fn a_nested_group_takes_its_tracks_inside_the_one_around_it() {
        let placed = placed(
            r#"
box a
box b
box c
box loner
a -> b
group inner "Inner" { a b }
group outer "Outer" { inner c }
"#,
        );
        let inside: Vec<i32> = ["a", "b", "c"].iter().map(|n| track_of(&placed, n)).collect();
        let (first, last) = (
            inside.iter().copied().min().expect("members"),
            inside.iter().copied().max().expect("members"),
        );
        let outsider = track_of(&placed, "loner");
        assert!(outsider < first || outsider > last, "nothing outside falls within");
    }

    #[test]
    fn a_column_that_pulls_a_node_out_of_its_lane_is_refused() {
        // Widening every lane answers a band that is merely too narrow; it cannot answer two
        // statements that disagree, so section 4.5 refuses rather than drawing the wrong actor
        // owning a step.
        let source = r#"
box a
box b
a -> b
lane one "One" { a }
lane two "Two" { b }
sameline a b
"#;
        let document = resolve(&parse(source).expect("parses")).expect("resolves").document;
        let sized = measure(document, &Theme::default(), &FixedMetrics::new()).expect("sizes");
        let error = place(layer(sized).expect("layers")).expect_err("cannot both hold");
        assert!(matches!(error.kind, ConflictKind::LaneCannotHold { .. }));
        assert_ne!(error.first, error.second);
    }

    #[test]
    fn placing_the_same_source_twice_gives_the_same_tracks() {
        let source = "box a\nbox b\nbox c\na -> b\na -> c\nsameline a c";
        assert_eq!(placed(source).track, placed(source).track);
    }
}
