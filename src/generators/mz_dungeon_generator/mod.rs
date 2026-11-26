//! The standard seeded dungeon-generation algorithm.
//!
//! [`MZDungeonGenerator`] combines a [`Dungeon`] representation with
//! [`DungeonConstraints`] to construct a room layout and its progression.
//!
//! Generation grows a tree of rooms, places the boss and optional goal,
//! optionally introduces switch-controlled connections, assigns intensity
//! values, places keys, and adds connections beyond the initial tree.
//!
//! Final checks evaluate the constraints' acceptance rules and the existence
//! of reverse connections. They do not independently solve the dungeon's
//! key-and-switch progression.

// Std Libraries
use std::cell::RefCell;
use std::cmp::{Ordering, min};
use std::rc::{Rc, Weak};
use std::result::Result;

// External Crates
use rand::{
    RngExt, SeedableRng,
    distr::{Distribution, weighted::WeightedIndex},
    seq::SliceRandom,
};
use rand_pcg::Pcg64Mcg;

// Project Modules
#[cfg(test)]
mod tests;

use super::{
    Debug, Formatter, constraints::DungeonConstraints, dungeon_generator::DungeonGenerator,
    error::*,
};
use crate::{
    dungeon::{Condition, Dungeon, Edge, Room, SwitchState, Symbol},
    prelude::constants::symbols::*,
    utils::debug::*,
};

/// The default maximum number of full generation attempts.
///
/// With this value, generation permits up to 20 full attempts.
/// Room-placement restarts within an attempt are handled separately.
pub const MAX_RETRIES: i32 = 20;

/// The width of the multiplicative variation applied during intensity growth.
///
/// Each application multiplies its incoming intensity by a random factor
/// calculated as `(1.0 - jitter) / (2.0 + (jitter * random))`, where `random`
/// lies in `[0.0, 1.0)`.
///
/// With this value, the factor lies in `[0.95, 1.05)`.
pub const INTENSITY_GROWTH_JITTER: f64 = 0.1;

/// The fraction removed from the inherited intensity baseline between key levels.
///
/// A level starts from the preceding accumulated maximum multiplied by
/// `1.0 - ease_off`. With this value, it retains 80% of that maximum.
pub const INTENSITY_EASE_OFF: f64 = 0.2;

/// Groups weak room references by their assigned key progression level.
///
/// Index `0` represents rooms accessible without keys. Higher indices
/// represent successive key requirements. Buckets are created on demand,
/// including by methods that query a previously unused level.
///
/// This mapping does not own rooms or automatically track later changes
/// to their conditions.
struct KeyLevelRoomMapping {
    /// Room buckets indexed by key level.
    map: Vec<Vec<Weak<RefCell<Room>>>>,
}

impl KeyLevelRoomMapping {
    /// Creates an empty mapping with capacity reserved for `max_keys` buckets.
    ///
    /// Reserving capacity does not create any level buckets.
    fn new(max_keys: usize) -> Self {
        Self {
            map: Vec::with_capacity(max_keys),
        }
    }

    /// Creates empty buckets as needed to include `key_level`.
    fn resize_to_key_level(&mut self, key_level: usize) {
        if key_level >= self.map.len() {
            self.map.resize_with(key_level + 1, Vec::new);
        }
    }

    /// Returns the number of references stored at `key_level`.
    ///
    /// Creates the bucket if absent. Expired weak references are still counted.
    fn len_at(&mut self, key_level: usize) -> usize {
        self.get_rooms_mut(key_level).len()
    }

    /// Returns copies of the weak references stored at `key_level`.
    ///
    /// Creates the bucket if absent. Does not remove expired references.
    fn get_rooms(&mut self, key_level: usize) -> Vec<Weak<RefCell<Room>>> {
        self.resize_to_key_level(key_level);

        self.map[key_level].clone()
    }

    /// Returns mutable access to the references stored at `key_level`.
    ///
    /// Creates the bucket if absent.
    fn get_rooms_mut(&mut self, key_level: usize) -> &mut Vec<Weak<RefCell<Room>>> {
        self.resize_to_key_level(key_level);

        &mut self.map[key_level]
    }

    /// Appends a room reference to the specified level, creating buckets as needed.
    ///
    /// Does not check for duplicates or validate the room's condition.
    fn add_room(&mut self, key_level: usize, room: Weak<RefCell<Room>>) {
        self.get_rooms_mut(key_level).push(room)
    }

    /// Returns the number of allocated level buckets, including empty buckets.
    ///
    /// Despite the method name, the initial key-free level is included.
    fn key_count(&self) -> usize {
        self.map.len()
    }
}

/// The standard dungeon generator with seeded random selection.
///
/// `D` supplies dungeon storage and connection operations.
/// `C` supplies spatial candidates, counts, placement restrictions, and
/// acceptance rules. Constraints are owned through a `Box`; `C` may also
/// be a dynamically dispatched [`DungeonConstraints`] implementation.
///
/// # Configuration
///
/// Newly constructed generators:
///
/// - Permit up to [`MAX_RETRIES`] full generation attempts.
/// - Reserve a progression key for the boss during room growth.
/// - Generate a separate goal room beyond the boss.
/// - Use the supplied constraints, seed, and diagnostic flags.
///
/// A positive configured switch count enables placement of one switch.
/// This implementation does not generate multiple independent switches so far.
///
/// # Random state
///
/// The random generator is initialized once from the seed. Retries and
/// subsequent generation calls continue using its current state.
///
/// Recreating a generator with the same seed, equivalent constraints, and
/// the same sequence of operations can reproduce its choices. Repeatedly
/// calling `generate` on one instance does not restart the seeded sequence.
///
/// # Output
///
/// Generation replaces the stored dungeon while constructing each new layout.
/// Previously obtained shared references continue to refer to their earlier
/// dungeon.
///
/// A failed attempt may leave partial output accessible. Check the result of
/// [`DungeonGenerator::generate`] before treating stored output as complete.
///
/// # Diagnostics
///
/// Progress messages and warnings follow the supplied flags. Error messages
/// remain enabled through [`DungeonDebug`]'s default implementation.
/// The verbose flag is stored and exposed through that trait, but the current
/// generation algorithm does not use it.
///
/// Emitting diagnostics requires an initialized Godot engine.
///
/// # Examples
///
/// ```no_run
/// use metazelda_rs::dungeon::{Dungeon, implementations::MZDungeon};
/// use metazelda_rs::generators::{
///     DungeonGenerator,
///     constraints::CountConstraints,
///     implementations::MZDungeonGenerator,
/// };
///
/// fn example_function() -> Result<(), Box<dyn std::error::Error>> {
///     let constraints = CountConstraints::new(30, 3, 0, 0.2);
///     let mut generator = MZDungeonGenerator::<MZDungeon, CountConstraints>::new(
///         42,
///         Box::new(constraints),
///         false,
///         false,
///         false,
///     );
///
///     generator.set_max_retries(10);
///     generator.set_generate_goal(true);
///     generator.generate()?;
///     
///     let dungeon = generator.consume_dungeon()?;
///     assert_eq!(dungeon.room_count(), 30);
///     
///     Ok(())
/// }
/// ```
pub struct MZDungeonGenerator<D, C>
where
    D: Dungeon,
    C: ?Sized + DungeonConstraints<D>,
{
    /// Random state shared by generation stages, retries, and subsequent calls.
    rng: Pcg64Mcg,

    /// The original seed, retained without resetting the random state.
    #[allow(dead_code)]
    seed: u64,

    /// The current complete or partially generated dungeon, if present.
    dungeon: Option<Rc<RefCell<D>>>,

    /// Owned spatial, count, placement, and acceptance rules.
    constraints: Box<C>,

    /// The maximum number of full generation attempts.
    ///
    /// Zero or negative values still permit one initial attempt.
    max_retries: i32,

    /// Whether room growth reserves a progression key for the boss.
    boss_room_locked: bool,

    /// Whether to place a separate goal room beyond the boss.
    generate_goal: bool,

    /// Whether to print progress messages.
    debug_print: bool,

    /// Whether to emit retry warnings.
    debug_warning: bool,

    /// The verbose diagnostic flag exposed through [`DungeonDebug`].
    debug_verbose: bool,
}

impl_generic_dungeon_debug!(
    <D, C>
    MZDungeonGenerator<D,C>
    where
        D: Dungeon,
        C: ?Sized + DungeonConstraints<D>,
);

/// Generates dungeons and stores output through shared ownership.
///
/// Each layout attempt replaces the stored dungeon. Random state and
/// constraints state persist across retries and subsequent generation calls.
///
/// Stored output is not marked separately as complete or incomplete.
/// Callers must check whether generation succeeded before using it as a
/// completed dungeon.
impl<D, C> DungeonGenerator<D> for MZDungeonGenerator<D, C>
where
    D: Dungeon,
    C: ?Sized + DungeonConstraints<D>,
{
    /// Generates a dungeon, retrying returned failures up to the configured limit.
    ///
    /// A positive `max_retries` value permits up to that many full attempts,
    /// including the initial attempt. Zero or a negative value permits only
    /// the initial attempt. Generation stops as soon as an attempt succeeds.
    /// Set the limit through [`Self::set_max_retries`]; it defaults to
    /// [`MAX_RETRIES`]. Room-placement restarts within each attempt are
    /// handled separately.
    ///
    /// Each new layout replaces the stored dungeon. Shared references
    /// obtained before replacement continue to refer to the earlier dungeon.
    /// Random state is advanced rather than reset between attempts.
    ///
    /// On success, the stored dungeon has passed this generator's placement
    /// and acceptance checks. Failure may leave partial output accessible
    /// through [`Self::get_dungeon`].
    ///
    /// # Errors
    ///
    /// Returns [`DungeonGeneratorError::MZ`] containing
    /// [`MZGeneratorError::NoDungeonAvailable`] when the attempt limit is
    /// exhausted. The final stage-specific failure is logged rather than
    /// preserved in the returned error.
    ///
    /// # Panics
    ///
    /// Panics from: constraints, dungeon operations, assertions or conflicting
    /// `RefCell` borrows that are not caught and do not trigger a retry.
    ///
    /// Diagnostic output requires an initialized Godot engine. Error logging
    /// is enabled even when progress messages and warnings are disabled.
    fn generate(&mut self) -> Result<(), DungeonGeneratorError> {
        self.generate_with_attempt(Self::try_generate, |generator, error| {
            dungeon_err!(generator, "{}\nDungeon generator failed!", error)
        })
    }

    /// Returns a cloned strong reference to the currently stored dungeon.
    ///
    /// Shares the existing dungeon without copying its data. Changes through
    /// the returned reference affect the generator's stored dungeon.
    ///
    /// Does not check whether generation succeeded. A failed generation call
    /// may leave partial output that this method returns successfully.
    ///
    /// Retaining the returned reference can prevent
    /// [`Self::consume_dungeon`] from transferring ownership.
    ///
    /// # Errors
    ///
    /// Returns [`DungeonGeneratorError::MZ`] containing
    /// [`MZGeneratorError::NoDungeonAvailable`] if no dungeon is stored.
    fn get_dungeon(&self) -> Result<Rc<RefCell<D>>, DungeonGeneratorError> {
        self.dungeon
            .as_ref()
            .cloned()
            .ok_or_else(|| MZGeneratorError::NoDungeonAvailable.into())
    }

    /// Takes ownership of the stored dungeon without copying it.
    ///
    /// Succeeds only when the generator holds the sole strong reference to
    /// the dungeon's `Rc`. Drop references obtained through
    /// [`Self::get_dungeon`], including their clones, before calling this method.
    ///
    /// References to individual rooms do not by themselves prevent ownership
    /// transfer, provided they do not retain a strong reference to the dungeon.
    ///
    /// On success, leaves the generator without stored output. If other strong
    /// references prevent transfer, restores the dungeon to the generator.
    ///
    /// Does not check whether the stored dungeon came from successful generation.
    ///
    /// # Errors
    ///
    /// Returns [`DungeonGeneratorError::MZ`] containing
    /// [`MZGeneratorError::NoDungeonAvailable`] if no dungeon is stored.
    ///
    /// Returns [`DungeonGeneratorError::ConsumationFailed`] if other strong
    /// references to the dungeon remain.
    fn consume_dungeon(&mut self) -> Result<D, DungeonGeneratorError> {
        let rc = self
            .dungeon
            .take()
            .ok_or(MZGeneratorError::NoDungeonAvailable)?;

        match Rc::try_unwrap(rc) {
            Ok(cell) => Ok(cell.into_inner()),
            Err(rc) => {
                self.dungeon = Some(rc);
                Err(DungeonGeneratorError::ConsumationFailed)
            }
        }
    }
}

impl<D, C> MZDungeonGenerator<D, C>
where
    D: Dungeon,
    C: ?Sized + DungeonConstraints<D>,
{
    /// Runs full attempts until success or exhaustion, reporting the final failure.
    ///
    /// Callbacks separate attempt scheduling from layout construction and logging.
    fn generate_with_attempt(
        &mut self,
        mut generate_attempt: impl FnMut(&mut Self) -> Result<(), MZGeneratorError>,
        report_error: impl FnOnce(&Self, &MZGeneratorError),
    ) -> Result<(), DungeonGeneratorError> {
        let mut attempt: i32 = 1;

        loop {
            match generate_attempt(self) {
                Ok(()) => return Ok(()),
                Err(e) => {
                    if attempt < self.max_retries {
                        dungeon_warn!(
                            &self,
                            "{}\nAttempt: {}/{}\nRetrying dungeon generation...",
                            e,
                            attempt,
                            self.max_retries
                        );
                        attempt += 1;
                    } else {
                        report_error(self, &e);
                        return Err(MZGeneratorError::NoDungeonAvailable.into());
                    }
                }
            }
        }
    }

    /// Creates a generator with the supplied seed, constraints, and diagnostic flags.
    ///
    /// Initializes the random state without generating a dungeon.
    /// Boss-key reservation and separate goal generation are enabled by default.
    /// The full generation attempt limit starts at [`MAX_RETRIES`].
    ///
    /// `debug_print` enables progress messages, `debug_warning` enables warnings,
    /// and `debug_verbose` supplies the verbose flag exposed through
    /// [`DungeonDebug`]. Error logging remains enabled independently of these flags.
    ///
    /// Constraints are not validated during construction. Unsupported settings
    /// may cause generation to fail or panic.
    pub fn new(
        seed: u64,
        constraints: Box<C>,
        debug_print: bool,
        debug_warning: bool,
        debug_verbose: bool,
    ) -> Self {
        Self {
            rng: Pcg64Mcg::seed_from_u64(seed),
            seed,
            dungeon: None,
            constraints,
            max_retries: MAX_RETRIES,
            boss_room_locked: true,
            generate_goal: true,
            debug_print,
            debug_warning,
            debug_verbose,
        }
    }

    /// Replaces the constraints used by subsequent generation calls.
    ///
    /// Does not regenerate or clear stored output, reset random state, or change
    /// the other configuration settings.
    pub fn set_constraints(&mut self, constraints: Box<C>) {
        self.constraints = constraints;
    }

    /// Sets the maximum number of full generation attempts.
    ///
    /// Positive values permit up to that many attempts.
    /// Zero or negative values still permit one initial attempt.
    ///
    /// Does not limit room-placement restarts within a full attempt.
    /// The value is stored without validation.
    pub fn set_max_retries(&mut self, max_retries: i32) {
        self.max_retries = max_retries;
    }

    /// Returns a cloned strong reference to the currently stored dungeon.
    ///
    /// Does not check whether generation completed successfully.
    ///
    /// # Errors
    ///
    /// Returns [`MZGeneratorError::NoDungeonAvailable`] if no dungeon is stored.
    fn grab_dungeon(&self) -> Result<Rc<RefCell<D>>, MZGeneratorError> {
        let dungeon = self
            .dungeon
            .as_ref()
            .ok_or(MZGeneratorError::NoDungeonAvailable)?
            .clone();

        Ok(dungeon)
    }

    /// Compares rooms by ascending outgoing connection count.
    ///
    /// # Panics
    ///
    /// Panics if either room is mutably borrowed.
    #[allow(dead_code)]
    fn cmp_edge_count(r1: &Rc<RefCell<Room>>, r2: &Rc<RefCell<Room>>) -> Ordering {
        let c1: usize = r1.borrow().link_count();
        let c2: usize = r2.borrow().link_count();

        c1.partial_cmp(&c2).unwrap()
    }

    /// Compares rooms by descending intensity using floating-point total ordering.
    ///
    /// Used to prefer higher-intensity rooms during key placement.
    ///
    /// # Panics
    ///
    /// Panics if either room is mutably borrowed.
    fn cmp_intensity(r1: &Rc<RefCell<Room>>, r2: &Rc<RefCell<Room>>) -> Ordering {
        let i1: f64 = r1.borrow().get_intensity();
        let i2: f64 = r2.borrow().get_intensity();

        i2.total_cmp(&i1)
    }

    /// Selects a room with an adjacent location not yet occupied in the dungeon.
    ///
    /// Shuffles the supplied room references, skips expired references, and
    /// returns the first room with an available adjacency candidate.
    /// Adjacency weights are not considered during this check.
    ///
    /// Returns `None` if no dungeon is stored or no suitable room is found.
    ///
    /// # Panics
    ///
    /// Panics on conflicting room or dungeon borrows. Constraint queries may
    /// also panic.
    fn choose_room_with_free_edge(
        &mut self,
        mut rooms: Vec<Weak<RefCell<Room>>>,
        key_level: i32,
    ) -> Option<Weak<RefCell<Room>>> {
        let dungeon: Rc<RefCell<D>> = self.dungeon.as_ref()?.clone();

        rooms.shuffle(&mut self.rng);
        for room in rooms {
            // Should this panic, then something went wrong with the references! This should never
            // be the case!
            if let Some(r) = room.upgrade() {
                let r_id = { r.borrow().get_id() };
                let d = dungeon.borrow();
                for (_, id) in self.constraints.get_adjacent_rooms(r_id, key_level) {
                    if d.get_room(id).is_none() {
                        return Some(room);
                    }
                }
            }
        }

        None
    }

    /// Selects an unoccupied adjacent room ID using the constraints' weights.
    ///
    /// Shuffles candidates before weighted selection. Selected IDs already
    /// present in the dungeon are removed from consideration before retrying.
    /// Does not create a room or connection.
    ///
    /// # Errors
    ///
    /// Returns an error if no dungeon is stored, a weighted distribution
    /// cannot be constructed, or no unoccupied candidate can be selected.
    ///
    /// # Panics
    ///
    /// Panics on conflicting borrows or failures within constraint queries.
    fn choose_free_edge(
        &mut self,
        room: Rc<RefCell<Room>>,
        key_level: i32,
    ) -> Result<usize, MZGeneratorError> {
        let dungeon: Rc<RefCell<D>> = self.grab_dungeon()?;
        let mut neighbors: Vec<(f64, usize)> = self
            .constraints
            .get_adjacent_rooms(room.borrow().get_id(), key_level);

        neighbors.shuffle(&mut self.rng);
        while !neighbors.is_empty() {
            let distrib: WeightedIndex<f64> = WeightedIndex::new(neighbors.iter().map(|x| x.0))?;
            let i: usize = distrib.sample(&mut self.rng);
            let choice: usize = neighbors[i].1;

            if dungeon.borrow().get_room(choice).is_none() {
                return Ok(choice);
            }

            neighbors.retain(|p| p.1 != choice);
        }

        Err(MZGeneratorError::NoFreeEdgeAvailable)
    }

    /// Creates a randomly selected entrance and registers it at key level zero.
    ///
    /// The entrance has the start marker, no parent, and an unrestricted condition.
    ///
    /// # Errors
    ///
    /// Returns an error if no dungeon is stored or the entrance cannot be
    /// retrieved after insertion.
    ///
    /// # Panics
    ///
    /// Panics if no entrance candidates exist, room coordinates are empty,
    /// or required borrows conflict. Constraint and dungeon operations may
    /// also panic.
    fn init_entrance_room(
        &mut self,
        levels: &mut KeyLevelRoomMapping,
    ) -> Result<(), MZGeneratorError> {
        let dungeon: Rc<RefCell<D>> = self.grab_dungeon()?;
        let possible_entries: Vec<usize> = self.constraints.initial_rooms();
        assert!(!possible_entries.is_empty());
        let id = possible_entries[self.rng.random_range(0..possible_entries.len())];
        let entry: Room = Room::new(
            id,
            self.constraints.get_coords(id),
            None,
            Some(Symbol::new(START)),
            Condition::new(),
        );

        dungeon.borrow_mut().add_room(Rc::new(RefCell::new(entry)));
        let entry: Rc<RefCell<Room>> = dungeon
            .borrow()
            .get_room(id)
            .ok_or(MZGeneratorError::InitEntranceFailed { id })?;
        levels.add_room(0, Rc::downgrade(&entry));

        Ok(())
    }

    /// Returns whether room growth should advance to the next key level.
    ///
    /// Requires the current level to have reached `target_rooms_per_lock` and
    /// another key to be available. When boss-key reservation is enabled,
    /// excludes the final configured key from ordinary room growth.
    fn should_add_new_lock(
        &self,
        key_level: usize,
        num_rooms: usize,
        target_rooms_per_lock: usize,
    ) -> bool {
        let mut usable_keys: usize = self.constraints.get_max_keys();

        // If the boss room is locked, the last key level will be reserved for it
        if self.is_boss_room_locked() && usable_keys > 0 {
            usable_keys -= 1;
        }

        // The target amount of rooms per lock is irrelevant for the last key level (see above)
        num_rooms >= target_rooms_per_lock && key_level < usable_keys
    }

    /// Grows the room tree until the configured room count is reached.
    ///
    /// Advances key levels according to `rooms_per_lock`. When no new lock
    /// is being introduced, usually searches the current level for a parent;
    /// otherwise falls back to searching the whole dungeon.
    ///
    /// Each added room receives a parent, a matching child reference,
    /// bidirectional connections, and a bucket entry for its key level.
    /// Connections use the current key requirement where needed.
    ///
    /// # Errors
    ///
    /// Returns an error if the dungeon is unavailable, no parent has room for
    /// expansion, or selecting a free adjacent location fails.
    ///
    /// # Panics
    ///
    /// Panics on expired references assumed to be valid, empty room coordinates,
    /// conflicting borrows, or failures within constraint and dungeon operations.
    fn place_rooms(
        &mut self,
        levels: &mut KeyLevelRoomMapping,
        rooms_per_lock: usize,
    ) -> Result<(), MZGeneratorError> {
        let dungeon: Rc<RefCell<D>> = self.grab_dungeon()?;
        let mut key_level: usize = 0;
        let mut latest_key: Option<Symbol> = None;
        let mut cond: Condition = Condition::new();

        // Place new rooms until the max. capacity has been reached
        while dungeon.borrow().room_count() < self.constraints.get_max_rooms() {
            let mut do_lock: bool = false;

            // Determine if entry to the new room is conditional
            if self.should_add_new_lock(key_level, levels.len_at(key_level), rooms_per_lock) {
                latest_key = Some(Symbol::new(key_level as i32));
                key_level += 1;
                cond = cond.and_symbol(latest_key.as_ref().unwrap().clone());
                do_lock = true;
            }

            // Determine the parent room of the Room to be placed. First iteration: start room
            let mut parent_room: Option<Weak<RefCell<Room>>> = None;
            // 90% chance that with no lock set, a free adjacent room is chosen as the parent
            // within the same key level
            if !do_lock && self.rng.random_range(0..10) > 0 {
                parent_room =
                    self.choose_room_with_free_edge(levels.get_rooms(key_level), key_level as i32);
            }
            // 10% chance when a lock is not set, or generally when a lock was set in the first place,
            // any free room in the dungeon will be set as the parent and a lock will potentially
            // be placed outside the same key level, depending on the constraints set.
            if parent_room.is_none() {
                parent_room = self.choose_room_with_free_edge(
                    dungeon.borrow().get_rooms().collect(),
                    key_level as i32,
                );
                do_lock = true;
            }

            if parent_room.is_none() {
                return Err(PlacingRoomsFailed::NopotentialParentFound.into());
            }

            // Determine the room to be placed
            let rc_parent_room: Rc<RefCell<Room>> =
                parent_room.as_ref().unwrap().upgrade().unwrap();
            let next_id: usize = self.choose_free_edge(rc_parent_room.clone(), key_level as i32)?;
            let coords = self.constraints.get_coords(next_id);
            let room = Rc::new(RefCell::new(Room::new(
                next_id,
                coords,
                parent_room,
                None,
                cond,
            )));

            // Add Room to dungeon and connect it to the parent
            dungeon.borrow_mut().add_room(room.clone());
            rc_parent_room.borrow_mut().add_child(room.clone());
            dungeon.borrow_mut().link_conditionally(
                &rc_parent_room,
                &room,
                if do_lock { &latest_key } else { &None },
            );

            // Add room to the key level overview
            levels.add_room(key_level, Rc::downgrade(&room));
        }

        Ok(())
    }

    /// Selects and marks the boss room and optional goal room.
    ///
    /// Starts from itemless hierarchy leaves with parents. With separate goal
    /// generation enabled, the selected leaf becomes the goal and its parent
    /// becomes the boss. Otherwise, the selected leaf becomes the boss.
    ///
    /// Applies placement checks and, when necessary, moves the selected rooms
    /// to the final key level, updates their conditions, and adjusts connections.
    ///
    /// Selection also checks whether the candidate leaf can accommodate the
    /// boss symbol, including when that leaf will become a separate goal.
    ///
    /// # Errors
    ///
    /// Returns an error if no dungeon is stored or no placement candidate exists.
    ///
    /// # Panics
    ///
    /// Panics on missing hierarchy references assumed to exist, expired room
    /// references, conflicting borrows, or failures in constraint and dungeon
    /// operations.
    fn place_boss_goal_rooms(
        &mut self,
        levels: &mut KeyLevelRoomMapping,
    ) -> Result<(), MZGeneratorError> {
        let dungeon: &Rc<RefCell<D>> = &self.grab_dungeon()?;
        let mut possible_goal_rooms: Vec<Rc<RefCell<Room>>> =
            Vec::with_capacity(dungeon.borrow().room_count());
        let goal_sym: Symbol = Symbol::new(GOAL);
        let boss_sym: Symbol = Symbol::new(BOSS);

        for r in dungeon.borrow().get_rooms() {
            let room: Rc<RefCell<Room>> = r.upgrade().unwrap();

            // Goal room needs to be an itemless leaf room!
            {
                let r = room.borrow();
                if !r.children().is_empty() || r.get_item().is_some() {
                    continue;
                }
            }

            // The Goal needs to have a parent; also accounts for the start room!
            let parent: Rc<RefCell<Room>> = match room.borrow_mut().get_parent() {
                Some(rc) => rc,
                None => continue,
            };

            // If a goal is to be generated:
            // - A parent must have exactly one child room (the current room) and it's
            // precondition must be implied by the child's precondition (e.g.: parent must have
            // a higher key level)
            if self.is_generate_goal()
                && (parent.borrow().children().len() != 1
                    || !parent
                        .borrow()
                        .get_precond()
                        .implies_condition(room.borrow().get_precond()))
            {
                continue;
            }

            // - The current goal room candidate must be able to fit the goal symbol and its
            // parent needs to be able to fit the boss symbol
            if self.is_generate_goal()
                && (!self
                    .constraints
                    .room_can_fit_item(room.borrow().get_id(), &goal_sym)
                    || !self
                        .constraints
                        .room_can_fit_item(parent.borrow().get_id(), &boss_sym))
            {
                continue;
            }
            // Is no goal necessary, the current room should be able to fit the boss symbol
            else if !self
                .constraints
                .room_can_fit_item(room.borrow().get_id(), &boss_sym)
            {
                continue;
            }

            // If the conditions are met, the room is chosen as a candidate
            possible_goal_rooms.push(room);
        }

        // If the current layout does not allow any Goal/Boss rooms a new dungeon needs to be
        // generated!
        if possible_goal_rooms.is_empty() {
            return Err(PlacingBossGoalRoomsFailed::NoPotentialGoalRoomFound.into());
        }

        // Todo: Result for none-variant goal/boss rooms?
        // Randomly select the goal room
        let index: usize = self.rng.random_range(0..possible_goal_rooms.len());
        let mut goal_room: Option<Rc<RefCell<Room>>> = Some(possible_goal_rooms[index].clone());
        let mut boss_room: Option<Rc<RefCell<Room>>> =
            goal_room.as_ref().unwrap().borrow_mut().get_parent();

        // Determine the selected room as boss room, if no goal room is needed.
        if !self.is_generate_goal() {
            boss_room = goal_room.clone();
            goal_room = None;
        }

        // Set symbols for the selected rooms
        if let Some(gr) = goal_room.as_ref() {
            gr.borrow_mut().set_item(Some(goal_sym));
            dungeon_print!(&self, "Goal set!");
        }
        boss_room
            .as_ref()
            .unwrap()
            .borrow_mut()
            .set_item(Some(boss_sym));
        dungeon_print!(&self, "boss room set!");

        // Recalculate the Keylevel for the boss room.
        // Best Case: the boss room has it's own key level;
        // Worst case: it has the highest key level
        let old_key_level: i32 = boss_room
            .as_ref()
            .unwrap()
            .borrow()
            .get_precond()
            .get_key_level();
        let new_key_level: i32 = min(levels.key_count(), self.constraints.get_max_keys()) as i32;

        if old_key_level != new_key_level {
            let okl_rooms: &mut Vec<Weak<RefCell<Room>>> =
                levels.get_rooms_mut(old_key_level as usize);

            // Remove the goal/boss room from the old key level
            if goal_room.is_some() {
                okl_rooms
                    .retain(|r| !Rc::ptr_eq(&r.upgrade().unwrap(), goal_room.as_ref().unwrap()));
            }
            okl_rooms.retain(|r| !Rc::ptr_eq(&r.upgrade().unwrap(), boss_room.as_ref().unwrap()));

            // Add goal/boss room to the new key level
            if let Some(ref g) = goal_room {
                levels.add_room(new_key_level as usize, Rc::downgrade(g))
            }
            levels.add_room(
                new_key_level as usize,
                Rc::downgrade(boss_room.as_ref().unwrap()),
            );

            // Create Boss key symbol and set it as precondition to the boss and goal rooms
            let boss_key = Symbol::new(new_key_level - 1);
            let precond = boss_room
                .as_ref()
                .unwrap()
                .borrow()
                .get_precond()
                .and_symbol(boss_key.clone());
            boss_room
                .as_ref()
                .unwrap()
                .borrow_mut()
                .set_precond(precond);
            if let Some(ref g) = goal_room {
                g.borrow_mut().set_precond(precond);
            }

            // Create (conditional) links between the boss room, its parent and the goal
            let Some(parent) = boss_room.as_ref().unwrap().borrow_mut().get_parent() else {
                return Err(PlacingBossGoalRoomsFailed::RoomHasNoParent.into());
            };

            // No Condition necessary, at the lowest key level
            if new_key_level == 0 {
                dungeon
                    .borrow_mut()
                    .link(&parent, boss_room.as_ref().unwrap());
            } else {
                dungeon.borrow_mut().link_conditionally(
                    &parent,
                    boss_room.as_ref().unwrap(),
                    &Some(boss_key),
                );
            }
            // Link the boss room to the goal room
            if let Some(gr) = goal_room {
                dungeon.borrow_mut().link(boss_room.as_ref().unwrap(), &gr)
            }
        }

        Ok(())
    }

    /// Removes a room and all its hierarchy descendants from a candidate list.
    ///
    /// Matches references by pointer identity. Does not remove rooms from the
    /// dungeon or modify their relationships. Assumes an acyclic hierarchy.
    ///
    /// # Panics
    ///
    /// Panics if a room is mutably borrowed while its children are read.
    fn remove_descendants_from_list(
        &mut self,
        rooms: &mut Vec<Rc<RefCell<Room>>>,
        room: &Rc<RefCell<Room>>,
    ) {
        // Remove room from list
        rooms.retain(|r| !Rc::ptr_eq(r, room));

        // Remove all of the rooms children from the list (recursively)
        let children: Vec<Rc<RefCell<Room>>> = room.borrow().children().to_vec();
        for child in &children {
            self.remove_descendants_from_list(rooms, child);
        }
    }

    /// Removes rooms marked as boss or goal from a candidate list.
    ///
    /// Does not modify the dungeon or the rooms themselves.
    ///
    /// # Panics
    ///
    /// Panics if a candidate room is mutably borrowed.
    fn remove_boss_and_goal_from_list(&mut self, rooms: &mut Vec<Rc<RefCell<Room>>>) {
        rooms.retain(|r| {
            let room = r.borrow();

            !(room.is_goal() || room.is_boss())
        });
    }

    /// Combines `cond` with the conditions of a room and all its descendants.
    ///
    /// Traverses the generation hierarchy without changing edge requirements.
    /// Assumes an acyclic hierarchy.
    ///
    /// # Panics
    ///
    /// Panics on conflicting borrows or incompatible condition combinations,
    /// according to [`Condition::and_other`].
    fn add_precond(&self, room: &Rc<RefCell<Room>>, cond: Condition) {
        let new_cond: Condition = room.borrow().get_precond().and_other(cond);
        room.borrow_mut().set_precond(new_cond);

        let children: Vec<Rc<RefCell<Room>>> = room.borrow().children().to_vec();
        for child in &children {
            self.add_precond(child, cond)
        }
    }

    /// Adds switch requirements to eligible connections below a hierarchy room.
    ///
    /// An unrestricted child connection has a three-in-four chance of receiving
    /// the selected switch requirement in both directions. The requirement is
    /// propagated to the child and its descendants.
    ///
    /// Otherwise, searches farther down that child's branch. With `given_state`
    /// set to `Either`, chooses the initial state randomly and alternates states
    /// between immediate child branches. A supplied `On` or `Off` state is
    /// preserved during recursive searches.
    ///
    /// Returns whether at least one connection was locked.
    ///
    /// # Panics
    ///
    /// Panics if the dungeon or a referenced room is absent, borrows conflict,
    /// or condition propagation encounters incompatible requirements.
    /// Assumes an acyclic hierarchy.
    fn switch_lock_child_rooms(
        &mut self,
        room: Rc<RefCell<Room>>,
        given_state: SwitchState,
    ) -> bool {
        // Flag whether any locks have been set
        let mut any_locks: bool = false;
        // Check whether switchstate was predefined, else set random state
        let mut state: SwitchState = if given_state != SwitchState::Either {
            given_state
        } else if self.rng.random_range(0..2) == 0 {
            SwitchState::On
        } else {
            SwitchState::Off
        };

        let dungeon: Rc<RefCell<D>> = self.dungeon.as_ref().unwrap().clone();
        let child_edges: Vec<Edge> = { room.borrow().get_child_edges() };

        for edge in child_edges {
            let edge_has_no_symbol: bool = edge.get_symbol().is_none();
            let child_id: usize = edge.get_target_room_id();
            let child_room: Rc<RefCell<Room>> = dungeon.borrow().get_room(child_id).unwrap();

            // If the edge to the child room has no Condition, there is 3/4 chance that it
            // will be locked by the switch; the switch State will be set as a precondition
            if edge_has_no_symbol && self.rng.random_range(0..4) != 0 {
                dungeon
                    .borrow_mut()
                    .link_conditionally(&room, &child_room, &state.to_symbol());
                self.add_precond(&child_room, Condition::new_from_switch_state(state));
                any_locks = true;
            }
            // Is that not the case, then the lock may be placed on the edges between current
            // child room and any of it's own children
            else {
                any_locks |= self.switch_lock_child_rooms(child_room, state);
            }

            // The next child (or potential grandchildren) of the branch root room will
            // have an inverted switch lock, as to force reliance on the switch on the
            // player's side, between each of the branches. given_state being equal to ON
            // or OFF implies, that the state was propagated from a parent, within the same
            // branch, that could not set a lock on any previous edges.
            if given_state == SwitchState::Either {
                state = state.invert();
            }
        }

        any_locks
    }

    /// Returns the parent-chain route from the goal or boss toward the hierarchy root.
    ///
    /// Starts at the goal when separate goal generation is enabled, otherwise
    /// at the boss. The endpoint is first and the root is last.
    /// Returns an empty vector if the selected endpoint is absent.
    ///
    /// This is technically a hierarchy route, not a complete solution accounting for
    /// key collection, switch operation, or additional connections. The function name
    /// is based on the method of the same name from the original Java library.
    ///
    /// # Panics
    ///
    /// Panics if no dungeon is stored or required borrows conflict.
    /// Assumes an acyclic parent hierarchy.
    fn get_solution_path(&self) -> Vec<Rc<RefCell<Room>>> {
        let dungeon: &Rc<RefCell<D>> = self.dungeon.as_ref().unwrap();
        let mut solution: Vec<Rc<RefCell<Room>>> = Vec::new();
        let mut current_room: Option<Rc<RefCell<Room>>> = if self.is_generate_goal() {
            dungeon.borrow().find_goal()
        } else {
            dungeon.borrow().find_boss()
        };

        while let Some(room) = current_room {
            solution.push(room.clone());
            current_room = room.borrow_mut().get_parent();
        }

        solution
    }

    /// Places one switch and at least one switch-controlled connection.
    ///
    /// Returns immediately when the configured switch count is zero.
    /// Any positive count currently enables placement of one switch.
    ///
    /// Selects a branching room on the goal-or-boss parent chain, then searches
    /// outside that room's subtree for an eligible switch location.
    /// The branch root's condition must imply the switch room's condition.
    ///
    /// Tries up to ten local permutations. Failure to find a branch root returns
    /// immediately rather than using the remaining local attempts.
    ///
    /// # Errors
    ///
    /// Returns an error if the dungeon is unavailable, no branch root is found,
    /// or the local attempt limit is exhausted.
    ///
    /// # Panics
    ///
    /// Panics on invalid references, conflicting borrows, or failures while
    /// assigning switch requirements.
    fn place_switches(&mut self) -> Result<(), MZGeneratorError> {
        if self.constraints.get_max_switches() == 0 {
            return Ok(());
        }

        // Determine the dungeons solution
        let dungeon: Rc<RefCell<D>> = self.grab_dungeon()?;
        let mut solution: Vec<Rc<RefCell<Room>>> = self.get_solution_path();
        dungeon_print!(&self, "Solution path length: {}", solution.len());

        /// The maximum number of local switch-placement attempts.
        const ATTEMPTS: usize = 10;
        for attempt in 0..ATTEMPTS {
            // Shuffle rooms and solution path for randomized effect
            let mut rooms: Vec<Rc<RefCell<Room>>> = dungeon
                .borrow()
                .get_rooms()
                .map(|r| r.upgrade().unwrap())
                .collect();

            rooms.shuffle(&mut self.rng);
            solution.shuffle(&mut self.rng);

            // Find room in the solution path, from which the path branches and declare it as
            // the root of the branching rooms containing the switch lock(s)
            let mut lock_branch_room: Option<Rc<RefCell<Room>>> = None;
            for room in solution.iter_mut() {
                let mut r = room.borrow_mut();
                if r.children().len() > 1 && r.has_parent() {
                    lock_branch_room = Some(room.clone());
                    dungeon_print!(&self, "branch root found!");
                    break;
                }
            }

            let lock_branch_room_cond: Condition = if let Some(ref b) = lock_branch_room {
                b.borrow().get_precond()
            } else {
                let err: PlacingSwitchesFailed = PlacingSwitchesFailed::NoBranchRootSet {
                    attempt: (attempt + 1),
                    attempts: ATTEMPTS,
                };

                return Err(err.into());
            };

            // Avoid placing the switch above the locked rooms key levels, else it will be
            // unreachable
            self.remove_descendants_from_list(&mut rooms, lock_branch_room.as_ref().unwrap());
            self.remove_boss_and_goal_from_list(&mut rooms);

            let switch_sym = Symbol::new(SWITCH);
            let mut switch_room: Option<Rc<RefCell<Room>>> = None;

            // Pick a room that can fit the switch, and is either on the same key level as, or below
            // the room containing the switch lock
            for room in rooms.into_iter() {
                let r = room.borrow();
                if r.get_item().is_none()
                    && lock_branch_room_cond.implies_condition(r.get_precond())
                    && self.constraints.room_can_fit_item(r.get_id(), &switch_sym)
                {
                    switch_room = Some(room.clone());
                    break;
                }
            }

            // Failed to determine a room with the current randomized permutation of the solution
            // path and rooms. Retry!
            if switch_room.is_none() {
                continue;
            }

            // Lock the child rooms of the switch lock room and then try to place the switch in any
            // branching children of the root room
            if self.switch_lock_child_rooms(lock_branch_room.unwrap(), SwitchState::Either) {
                switch_room.unwrap().borrow_mut().set_item(Some(switch_sym));
                return Ok(());
            }
        }

        Err(PlacingSwitchesFailed::UsedUpAttempts { attempts: ATTEMPTS }.into())
    }

    /// Adds bidirectional connections beyond the initial generation tree.
    ///
    /// Considers existing adjacent rooms using unrestricted key-level adjacency.
    /// Skips boss rooms, goal rooms, and existing outgoing connections.
    ///
    /// Equivalent conditions allow unrestricted connections subject to the
    /// configured probability. Conditions separated by one symbol allow a
    /// connection requiring that symbol. Switch-state differences bypass the
    /// probability check.
    ///
    /// Parent-child relationships remain unchanged. A candidate pair may be
    /// considered again from the opposite direction if no connection was added.
    ///
    /// # Errors
    ///
    /// Returns an error if no dungeon is stored.
    ///
    /// # Panics
    ///
    /// Panics on expired room references, conflicting borrows, or failures
    /// within constraint and dungeon operations.
    fn graphify(&mut self) -> Result<(), MZGeneratorError> {
        let dungeon: Rc<RefCell<D>> = self.grab_dungeon()?;
        let rooms: Vec<Rc<RefCell<Room>>> = dungeon
            .borrow()
            .get_rooms()
            .map(|r| r.upgrade().unwrap())
            .collect();

        for r in rooms.into_iter() {
            {
                let room = r.borrow();
                if room.is_goal() || room.is_boss() {
                    continue;
                }
            }

            let room_id: usize = { r.borrow().get_id() };
            let neighbor_ids: Vec<(_, usize)> =
                self.constraints.get_adjacent_rooms(room_id, i32::MAX);

            for (_, neighbor_id) in neighbor_ids {
                // Get Edges to neighbors
                {
                    if r.borrow().get_edge(neighbor_id).is_some() {
                        continue;
                    }
                }

                // Check for validity of rooms
                let Some(n) = dungeon.borrow().get_room(neighbor_id) else {
                    continue;
                };

                // Skip goal and boss
                {
                    let next_room = n.borrow();
                    if next_room.is_goal() || next_room.is_boss() {
                        continue;
                    }
                }

                // Check for bidirectional edges on the same key level and whether there his only
                // one symbol difference
                let (forward_implies, backward_implies, difference) = {
                    let room = r.borrow();
                    let neighbor = n.borrow();
                    let fi: bool = room.get_precond().implies_condition(neighbor.get_precond());
                    let bi: bool = neighbor.get_precond().implies_condition(room.get_precond());
                    let dif: Option<Symbol> = room
                        .get_precond()
                        .single_symbol_difference(neighbor.get_precond());

                    (fi, bi, dif)
                };

                // Serves as a condition to
                let probability: f64 = self.rng.random::<f64>();

                // Connect rooms based on probability
                if forward_implies && backward_implies {
                    // If both rooms are on the same key level and if the probability condition has
                    // been met: a doorless edge will be placed.
                    if probability
                        < self
                            .constraints
                            .edge_graphify_probability(room_id, neighbor_id)
                    {
                        dungeon.borrow_mut().link(&r, &n);
                    }
                } else if let Some(dif) = difference {
                    // Set the symbol difference as condition for the new bidirectional edge
                    // between the two rooms either if the symbol is a switch state or if the
                    // probability condition has been met
                    if dif.is_switch_state()
                        || probability
                            < self
                                .constraints
                                .edge_graphify_probability(room_id, neighbor_id)
                    {
                        dungeon.borrow_mut().link_conditionally(&r, &n, &Some(dif));
                    }
                }
            }
        }

        Ok(())
    }

    /// Places one progression key in each level preceding the final level.
    ///
    /// Key value `n` is placed in bucket `n`, before the region requiring it.
    /// Shuffles candidates, then sorts by descending intensity to prefer
    /// higher-intensity eligible rooms while randomizing ties.
    ///
    /// A room must be itemless and approved by the item-placement constraint.
    /// Does not fall back to an earlier key level if placement fails.
    ///
    /// # Errors
    ///
    /// Returns [`MZGeneratorError::PlacingKeysFailed`] if a level has no
    /// eligible room.
    ///
    /// # Panics
    ///
    /// Panics if the mapping has no level buckets, a room reference has expired,
    /// borrows conflict, or an item-placement query panics.
    fn place_keys(&mut self, levels: &mut KeyLevelRoomMapping) -> Result<(), MZGeneratorError> {
        // Place one key per key level
        for key in 0..levels.key_count() - 1 {
            // Shuffle each room before sorting by intensity as to avoid accidentally prefering
            // the first room with the same intensity in the list
            let mut rooms: Vec<Rc<RefCell<Room>>> = levels
                .get_rooms(key)
                .iter()
                .map(|w| w.upgrade().unwrap())
                .collect();
            rooms.shuffle(&mut self.rng);
            rooms.sort_by(|r1, r2| Self::cmp_intensity(r1, r2));

            let key_symbol: Symbol = Symbol::new(key as i32);
            let mut placed_key: bool = false;

            for r in &rooms {
                // Check whether the room can fit the key
                let mut room = r.borrow_mut();
                if room.get_item().is_none()
                    && self
                        .constraints
                        .room_can_fit_item(room.get_id(), &key_symbol)
                {
                    // Then place the key inside of it
                    room.set_item(Some(key_symbol));
                    placed_key = true;
                    break;
                }
            }

            // Failure if key couldn't be placed in the key level
            // Todo: Falback to previous key level, if key couldn't be placed?
            if !placed_key {
                return Err(MZGeneratorError::PlacingKeysFailed {
                    key_level: key,
                    room_count: rooms.len(),
                });
            }
        }

        Ok(())
    }

    /// Assigns intensity recursively within an accessible hierarchy branch.
    ///
    /// Applies multiplicative jitter to the incoming intensity. Descends into
    /// children whose conditions are implied by the current room's condition,
    /// passing the adjusted intensity plus one.
    ///
    /// Returns the highest assigned intensity in the visited branch.
    /// Assumes an acyclic hierarchy.
    ///
    /// # Panics
    ///
    /// Panics on conflicting room borrows.
    fn apply_intensity(&mut self, room: Rc<RefCell<Room>>, mut intensity: f64) -> f64 {
        // Multiply intensity with growth jitter formula, and set it as rooms intensity value:
        intensity *= 1.0 - INTENSITY_GROWTH_JITTER * 0.5
            + INTENSITY_GROWTH_JITTER * (self.rng.random::<f64>());
        {
            let mut room = room.borrow_mut();
            room.set_intensity(intensity);
        }

        // Recursively calculate intenstiy for the rooms children, on the same key level:
        let room = room.borrow();
        let mut max_intensity = intensity;
        for child in room.children() {
            if room
                .get_precond()
                .implies_condition(child.borrow().get_precond())
            {
                max_intensity =
                    max_intensity.max(self.apply_intensity(child.clone(), intensity + 1.0));
            }
        }

        // Return calculated maximum intensity between room and children, for intensity
        // propagations
        max_intensity
    }

    /// Rescales room intensities so that the positive maximum becomes `0.99`.
    ///
    /// Divides each intensity by the maximum and multiplies by `0.99`.
    /// Boss and goal overrides are applied later by [`Self::compute_intensity`].
    ///
    /// Assumes finite, nonnegative values with a positive maximum.
    /// A zero maximum is not handled separately and can produce `NaN`.
    ///
    /// # Panics
    ///
    /// Panics if no dungeon is stored, a room reference has expired, or borrows
    /// conflict.
    fn normalize_intensity(&self) {
        let dungeon = self.dungeon.as_ref().unwrap().borrow();
        let mut max_intensity: f64 = 0.0;
        let rooms: Vec<Rc<RefCell<Room>>> =
            dungeon.get_rooms().map(|w| w.upgrade().unwrap()).collect();

        for room in rooms.iter() {
            max_intensity = max_intensity.max(room.borrow().get_intensity());
        }
        for room in rooms.iter() {
            let intensity = room.borrow().get_intensity();
            // Cap each rooms intensity at 0.99
            room.borrow_mut()
                .set_intensity(intensity * 0.99 / max_intensity);
        }
    }

    /// Computes intensity across key levels, then applies boss and goal overrides.
    ///
    /// Starts each level from the accumulated previous maximum reduced by
    /// [`INTENSITY_EASE_OFF`]. Begins recursive assignment at rooms whose parents
    /// do not imply their access conditions, or at parentless rooms.
    ///
    /// Normalizes assigned intensities, sets the boss to `1.0`, and sets a
    /// separate goal to `0.0` when present.
    ///
    /// # Panics
    ///
    /// Panics if the dungeon or boss is absent, room references have expired,
    /// or required borrows conflict.
    fn compute_intensity(&mut self, levels: &mut KeyLevelRoomMapping) {
        let mut next_level_base_intensity: f64 = 0.0;

        // Calculate the intensity for each room per key level:
        for level in 0..levels.key_count() {
            let intensity: f64 = next_level_base_intensity * (1.0 - INTENSITY_EASE_OFF);
            let rooms: Vec<Rc<RefCell<Room>>> = levels
                .get_rooms(level)
                .iter()
                .map(|w| w.upgrade().unwrap())
                .collect();

            for r in rooms {
                {
                    // Checks if room is the root node of the current key level, for correct
                    // recursion and intensity propagation. Rooms with lower key levels have to
                    // be parents logically
                    let mut room = r.borrow_mut();
                    let parent: Option<Rc<RefCell<Room>>> = room.get_parent();
                    let precond: Condition = room.get_precond();
                    if let Some(p) = parent
                        && p.borrow().get_precond().implies_condition(precond)
                    {
                        continue;
                    };
                }

                // Recursive application of intensity, returns the highest calculated intensity
                // between rooms of the current key level. Will be apllied as minimal base
                // intensity to the next key level
                next_level_base_intensity =
                    next_level_base_intensity.max(self.apply_intensity(r.clone(), intensity));
            }
        }

        // Normalize the intensity within [0.0, 1.0)
        self.normalize_intensity();

        // Set the boss room intensity to 1.0 (highest possible intensity)
        let dungeon: &Rc<RefCell<D>> = self.dungeon.as_ref().unwrap();
        dungeon
            .borrow()
            .find_boss()
            .unwrap()
            .borrow_mut()
            .set_intensity(1.0);

        // Sets the goal room intensity to 0.0 (lowest intensity)
        let goal_room: Option<Rc<RefCell<Room>>> = dungeon.borrow().find_goal();
        if let Some(gr) = goal_room {
            gr.borrow_mut().set_intensity(0.0);
        }
    }

    /// Checks final acceptance rules and the existence of reverse connections.
    ///
    /// Runs the constraints' acceptance check first. Then verifies that every
    /// outgoing edge has an edge back from its destination.
    ///
    /// Does not compare requirements on reverse edges or independently verify
    /// key-and-switch solvability.
    ///
    /// # Errors
    ///
    /// Returns an error if no dungeon is stored, the constraints reject it,
    /// or a reverse connection is missing.
    ///
    /// # Panics
    ///
    /// Panics if an edge targets a missing room, room references have expired,
    /// borrows conflict, or the acceptance callback panics.
    fn check_acceptable(&self) -> Result<(), MZGeneratorError> {
        let dungeon: &Rc<RefCell<D>> = &self.grab_dungeon()?;

        if !self.constraints.is_acceptable(dungeon) {
            return Err(AcceptabilityCheckFailed::ConstraintCheckFailed(None).into());
        }

        // Edge sanity check:
        for r in dungeon.borrow().get_rooms() {
            let r_rc: Rc<RefCell<Room>> = r.upgrade().unwrap();
            let room = r_rc.borrow();
            let room_id: usize = room.get_id();

            for edge in room.get_edges() {
                let neighbor_id: usize = edge.get_target_room_id();
                let neighbor: Rc<RefCell<Room>> = dungeon.borrow().get_room(neighbor_id).unwrap();
                let back: Option<Edge> = neighbor.borrow().get_edge(room_id);

                if back.is_none() {
                    return Err(AcceptabilityCheckFailed::MissingBackEdge {
                        room_id,
                        neighbor_id,
                    }
                    .into());
                }
            }
        }

        Ok(())
    }

    /// Performs one full generation attempt, including local room-layout restarts.
    ///
    /// Creates a fresh dungeon and entrance, then grows the room tree.
    /// If room growth fails, reduces the rooms-per-lock target using
    /// `target * max_keys / (max_keys + 1)` and starts another layout.
    /// Random state and constraints state persist across these restarts.
    ///
    /// After room placement succeeds:
    ///
    /// 1. Places the boss and optional goal.
    /// 2. Places the optional switch and controlled connections.
    /// 3. Computes room intensities.
    /// 4. Places progression keys.
    /// 5. Verifies that the generated key count matches the configured count.
    /// 6. Adds connections beyond the initial tree.
    /// 7. Performs final acceptance and reverse-connection checks.
    ///
    /// # Errors
    ///
    /// Returns stage-specific errors, including
    /// [`PlacingRoomsFailed::RoomsPerLockZero`] when the adjusted room-growth
    /// target reaches zero. Failed stages may leave partial output stored.
    ///
    /// # Panics
    ///
    /// Does not catch panics from generation stages, callbacks, or conflicting
    /// borrows. Count arithmetic can panic on overflow when checks are enabled.
    fn try_generate(&mut self) -> Result<(), MZGeneratorError> {
        let mut levels: KeyLevelRoomMapping;
        let mut rooms_per_lock: usize = {
            let max_keys: usize = self.constraints.get_max_keys();
            let max_rooms: usize = self.constraints.get_max_rooms();
            if max_keys > 0 {
                max_rooms / max_keys
            } else {
                max_rooms
            }
        };

        loop {
            // Generate Dungeon and entrance, as well as key level overview
            self.dungeon = Some(Rc::new(RefCell::new(D::new())));
            levels = KeyLevelRoomMapping::new(self.constraints.get_max_keys());
            dungeon_print!(&self, "init_entrance_room...");
            self.init_entrance_room(&mut levels)?;

            // try and place rooms in the dungeon until max. capacity has been reached. Retry upon
            // failure.
            match self.place_rooms(&mut levels, rooms_per_lock) {
                Ok(_) => break,
                Err(e) => {
                    let max_keys: usize = self.constraints.get_max_keys();

                    dungeon_warn!(
                        &self,
                        "{}\nCould not place any more rooms! Expected Rooms per Lock {}",
                        e,
                        rooms_per_lock
                    );
                    rooms_per_lock = rooms_per_lock * max_keys / (max_keys + 1);
                    dungeon_warn!(&self, "rooms_per_lock is now: {}", rooms_per_lock);

                    if rooms_per_lock == 0 {
                        return Err(PlacingRoomsFailed::RoomsPerLockZero.into());
                    }

                    continue;
                }
            }
        }

        dungeon_print!(&self, "placing rooms...");
        self.place_boss_goal_rooms(&mut levels)?;
        dungeon_print!(&self, "success");
        dungeon_print!(&self, "placing switches...");
        self.place_switches()?;
        dungeon_print!(&self, "success");
        dungeon_print!(&self, "computing intensity...");
        self.compute_intensity(&mut levels);
        dungeon_print!(&self, "success");
        dungeon_print!(&self, "placing keys...");
        self.place_keys(&mut levels)?;
        dungeon_print!(&self, "sucess");

        let key_count: usize = levels.key_count() - 1;
        let max_keys: usize = self.constraints.get_max_keys();
        if key_count != max_keys {
            return Err(MZGeneratorError::KeyCountNotEqualToMaxKeys {
                key_count,
                max_keys,
            });
        }

        dungeon_print!(&self, "graphifying...");
        self.graphify()?;
        dungeon_print!(&self, "sucess");
        dungeon_print!(&self, "acceptability check...");
        self.check_acceptable()?;
        dungeon_print!(&self, "sucess");

        Ok(())
    }

    /// Returns whether room growth reserves a progression key for the boss.
    ///
    /// This reports the configuration flag, not the state of a generated
    /// boss connection.
    pub fn is_boss_room_locked(&self) -> bool {
        self.boss_room_locked
    }

    /// Sets whether room growth reserves a progression key for the boss.
    ///
    /// When enabled and keys are configured, room growth leaves the final key
    /// available for boss progression.
    ///
    /// Disabling this setting removes that reservation; it does not guarantee
    /// that the eventual boss connection has no key requirement.
    ///
    /// Does not modify an existing dungeon.
    pub fn set_boss_room_locked(&mut self, boss_room_locked: bool) {
        self.boss_room_locked = boss_room_locked;
    }

    /// Returns whether generation is configured to place a separate goal room.
    pub fn is_generate_goal(&self) -> bool {
        self.generate_goal
    }

    /// Sets whether generation places a separate goal room beyond the boss.
    ///
    /// When disabled, the boss room serves as the endpoint used when identifying
    /// the main hierarchy route.
    ///
    /// Does not modify an existing dungeon.
    pub fn set_generate_goal(&mut self, generate_goal: bool) {
        self.generate_goal = generate_goal;
    }
}

/// WIP: Formats a fixed message indicating that generator diagnostics are incomplete.
///
/// Does not inspect or display the seed, configuration, random state,
/// or stored dungeon.
impl<D, C> Debug for MZDungeonGenerator<D, C>
where
    D: Dungeon,
    C: ?Sized + DungeonConstraints<D>,
{
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "MZDungeonGenerator: Debug not fully implemented, check source code"
        )
    }
}
