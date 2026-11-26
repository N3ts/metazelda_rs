// Standard Library
use std::cell::Cell;
use std::collections::{HashMap, HashSet};

// Godot Libraries
use godot::prelude::Vector2i;

// Crate Module
use super::*;
use crate::dungeon::implementations::MZDungeon;
use crate::generators::constraints::CountConstraints;

// Shared settings
const TEST_SEED: u64 = 5;
const STANDARD_ROOM_COUNT: usize = 30;
const STANDARD_KEY_COUNT: usize = 3;
const NO_SWITCHES: usize = 0;
const EXTRA_EDGE_PROBABILITY: f64 = 0.2;
const FAILURE_ROOM_COUNT: usize = 12;
const NO_KEYS: usize = 0;
const NO_EXTRA_EDGES: f64 = 0.0;
const ATTEMPT_LIMIT: i32 = 3;
const FIRST_HELPER_ROOM_ID: usize = 10;
const NORMALIZED_MAXIMUM: f64 = 0.99;
const INTENSITY_TOLERANCE: f64 = 1e-12;
const MINIMUM_JITTER_FACTOR: f64 = 0.95;
const MAXIMUM_JITTER_FACTOR: f64 = 1.05;

/// Creates a fixed-seed generator with standard test constraints and diagnostics disabled.
fn make_generator() -> MZDungeonGenerator<MZDungeon, CountConstraints> {
    MZDungeonGenerator::<MZDungeon, CountConstraints>::new(
        TEST_SEED,
        Box::new(CountConstraints::new(
            STANDARD_ROOM_COUNT,
            STANDARD_KEY_COUNT,
            NO_SWITCHES,
            EXTRA_EDGE_PROBABILITY,
        )),
        false,
        false,
        false,
    )
}

/// Creates a generator holding an empty dungeon without running generation.
fn with_output() -> MZDungeonGenerator<MZDungeon, CountConstraints> {
    let mut generator = make_generator();
    generator.dungeon = Some(Rc::new(RefCell::new(MZDungeon::new())));

    generator
}

/// Verifies that a new generator reports missing output for both retrieval operations.
#[test]
fn new_generator_has_no_dungeon() {
    let mut generator = make_generator();

    assert!(matches!(
        generator.get_dungeon(),
        Err(DungeonGeneratorError::MZ(
            MZGeneratorError::NoDungeonAvailable
        ))
    ));
    assert!(matches!(
        generator.consume_dungeon(),
        Err(DungeonGeneratorError::MZ(
            MZGeneratorError::NoDungeonAvailable
        ))
    ));
}

/// Verifies that repeated retrieval shares one dungeon rather than copying it.
#[test]
fn get_dungeon_shares_the_same_instance() {
    let generator = with_output();
    let first = generator
        .get_dungeon()
        .expect("Stored dungeon was not available!");
    let second = generator
        .get_dungeon()
        .expect("Stored dungeon was not available!");

    assert!(Rc::ptr_eq(&first, &second));
}

/// Verifies that successful consumption removes the stored dungeon.
#[test]
fn consume_dungeon_transfers_ownership() {
    let mut generator = with_output();
    generator
        .consume_dungeon()
        .expect("Failed to take ownership of the stored dungeon!");

    assert!(matches!(
        generator.get_dungeon(),
        Err(DungeonGeneratorError::MZ(
            MZGeneratorError::NoDungeonAvailable
        ))
    ));
    assert!(matches!(
        generator.consume_dungeon(),
        Err(DungeonGeneratorError::MZ(
            MZGeneratorError::NoDungeonAvailable
        ))
    ));
}

/// Verifies that failed consumption preserves output until every external strong reference is dropped.
#[test]
fn consume_dungeon_preserves_output_until_all_shared_references_are_dropped() {
    let mut generator = with_output();
    let first = generator
        .get_dungeon()
        .expect("Stored dungeon was not available!");
    let second = Rc::clone(&first);

    assert!(matches!(
        generator.consume_dungeon(),
        Err(DungeonGeneratorError::ConsumationFailed)
    ));
    assert!(Rc::ptr_eq(
        &first,
        &generator
            .get_dungeon()
            .expect("Stored dungeon was not available!")
    ));

    drop(first);

    assert!(matches!(
        generator.consume_dungeon(),
        Err(DungeonGeneratorError::ConsumationFailed)
    ));

    drop(second);
    generator
        .consume_dungeon()
        .expect("Failed to take ownership of the stored dungeon!");

    assert!(generator.get_dungeon().is_err());
}

/// Verifies that real generation makes the requested room count available through both retrieval methods.
#[test]
fn successful_generation_provides_output() {
    let mut generator = make_generator();

    generator
        .generate()
        .expect("Failed to generate the dungeon with the fixed test seed!");

    assert_eq!(
        generator
            .get_dungeon()
            .expect("Stored dungeon was not available!")
            .borrow()
            .room_count(),
        STANDARD_ROOM_COUNT
    );
    assert_eq!(
        generator
            .consume_dungeon()
            .expect("Failed to take ownership of the stored dungeon!")
            .room_count(),
        STANDARD_ROOM_COUNT
    );
}

/// Verifies that regeneration replaces stored output while earlier shared references remain usable.
#[test]
fn generation_replaces_previous_output() {
    let mut generator = make_generator();

    generator
        .generate()
        .expect("Failed to generate the test dungeon!");

    let previous = generator
        .get_dungeon()
        .expect("Stored dungeon was not available!");

    generator
        .generate()
        .expect("Failed to generate the test dungeon!");

    let current = generator
        .get_dungeon()
        .expect("Stored dungeon was not available!");

    assert!(!Rc::ptr_eq(&previous, &current));
    assert_eq!(previous.borrow().room_count(), STANDARD_ROOM_COUNT);
    assert_eq!(current.borrow().room_count(), STANDARD_ROOM_COUNT);
}

/// Verifies attempt and final failure-report counts for negative, zero, and positive limits.
#[test]
fn generation_respects_attempt_limit() {
    let test_values = [(-1, 1), (0, 1), (1, 1), (3, 3)];

    for (limit, expected) in test_values {
        let mut generator = make_generator();
        generator.set_max_retries(limit);

        let attempts = Cell::new(0);
        let reports = Cell::new(0);
        let result = generator.generate_with_attempt(
            |_| {
                attempts.set(attempts.get() + 1);
                Err(MZGeneratorError::NoDungeonAvailable)
            },
            |_, _| reports.set(reports.get() + 1),
        );

        assert!(matches!(
            result,
            Err(DungeonGeneratorError::MZ(
                MZGeneratorError::NoDungeonAvailable
            ))
        ));
        assert_eq!(
            attempts.get(),
            expected,
            "Unexpected attempt count!\nAttempt limit: {limit}"
        );
        assert_eq!(
            reports.get(),
            1,
            "Unexpected failure report count!\nAttempt limit: {limit}"
        );
    }
}

/// Verifies that the attempt loop stops immediately on success without reporting exhaustion.
#[test]
fn generation_stops_after_success() {
    for successful_attempt in 1..=ATTEMPT_LIMIT {
        let mut generator = make_generator();
        generator.set_max_retries(ATTEMPT_LIMIT);

        let mut attempts = 0;
        generator
            .generate_with_attempt(
                |_| {
                    attempts += 1;
                    if attempts == successful_attempt {
                        Ok(())
                    } else {
                        Err(MZGeneratorError::NoDungeonAvailable)
                    }
                },
                |_, _| panic!("Reported attempt exhaustion after successful generation!"),
            )
            .unwrap();

        assert_eq!(attempts, successful_attempt);
    }
}

/// Checks graph and generation-tree structure independently of access rules.
fn assert_dungeon_invariants(
    dungeon: &MZDungeon,
    room_count: usize,
    key_count: usize,
    generate_goal: bool,
) {
    // Compare both the enumerated rooms and the reported count with the request.
    let rooms: Vec<_> = dungeon.get_rooms_strong().cloned().collect();
    assert_eq!(rooms.len(), room_count);
    assert_eq!(dungeon.room_count(), room_count);

    // Index rooms by ID for relationship checks. Duplicate IDs collapse into
    // one map entry, so the map must retain the full room count.
    let rooms_by_id: HashMap<_, _> = rooms.iter().map(|r| (r.borrow().get_id(), r)).collect();
    assert_eq!(
        rooms_by_id.len(),
        room_count,
        "Duplicate room IDs found in the dungeon!"
    );

    // Require one entrance and boss, and a goal only when configured.
    let expected_room_types = [
        (Room::is_start as fn(&Room) -> bool, 1),
        (Room::is_boss, 1),
        (Room::is_goal, usize::from(generate_goal)),
    ];
    for (room_type, expected) in expected_room_types {
        assert_eq!(
            rooms.iter().filter(|r| room_type(&r.borrow())).count(),
            expected
        );
    }

    // Nonnegative symbols identify keys. Comparing the sorted list with the
    // expected progression detects missing, duplicate, and unexpected keys.
    let mut keys: Vec<_> = rooms
        .iter()
        .filter_map(|r| r.borrow().get_item())
        .map(|s| s.get_value())
        .filter(|&value| value >= 0)
        .collect();

    keys.sort_unstable();
    assert_eq!(keys, (0..key_count as i32).collect::<Vec<_>>());

    // Record hierarchy and traversal relationships separately for later checks.
    let entrance = dungeon.find_start().expect("Entrance room was not found!");
    let entrance_id = entrance.borrow().get_id();
    let mut parents = HashMap::new();
    let mut child_links = HashMap::new();
    let mut adjacency = HashMap::new();

    for room in &rooms {
        let id = room.borrow().get_id();
        let parent = room.borrow_mut().get_parent();
        let parent_id = parent.as_ref().map(|p| p.borrow().get_id());

        // Parent references must point to the stored room instance, not merely
        // to another room carrying the same ID.
        if let Some(p) = &parent {
            let stored = rooms_by_id
                .get(&p.borrow().get_id())
                .expect("Parent room was not found in the dungeon!");
            assert!(
                Rc::ptr_eq(p, stored),
                "Parent reference does not point to the stored dungeon room!"
            );
        }
        parents.insert(id, parent_id);

        let room = room.borrow();
        let mut children = HashSet::new();

        // Reject duplicate children and references to rooms outside the dungeon.
        for child in room.children() {
            let child_id = child.borrow().get_id();
            assert!(
                children.insert(child_id),
                "Duplicate child reference found!\nParent room ID: {id}"
            );
            assert!(Rc::ptr_eq(
                child,
                rooms_by_id
                    .get(&child_id)
                    .expect("Child room was not found in the dungeon!")
            ));
        }
        child_links.insert(id, children);

        // Each outgoing connection must target a different, existing room and
        // have a reverse connection with the same traversal requirement.
        let mut targets = HashSet::new();
        for edge in room.get_edges() {
            let target_id = edge.get_target_room_id();
            assert_ne!(target_id, id, "Room has an edge to itself!\nRoom ID: {id}");
            assert!(
                targets.insert(target_id),
                "Duplicate outgoing edge found!\nRoom ID: {id}, Target room ID: {target_id}"
            );

            let target = rooms_by_id
                .get(&target_id)
                .expect("Edge target room was not found in the dungeon!");
            let reverse = target
                .borrow()
                .get_edge(id)
                .expect("Missing back edge in the dungeon!");
            assert_eq!(
                edge.get_symbol().map(|s| s.get_value()),
                reverse.get_symbol().map(|s| s.get_value()),
                "Forward and back edge requirements do not match!"
            );
        }
        adjacency.insert(id, targets);
    }
    // The entrance is the only root; all other rooms must have a parent.
    assert_eq!(parents[&entrance_id], None, "Entrance room has a parent!");

    for (&id, parent) in &parents {
        // Check both directions of each parent-child relationship.
        if id != entrance_id {
            let parent = parent.expect("Room other than the entrance has no parent!");
            assert!(
                child_links[&parent].contains(&id),
                "Parent room is missing a child reference!\nChild room ID: {id}"
            );
        }
        for child in &child_links[&id] {
            assert_eq!(
                parents[child],
                Some(id),
                "Child room does not refer back to its parent!"
            );
        }

        // Follow each parent chain to detect cycles and ensure that every room
        // belongs to the tree rooted at the entrance.
        let mut ancestors = HashSet::new();
        let mut current = id;

        while let Some(parent) = parents[&current] {
            assert!(
                ancestors.insert(current),
                "Cycle found in the generation tree!"
            );
            current = parent;
        }
        assert_eq!(
            current, entrance_id,
            "Parent chain does not lead to the entrance!"
        );
    }

    // Traverse the connection graph independently of the generation tree.
    // Ignore locks and switch requirements here: this checks structural
    // connectivity, while progression_is_solvable checks playable routes.
    let mut reached = HashSet::new();
    let mut pending = vec![entrance_id];

    while let Some(id) = pending.pop() {
        if reached.insert(id) {
            pending.extend(adjacency[&id].iter().copied());
        }
    }
    assert_eq!(
        reached.len(),
        room_count,
        "Found rooms unreachable from the entrance when ignoring access requirements!"
    );
}

/// Checks structural invariants and progression solvability across fixed seeds and configurations.
#[test]
fn generated_dungeons_satisfy_structural_invariants() {
    let seeds = [TEST_SEED, 42, 1312];

    for seed in seeds {
        let configurations = [
            (12, 0, 0, 0.0, false),
            (30, 3, 0, 0.2, true),
            (30, 3, 0, 1.0, false),
            (40, 3, 1, 0.2, true),
        ];

        for (rooms, keys, switches, extra_edges, goal) in configurations {
            let context = format!(
                "Seed: {seed}, Rooms: {rooms}, Keys: {keys}, Switches: {switches}, Extra edge probability: {extra_edges}, Generate goal: {goal}"
            );
            let mut generator = MZDungeonGenerator::<MZDungeon, CountConstraints>::new(
                seed,
                Box::new(CountConstraints::new(rooms, keys, switches, extra_edges)),
                false,
                false,
                false,
            );

            generator.set_generate_goal(goal);
            generator
                .generate_with_attempt(MZDungeonGenerator::try_generate, |_, error| {
                    panic!("Dungeon generation used up all attempts!\n{context}\n{error}")
                })
                .unwrap();

            let dungeon = generator
                .consume_dungeon()
                .expect("Failed to take ownership of the stored dungeon!");
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                assert_dungeon_invariants(&dungeon, rooms, keys, goal);
                assert!(
                    progression_is_solvable(&dungeon),
                    "Dungeon progression is not solvable!\n{context}"
                );
            }));
            assert!(
                result.is_ok(),
                "Dungeon invariant check failed!\n{context}\nSee the preceding assertion for details."
            );
        }
    }
}

/// Explores player states independently of the generator's condition helpers.
/// Keys persist after collection; the switch starts off and can only be toggled
/// in a switch room. Both edge requirements and destination preconditions apply.
/// Completion requires collecting every key on one route, visiting the boss, and
/// reaching the optional goal. Key pickup order may vary; traversal requirements
/// still enforce the required key levels.
fn progression_is_solvable(dungeon: &MZDungeon) -> bool {
    // Locate the required entrance and boss, plus the optional goal.
    let Some(entrance) = dungeon.find_start() else {
        return false;
    };
    let entrance_id = entrance.borrow().get_id();
    let boss_id = dungeon.find_boss().map(|r| r.borrow().get_id());
    let goal_id = dungeon.find_goal().map(|r| r.borrow().get_id());
    let Some(boss_id) = boss_id else { return false };
    // Require collection of every key present in the dungeon before success.
    let expected_keys: HashSet<_> = dungeon
        .get_rooms_strong()
        .filter_map(|r| r.borrow().get_item())
        .map(|s| s.get_value())
        .filter(|&v| v >= 0)
        .collect();

    // Search depth-first from the entrance with no keys and the switch off.
    // Each state stores the room ID, collected keys, switch position, and
    // whether this route has already visited the boss.
    let mut pending = vec![(entrance_id, Vec::<i32>::new(), false, false)];
    let mut visited = HashSet::new();
    while let Some((id, mut keys, switch_on, mut boss_visited)) = pending.pop() {
        let room = dungeon
            .get_room(id)
            .expect("Progression target room was not found!");
        let room = room.borrow();
        let condition = room.get_precond();

        // Reject entry unless all earlier progression keys and the required
        // switch position are satisfied. Check before collecting the room's key
        // so that a key cannot grant access to its own locked room.
        if !(0..condition.get_key_level()).all(|key| keys.contains(&key))
            || !match condition.get_switch_state() {
                SwitchState::Either => true,
                SwitchState::Off => !switch_on,
                SwitchState::On => switch_on,
            }
        {
            continue;
        }

        // Keep collected keys for the rest of this route. Sorting gives the
        // same inventory a consistent representation regardless of pickup order.
        if let Some(item) = room.get_item() {
            let value = item.get_value();

            if value >= 0 && !keys.contains(&value) {
                keys.push(value);
                keys.sort_unstable();
            }
        }

        // Skip only identical player states, allowing rooms to be revisited
        // with new keys, a different switch position, or after visiting the boss.
        boss_visited |= id == boss_id;
        if !visited.insert((id, keys.clone(), switch_on, boss_visited)) {
            continue;
        }

        // A single route must collect all keys and visit the boss, then reach
        // the goal if one exists. Without a goal, it may finish in any room.
        if boss_visited
            && goal_id.is_none_or(|goal| id == goal)
            && expected_keys.iter().all(|key| keys.contains(key))
        {
            return true;
        }

        // A toggle changes the current state without re-entering the room.
        // Check outgoing transitions for both available switch positions.
        let switch_positions = [false, true];

        for next_switch_on in switch_positions {
            if next_switch_on != switch_on && !room.is_switch() {
                continue;
            }

            for edge in room.get_edges() {
                // Evaluate edge requirements directly rather than using the
                // generator's condition-comparison helpers. Unknown markers
                // are not treated as valid traversal requirements.
                let allowed = match edge.get_symbol().map(|s| s.get_value()) {
                    None => true,
                    Some(SWITCH_ON) => next_switch_on,
                    Some(SWITCH_OFF) => !next_switch_on,
                    Some(key) if key >= 0 => (0..=key).all(|k| keys.contains(&k)),
                    Some(_) => false,
                };

                if allowed {
                    // Queue the destination with this route's inventory and
                    // switch position; its room conditions are checked on entry.
                    pending.push((
                        edge.get_target_room_id(),
                        keys.clone(),
                        next_switch_on,
                        boss_visited,
                    ));
                }
            }
        }
    }

    // Every reachable player state was exhausted without completing progression.
    false
}

/// Builds small, explicit layouts for checking the solver itself.
fn progression_fixture(items: &[Option<i32>], edges: &[(usize, usize, Option<i32>)]) -> MZDungeon {
    let mut dungeon = MZDungeon::new();

    for (id, item) in items.iter().enumerate() {
        dungeon.add_room(Rc::new(RefCell::new(Room::new_from_coords(
            id,
            Vector2i::new(id as i32, 0),
            None,
            item.map(Symbol::new),
            Condition::new(),
        ))));
    }

    for &(source, target, requirement) in edges {
        let a = dungeon
            .get_room(source)
            .expect("Fixture source room was not found!");
        let b = dungeon
            .get_room(target)
            .expect("Fixture target room was not found!");
        dungeon.link_conditionally(&a, &b, &requirement.map(Symbol::new));
    }

    dungeon
}

/// Checks that the solver accepts accessible key progression and rejects a key locked behind itself.
#[test]
fn progression_solver_checks_key_order_and_self_locked_keys() {
    let dungeon = progression_fixture(
        &[Some(START), Some(0), Some(BOSS), Some(GOAL)],
        &[(0, 1, None), (1, 2, Some(0)), (2, 3, None)],
    );
    assert!(
        progression_is_solvable(&dungeon),
        "Failed to solve valid key progression!"
    );

    dungeon
        .get_room(0)
        .unwrap()
        .borrow_mut()
        .set_edge(1, Some(Symbol::new(0)));
    assert!(
        !progression_is_solvable(&dungeon),
        "Accepted a key locked behind itself!"
    );
}

/// Checks switch revisits and rejects a layout whose switch requires itself to be on before access.
#[test]
fn progression_solver_requires_access_to_the_switch_and_revisits_rooms() {
    let dungeon = progression_fixture(
        &[
            Some(START),
            Some(SWITCH),
            None,
            Some(0),
            Some(BOSS),
            Some(GOAL),
        ],
        &[
            (0, 1, None),
            (0, 2, Some(SWITCH_ON)),
            (2, 3, None),
            (0, 4, Some(SWITCH_OFF)),
            (4, 5, Some(0)),
        ],
    );
    assert!(
        progression_is_solvable(&dungeon),
        "Failed to solve progression requiring a switch revisit!"
    );

    dungeon
        .get_room(0)
        .unwrap()
        .borrow_mut()
        .set_edge(1, Some(Symbol::new(SWITCH_ON)));
    assert!(
        !progression_is_solvable(&dungeon),
        "Accepted an inaccessible switch!"
    );
}

/// Checks that room preconditions can make an otherwise connected goal inaccessible.
#[test]
fn progression_solver_checks_room_conditions_and_goal_access() {
    let dungeon = progression_fixture(
        &[Some(START), Some(BOSS), Some(GOAL)],
        &[(0, 1, None), (1, 2, None)],
    );
    assert!(
        progression_is_solvable(&dungeon),
        "Failed to solve unrestricted progression!"
    );

    dungeon
        .get_room(2)
        .unwrap()
        .borrow_mut()
        .set_precond(Condition::new_from_symbol(Symbol::new(0)));
    assert!(
        !progression_is_solvable(&dungeon),
        "Accepted an inaccessible goal room!"
    );
}

/// Delegates layout rules while controlling acceptance and expansion failures.
struct FailureConstraints {
    inner: Box<dyn DungeonConstraints<MZDungeon>>,
    acceptance_calls: Rc<Cell<usize>>,
    rejections_remaining: Cell<usize>,
    block_expansion: bool,
}

impl FailureConstraints {
    /// Creates constraints that reject the specified number of completed layouts before accepting.
    fn new(rejections: usize) -> Self {
        Self {
            inner: Box::new(CountConstraints::new(
                FAILURE_ROOM_COUNT,
                NO_KEYS,
                NO_SWITCHES,
                NO_EXTRA_EDGES,
            )),
            acceptance_calls: Rc::new(Cell::new(0)),
            rejections_remaining: Cell::new(rejections),
            block_expansion: false,
        }
    }
}

impl DungeonConstraints<MZDungeon> for FailureConstraints {
    /// Returns the delegated room-count setting.
    fn get_max_rooms(&self) -> usize {
        self.inner.get_max_rooms()
    }

    /// Returns the delegated key-count setting.
    fn get_max_keys(&self) -> usize {
        self.inner.get_max_keys()
    }

    /// Returns the delegated switch-count setting.
    fn get_max_switches(&self) -> usize {
        self.inner.get_max_switches()
    }

    /// Returns the delegated entrance candidates.
    fn initial_rooms(&self) -> Vec<usize> {
        self.inner.initial_rooms()
    }

    /// Returns no candidates when expansion is blocked; otherwise delegates adjacency queries.
    fn get_adjacent_rooms(&mut self, id: usize, key_level: i32) -> Vec<(f64, usize)> {
        if self.block_expansion {
            Vec::new()
        } else {
            self.inner.get_adjacent_rooms(id, key_level)
        }
    }

    /// Returns the delegated probability for additional connections.
    fn edge_graphify_probability(&self, id: usize, next_id: usize) -> f64 {
        self.inner.edge_graphify_probability(id, next_id)
    }

    /// Returns the coordinates registered by the delegated constraints.
    fn get_coords(&self, id: usize) -> Vec<godot::prelude::Vector2i> {
        self.inner.get_coords(id)
    }

    /// Counts acceptance checks, rejecting layouts until the configured rejection count is exhausted.
    fn is_acceptable(&self, _: &Rc<RefCell<MZDungeon>>) -> bool {
        self.acceptance_calls.set(self.acceptance_calls.get() + 1);
        let remaining = self.rejections_remaining.get();
        if remaining == 0 {
            true
        } else {
            self.rejections_remaining.set(remaining - 1);
            false
        }
    }

    /// Delegates item-placement eligibility to the underlying constraints.
    fn room_can_fit_item(&self, id: usize, symbol: &Symbol) -> bool {
        self.inner.room_can_fit_item(id, symbol)
    }

    /// Copies the wrapped constraints and failure settings with an independent acceptance counter.
    fn from_self(&self) -> Box<dyn DungeonConstraints<MZDungeon>> {
        Box::new(Self {
            inner: self.inner.from_self(),
            acceptance_calls: Rc::new(Cell::new(0)),
            rejections_remaining: Cell::new(self.rejections_remaining.get()),
            block_expansion: self.block_expansion,
        })
    }

    /// Randomizes the wrapped constraints while preserving failure settings and resetting the counter.
    fn randomized_from_self(
        &self,
        rng: &mut Pcg64Mcg,
        base: usize,
    ) -> Box<dyn DungeonConstraints<MZDungeon>> {
        Box::new(Self {
            inner: self.inner.randomized_from_self(rng, base),
            acceptance_calls: Rc::new(Cell::new(0)),
            rejections_remaining: Cell::new(self.rejections_remaining.get()),
            block_expansion: self.block_expansion,
        })
    }
}

/// Creates a fixed-seed generator with controlled acceptance failures and diagnostics disabled.
fn failure_generator(rejections: usize) -> MZDungeonGenerator<MZDungeon, FailureConstraints> {
    MZDungeonGenerator::new(
        TEST_SEED,
        Box::new(FailureConstraints::new(rejections)),
        false,
        false,
        false,
    )
}

/// Verifies that acceptance rejection or missing goal candidates exhaust attempts while retaining output.
#[test]
fn rejected_or_unplaceable_layouts_exhaust_attempts_and_leave_accessible_output() {
    let seeds = [TEST_SEED, 42, 1312];

    for seed in seeds {
        let mut generator = failure_generator(usize::MAX);

        generator.rng = Pcg64Mcg::seed_from_u64(seed);
        generator.seed = seed;
        generator.set_max_retries(ATTEMPT_LIMIT);

        let attempts = Cell::new(0);
        let acceptance_failures = Cell::new(0);
        let goal_failures = Cell::new(0);
        let reports = Cell::new(0);

        // Classify every attempt, not just the final failure reported at exhaustion.
        let result = generator.generate_with_attempt(
            |generator| {
                attempts.set(attempts.get() + 1);
                let result = generator.try_generate();
                match &result {
                    Err(MZGeneratorError::AcceptabilityCheckFailed(
                        AcceptabilityCheckFailed::ConstraintCheckFailed(None),
                    )) => acceptance_failures.set(acceptance_failures.get() + 1),
                    // Depending on the seed and Conditions, the generator might fail handling
                    // the placement of certain rooms, therefore this error is to be expected, as
                    // that is the intended design
                    Err(MZGeneratorError::PlacingBossGoalRoomsFailed(
                        PlacingBossGoalRoomsFailed::NoPotentialGoalRoomFound,
                    )) => goal_failures.set(goal_failures.get() + 1),
                    Err(error) => panic!("Unexpected generation failure!\nSeed: {seed}\n{error}"),
                    Ok(()) => panic!("Generation accepted a layout despite unconditional rejection!\nSeed: {seed}"),
                }
                result
            },
            |_, error| {
                assert!(matches!(error,
                    MZGeneratorError::AcceptabilityCheckFailed(
                        AcceptabilityCheckFailed::ConstraintCheckFailed(None)
                    ) | MZGeneratorError::PlacingBossGoalRoomsFailed(
                        PlacingBossGoalRoomsFailed::NoPotentialGoalRoomFound
                    )
                ), "Unexpected final generation failure!\nSeed: {seed}\n{error}");
                reports.set(reports.get() + 1);
            },
        );

        assert!(
            matches!(
                result,
                Err(DungeonGeneratorError::MZ(
                    MZGeneratorError::NoDungeonAvailable
                ))
            ),
            "Unexpected result after attempt exhaustion!\nSeed: {seed}"
        );
        assert_eq!(
            attempts.get(),
            ATTEMPT_LIMIT as usize,
            "Unexpected attempt count!\nSeed: {seed}"
        );
        assert_eq!(
            acceptance_failures.get() + goal_failures.get(),
            attempts.get()
        );
        assert_eq!(
            generator.constraints.acceptance_calls.get(),
            acceptance_failures.get(),
            "Acceptance-check count does not match acceptance failures!\nSeed: {seed}"
        );
        assert_eq!(
            reports.get(),
            1,
            "Unexpected final failure report count!\nSeed: {seed}"
        );

        // Boss/goal placement may be incomplete. Availability does not imply an
        // accepted dungeon.
        assert_eq!(
            generator
                .get_dungeon()
                .expect("Stored dungeon was not available!")
                .borrow()
                .room_count(),
            FAILURE_ROOM_COUNT
        );
        assert_eq!(
            generator
                .consume_dungeon()
                .expect("Failed to take ownership of the stored dungeon!")
                .room_count(),
            FAILURE_ROOM_COUNT
        );
    }
}

/// Verifies that a rejected layout is followed by a successful accepted attempt.
#[test]
fn rejected_layout_is_retried_until_acceptance() {
    let mut generator = failure_generator(1);
    generator.set_max_retries(2);
    generator
        .generate_with_attempt(MZDungeonGenerator::try_generate, |_, error| {
            panic!("Failed to generate an accepted layout!\n{error}")
        })
        .unwrap();
    assert_eq!(generator.constraints.acceptance_calls.get(), 2);
    assert_eq!(
        generator
            .consume_dungeon()
            .expect("Failed to take ownership of the stored dungeon!")
            .room_count(),
        FAILURE_ROOM_COUNT
    );
}

/// Verifies that blocked expansion returns an error and leaves only the entrance as partial output.
#[test]
fn unavailable_expansion_returns_an_error_and_retains_partial_output() {
    let mut generator = failure_generator(0);
    generator.constraints.block_expansion = true;
    generator.set_max_retries(1);

    let result = generator.generate_with_attempt(MZDungeonGenerator::try_generate, |_, error| {
        assert!(
            matches!(
                error,
                MZGeneratorError::PlacingRoomsFailed(PlacingRoomsFailed::RoomsPerLockZero)
            ),
            "Unexpected expansion failure!\n{error}"
        )
    });
    assert!(matches!(
        result,
        Err(DungeonGeneratorError::MZ(
            MZGeneratorError::NoDungeonAvailable
        ))
    ));
    assert_eq!(generator.constraints.acceptance_calls.get(), 0);

    let partial = generator
        .get_dungeon()
        .expect("Stored dungeon was not available!");
    assert_eq!(partial.borrow().room_count(), 1);
    assert!(partial.borrow().find_start().is_some());
    assert!(partial.borrow().find_boss().is_none());
}

/// Verifies that failed regeneration stores partial output without changing the earlier shared dungeon.
#[test]
fn failed_generation_replaces_output_without_changing_previous_shared_dungeon() {
    let mut generator = failure_generator(0);
    generator
        .generate_with_attempt(MZDungeonGenerator::try_generate, |_, error| {
            panic!("Failed to generate the initial dungeon!\n{error}")
        })
        .unwrap();
    let previous = generator
        .get_dungeon()
        .expect("Stored dungeon was not available!");

    generator.constraints.block_expansion = true;
    generator.set_max_retries(1);
    assert!(generator
        .generate_with_attempt(MZDungeonGenerator::try_generate, |_, _| {})
        .is_err());

    let partial = generator
        .get_dungeon()
        .expect("Stored dungeon was not available!");
    assert!(!Rc::ptr_eq(&previous, &partial));
    assert_eq!(previous.borrow().room_count(), FAILURE_ROOM_COUNT);
    assert!(previous.borrow().find_boss().is_some());
    assert_eq!(partial.borrow().room_count(), 1);
    assert!(partial.borrow().find_boss().is_none());
}

/// Builds a room with neutral defaults for focused helper tests.
fn helper_room(id: usize) -> Rc<RefCell<Room>> {
    Rc::new(RefCell::new(Room::new_from_coords(
        id,
        godot::prelude::Vector2i::new(id as i32, 0),
        None,
        None,
        Condition::new(),
    )))
}

/// Connects the generation hierarchy without adding traversal edges.
fn attach_child(parent: &Rc<RefCell<Room>>, child: &Rc<RefCell<Room>>) {
    parent.borrow_mut().add_child(Rc::clone(child));
    child.borrow_mut().set_parent(Some(Rc::downgrade(parent)));
}

/// Checks lazy bucket allocation, copied bucket independence, and weak room ownership.
#[test]
fn key_level_mapping_grows_without_owning_rooms() {
    let mut levels = KeyLevelRoomMapping::new(3);
    assert_eq!(
        levels.key_count(),
        0,
        "Created level buckets before they were needed!"
    );

    let room = helper_room(7);
    levels.add_room(2, Rc::downgrade(&room));
    assert_eq!(levels.key_count(), 3);
    assert_eq!(levels.len_at(0), 0);
    assert_eq!(levels.len_at(2), 1);
    assert!(Rc::ptr_eq(
        &levels.get_rooms(2)[0].upgrade().unwrap(),
        &room
    ));

    let mut copied_bucket = levels.get_rooms(2);
    copied_bucket.clear();
    assert_eq!(
        levels.len_at(2),
        1,
        "Changing a copied bucket altered the mapping!"
    );

    drop(room);

    assert!(
        levels.get_rooms(2)[0].upgrade().is_none(),
        "Mapping retained ownership of a room!"
    );
}

/// Verifies that key placement prefers higher intensity while preserving existing items.
#[test]
fn key_placement_prefers_highest_intensity_eligible_room() {
    let mut generator = make_generator();
    let low = helper_room(FIRST_HELPER_ROOM_ID);
    let high = helper_room(FIRST_HELPER_ROOM_ID + 1);
    let occupied = helper_room(FIRST_HELPER_ROOM_ID + 2);

    low.borrow_mut().set_intensity(0.1);
    high.borrow_mut().set_intensity(0.5);
    occupied.borrow_mut().set_intensity(0.9);
    occupied.borrow_mut().set_item(Some(Symbol::new(START)));

    let mut levels = KeyLevelRoomMapping::new(2);
    let candidate_rooms = [&low, &high, &occupied];

    for room in candidate_rooms {
        levels.add_room(0, Rc::downgrade(room));
    }

    levels.resize_to_key_level(1);
    generator
        .place_keys(&mut levels)
        .expect("Failed to place keys in the test levels!");

    assert!(
        low.borrow().is_itemless(),
        "Placed a key in a lower-intensity room!"
    );
    assert_eq!(high.borrow().get_item().map(|s| s.get_value()), Some(0));
    assert!(
        occupied.borrow().is_start(),
        "Overwrote an existing room item!"
    );
}

/// Verifies that successive keys are placed in the levels preceding their requirements.
#[test]
fn key_placement_keeps_each_key_in_its_preceding_level() {
    let mut generator = make_generator();
    let first = helper_room(FIRST_HELPER_ROOM_ID);
    let second = helper_room(FIRST_HELPER_ROOM_ID + 1);
    let mut levels = KeyLevelRoomMapping::new(3);

    levels.add_room(0, Rc::downgrade(&first));
    levels.add_room(1, Rc::downgrade(&second));
    levels.resize_to_key_level(2);
    generator
        .place_keys(&mut levels)
        .expect("Failed to place keys in the test levels!");

    assert_eq!(first.borrow().get_item().map(|s| s.get_value()), Some(0));
    assert_eq!(second.borrow().get_item().map(|s| s.get_value()), Some(1));
}

/// Verifies that an empty level reports placement failure instead of using an earlier level.
#[test]
fn key_placement_reports_missing_candidates_without_falling_back() {
    let mut generator = make_generator();
    let earlier = helper_room(FIRST_HELPER_ROOM_ID);
    let spare = helper_room(FIRST_HELPER_ROOM_ID + 1);
    let mut levels = KeyLevelRoomMapping::new(3);

    levels.add_room(0, Rc::downgrade(&earlier));
    levels.add_room(0, Rc::downgrade(&spare));
    levels.resize_to_key_level(2);

    assert!(
        matches!(
            generator.place_keys(&mut levels),
            Err(MZGeneratorError::PlacingKeysFailed {
                key_level: 1,
                room_count: 0
            })
        ),
        "Unexpected missing-key-candidate result!"
    );

    let assigned = [&earlier, &spare]
        .iter()
        .filter(|r| r.borrow().get_item().is_some())
        .count();

    assert_eq!(assigned, 1, "Placed a later key in an earlier level!");
}

/// Checks intensity growth within an accessible branch and exclusion of a locked child.
#[test]
fn intensity_propagation_skips_children_requiring_a_later_key() {
    // Deliberately outside the assigned range to detect accidental traversal.
    const UNTOUCHED_INTENSITY: f64 = 123.0;

    let mut generator = make_generator();
    let root = helper_room(FIRST_HELPER_ROOM_ID);
    let accessible = helper_room(FIRST_HELPER_ROOM_ID + 1);
    let locked = helper_room(FIRST_HELPER_ROOM_ID + 2);

    locked
        .borrow_mut()
        .set_precond(Condition::new_from_symbol(Symbol::new(0)));
    locked.borrow_mut().set_intensity(UNTOUCHED_INTENSITY);

    attach_child(&root, &accessible);
    attach_child(&root, &locked);

    let maximum = generator.apply_intensity(Rc::clone(&root), 0.0);
    let child_intensity = accessible.borrow().get_intensity();
    assert_eq!(root.borrow().get_intensity(), 0.0);
    assert!(
        (MINIMUM_JITTER_FACTOR..MAXIMUM_JITTER_FACTOR).contains(&child_intensity),
        "Child intensity is outside the expected jitter range!"
    );
    assert_eq!(
        maximum, child_intensity,
        "Returned intensity does not match the visited branch maximum!"
    );
    assert_eq!(
        locked.borrow().get_intensity(),
        UNTOUCHED_INTENSITY,
        "Assigned intensity across a locked level boundary!"
    );
}

/// Checks proportional intensity normalization with a positive maximum scaled to 0.99.
#[test]
fn normalization_preserves_intensity_ratios_and_caps_the_maximum() {
    let generator = with_output();
    let dungeon = generator
        .get_dungeon()
        .expect("Stored dungeon was not available!");
    let inputs = [0.0, 2.0, 4.0];
    let expected = [0.0, NORMALIZED_MAXIMUM / 2.0, NORMALIZED_MAXIMUM];

    for (id, intensity) in inputs.into_iter().enumerate() {
        let room = helper_room(id);
        room.borrow_mut().set_intensity(intensity);
        dungeon.borrow_mut().add_room(room);
    }

    generator.normalize_intensity();

    for (id, expected) in expected.into_iter().enumerate() {
        let actual = dungeon
            .borrow()
            .get_room(id)
            .unwrap()
            .borrow()
            .get_intensity();
        assert!(
            (actual - expected).abs() < INTENSITY_TOLERANCE,
            "Unexpected normalized intensity!\nRoom ID: {id}, Expected: {expected}, Actual: {actual}"
        );
    }
}

/// Verifies normalized ordinary intensities and the final boss and goal intensity overrides.
#[test]
fn intensity_computation_applies_boss_and_goal_overrides() {
    let mut generator = with_output();
    let dungeon = generator
        .get_dungeon()
        .expect("Stored dungeon was not available!");
    let root = helper_room(FIRST_HELPER_ROOM_ID);
    let ordinary = helper_room(FIRST_HELPER_ROOM_ID + 1);
    let boss = helper_room(FIRST_HELPER_ROOM_ID + 2);
    let goal = helper_room(FIRST_HELPER_ROOM_ID + 3);

    root.borrow_mut().set_item(Some(Symbol::new(START)));
    boss.borrow_mut().set_item(Some(Symbol::new(BOSS)));
    goal.borrow_mut().set_item(Some(Symbol::new(GOAL)));

    attach_child(&root, &ordinary);
    attach_child(&ordinary, &boss);
    attach_child(&boss, &goal);

    let mut levels = KeyLevelRoomMapping::new(1);
    let level_rooms = [&root, &ordinary, &boss, &goal];

    for room in level_rooms {
        dungeon.borrow_mut().add_room(Rc::clone(room));
        levels.add_room(0, Rc::downgrade(room));
    }

    generator.compute_intensity(&mut levels);

    assert_eq!(
        boss.borrow().get_intensity(),
        1.0,
        "Boss intensity override was not applied!"
    );
    assert_eq!(
        goal.borrow().get_intensity(),
        0.0,
        "Goal intensity override was not applied!"
    );

    let ordinary_rooms = [&root, &ordinary];

    for room in ordinary_rooms {
        assert!(
            (0.0..=NORMALIZED_MAXIMUM).contains(&room.borrow().get_intensity()),
            "Ordinary room intensity was not normalized!"
        );
    }
}

/// Checks reproducible range sampling and shuffling for the same seed and operations.
#[test]
fn pcg_sampling_and_shuffling_are_repeatable() {
    let mut first = Pcg64Mcg::seed_from_u64(TEST_SEED);
    let mut second = Pcg64Mcg::seed_from_u64(TEST_SEED);

    let sample_count = 64;
    for _ in 0..sample_count {
        const LOWER_RANGE_I64: i64 = -100;
        const UPPER_RANGE_I64: i64 = 100;
        let integer = first.random_range(LOWER_RANGE_I64..=UPPER_RANGE_I64);
        assert_eq!(
            integer,
            second.random_range(LOWER_RANGE_I64..=UPPER_RANGE_I64)
        );
        assert!((LOWER_RANGE_I64..=UPPER_RANGE_I64).contains(&integer));

        const LOWER_RANGE_F64: f64 = 0.0;
        const UPPER_RANGE_F64: f64 = 1.0;
        let fraction = first.random_range(LOWER_RANGE_F64..UPPER_RANGE_F64);
        assert_eq!(
            fraction.to_bits(),
            second
                .random_range(LOWER_RANGE_F64..UPPER_RANGE_F64)
                .to_bits()
        );
        assert!((LOWER_RANGE_F64..UPPER_RANGE_F64).contains(&fraction));

        let mut left = [0, 1, 2, 3, 4, 5];
        let mut right = left;

        left.shuffle(&mut first);
        right.shuffle(&mut second);

        assert_eq!(left, right, "Identically seeded shuffles diverged!");
    }
}

/// Captures layout, progression, hierarchy, and intensity without pointer addresses.
fn reproducibility_snapshot(dungeon: &MZDungeon) -> String {
    use std::fmt::Write;
    let mut snapshot = String::new();

    for room in dungeon.get_rooms_strong() {
        let parent = room.borrow_mut().get_parent().map(|p| p.borrow().get_id());
        let room = room.borrow();
        let condition = room.get_precond();
        let state = match condition.get_switch_state() {
            SwitchState::Either => "Either",
            SwitchState::On => "On",
            SwitchState::Off => "Off",
        };
        let children: Vec<_> = room
            .children()
            .iter()
            .map(|r| r.borrow().get_id())
            .collect();
        let mut edges: Vec<_> = room
            .get_edges()
            .iter()
            .map(|e| {
                (
                    e.get_target_room_id(),
                    e.get_symbol().map(|s| s.get_value()),
                )
            })
            .collect();
        edges.sort_unstable();
        writeln!(
            snapshot,
            "{} {:?} {:?} {} {} {} {:?} {:?} {:?}",
            room.get_id(),
            room.coords(),
            room.get_item().map(|s| s.get_value()),
            condition.get_key_level(),
            state,
            room.get_intensity().to_bits(),
            parent,
            children,
            edges,
        )
        .expect("Failed to format the reproducibility snapshot!");
    }
    snapshot
}

/// Checks fresh generators and continuing RNG state across repeated generation calls.
#[test]
fn same_seed_and_operations_reproduce_dungeons() {
    const GENERATION_CALLS: usize = 3;
    let seeds = [TEST_SEED, 42, 1312];
    let configurations = [(30, 3, 0, 0.2), (40, 3, 1, 0.2)];

    for seed in seeds {
        for (rooms, keys, switches, probability) in configurations {
            let new_generator = || {
                MZDungeonGenerator::<MZDungeon, CountConstraints>::new(
                    seed,
                    Box::new(CountConstraints::new(rooms, keys, switches, probability)),
                    false,
                    false,
                    false,
                )
            };
            let mut first = new_generator();
            let mut second = new_generator();

            for call in 0..GENERATION_CALLS {
                let generators = [&mut first, &mut second];

                for generator in generators {
                    generator.generate_with_attempt(MZDungeonGenerator::try_generate,
                        |_, error| panic!("Reproducibility fixture exhausted generation attempts!\nSeed: {seed}, Call: {call}\n{error}"),
                    ).unwrap();
                }

                let left = first.consume_dungeon().unwrap();
                let right = second.consume_dungeon().unwrap();
                assert_eq!(
                    reproducibility_snapshot(&left),
                    reproducibility_snapshot(&right),
                    "Generated dungeons diverged!\nSeed: {seed}, Call: {call}, Rooms: {rooms}, Keys: {keys}, Switches: {switches}"
                );
            }
        }
    }
}
