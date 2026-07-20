// Std Libraries
use std::cell::RefCell;
use std::cmp::{Ordering, min};
use std::rc::{Rc, Weak};
use std::result::Result;

// External Crates
use rand::{
    Rng, SeedableRng,
    distr::{Distribution, weighted::WeightedIndex},
    rngs::SmallRng,
    seq::SliceRandom,
};

// Project Modules
use super::{
    Debug, Formatter, constraints::DungeonConstraints, dungeon_generator::DungeonGenerator,
    error::*,
};
use crate::{
    dungeon::{Condition, Dungeon, Edge, Room, SwitchState, Symbol},
    prelude::constants::symbols::*,
    utils::debug::*,
};

pub const MAX_RETRIES: i32 = 20;
pub const INTENSITY_GROWTH_JITTER: f64 = 0.1;
pub const INTENSITY_EASE_OFF: f64 = 0.2;

struct KeyLevelRoomMapping {
    map: Vec<Vec<Weak<RefCell<Room>>>>,
}

impl KeyLevelRoomMapping {
    fn new(max_keys: usize) -> Self {
        Self {
            map: Vec::with_capacity(max_keys),
        }
    }

    fn resize_to_key_level(&mut self, key_level: usize) {
        if key_level >= self.map.len() {
            self.map.resize_with(key_level + 1, Vec::new);
        }
    }

    fn len_at(&mut self, key_level: usize) -> usize {
        self.get_rooms_mut(key_level).len()
    }

    fn get_rooms(&mut self, key_level: usize) -> Vec<Weak<RefCell<Room>>> {
        self.resize_to_key_level(key_level);

        self.map[key_level].clone()
    }

    fn get_rooms_mut(&mut self, key_level: usize) -> &mut Vec<Weak<RefCell<Room>>> {
        self.resize_to_key_level(key_level);

        &mut self.map[key_level]
    }

    fn add_room(&mut self, key_level: usize, room: Weak<RefCell<Room>>) {
        self.get_rooms_mut(key_level).push(room)
    }

    fn key_count(&self) -> usize {
        self.map.len()
    }
}

pub struct MZDungeonGenerator<D, C>
where
    D: Dungeon,
    C: ?Sized + DungeonConstraints<D>,
{
    rng: SmallRng,
    #[allow(dead_code)]
    seed: u64,
    dungeon: Option<Rc<RefCell<D>>>,
    constraints: Box<C>,
    max_retries: i32,
    boss_room_locked: bool,
    generate_goal: bool,
    debug_print: bool,
    debug_warning: bool,
    debug_verbose: bool,
}

impl_generic_dungeon_debug!(
    <D, C>
    MZDungeonGenerator<D,C>
    where
        D: Dungeon,
        C: ?Sized + DungeonConstraints<D>,
);

impl<D, C> DungeonGenerator<D> for MZDungeonGenerator<D, C>
where
    D: Dungeon,
    C: ?Sized + DungeonConstraints<D>,
{
    fn generate(&mut self) -> Result<(), DungeonGeneratorError> {
        let mut attempt: i32 = 0;

        loop {
            match self.try_generate() {
                Ok(()) => return Ok(()),
                Err(e) => {
                    attempt += 1;

                    if attempt > self.max_retries {
                        let keys = self.constraints.get_max_keys();
                        let rooms = self.constraints.get_max_rooms();
                        let switches = self.constraints.get_max_switches();
                        //panic!("Max attempts reached generating a standard dungeon; Constraints: {keys} keys and {rooms} rooms\n{e}]");
                        dungeon_err!(&self, "{e}\nConstraints: {rooms} rooms, {keys} keys and {switches} switches.\nDungeon generator failed!");
                        return Err(MZGeneratorError::NoDungeonAvailable.into());
                    }

                    dungeon_warn!(
                        &self,
                        "{}\nAttempt: {}/{}\nRetrying dungeon generation...",
                        e,
                        attempt,
                        self.max_retries
                    );
                }
            }
        }
    }

    fn get_dungeon(&self) -> Result<Rc<RefCell<D>>, DungeonGeneratorError> {
        self.dungeon
            .as_ref()
            .cloned()
            .ok_or_else(|| MZGeneratorError::NoDungeonAvailable.into())
    }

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
    pub fn new(
        seed: u64, 
        constraints: Box<C>, 
        debug_print: bool, 
        debug_warning: bool, 
        debug_verbose: bool
    ) -> Self {
        Self {
            rng: SmallRng::seed_from_u64(seed),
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

    pub fn set_constraints(&mut self, constraints: Box<C>) {
        self.constraints = constraints;
    }

    pub fn set_max_retries(&mut self, max_retries: i32) {
        self.max_retries = max_retries;
    }

    fn grab_dungeon(&self) -> Result<Rc<RefCell<D>>, MZGeneratorError> {
        let dungeon = self
            .dungeon
            .as_ref()
            .ok_or(MZGeneratorError::NoDungeonAvailable)?
            .clone();

        Ok(dungeon)
    }

    #[allow(dead_code)]
    fn cmp_edge_count(r1: &Rc<RefCell<Room>>, r2: &Rc<RefCell<Room>>) -> Ordering {
        let c1: usize = r1.borrow().link_count();
        let c2: usize = r2.borrow().link_count();

        c1.partial_cmp(&c2).unwrap()
    }

    fn cmp_intensity(r1: &Rc<RefCell<Room>>, r2: &Rc<RefCell<Room>>) -> Ordering {
        let i1: f64 = r1.borrow().get_intensity();
        let i2: f64 = r2.borrow().get_intensity();

        i2.total_cmp(&i1)
    }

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
            let Some(parent) = boss_room.as_ref().unwrap().borrow_mut().get_parent()
            else {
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

    fn remove_boss_and_goal_from_list(&mut self, rooms: &mut Vec<Rc<RefCell<Room>>>) {
        rooms.retain(|r| {
            let room = r.borrow();

            !(room.is_goal() || room.is_boss())
        });
    }

    fn add_precond(&self, room: &Rc<RefCell<Room>>, cond: Condition) {
        let new_cond: Condition = room.borrow().get_precond().and_other(cond);
        room.borrow_mut().set_precond(new_cond);

        let children: Vec<Rc<RefCell<Room>>> = room.borrow().children().to_vec();
        for child in &children {
            self.add_precond(child, cond)
        }
    }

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

    /// Creates a Vector with the goal room as the first element, followed by every preceding
    /// parent room up to the goal. The reverse sequence of this vector represents the path from
    /// start to goal and with it the solution to the dungeon.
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

    fn place_switches(&mut self) -> Result<(), MZGeneratorError> {
        if self.constraints.get_max_switches() == 0 {
            return Ok(());
        }

        // Determine the dungeons solution
        let dungeon: Rc<RefCell<D>> = self.grab_dungeon()?;
        let mut solution: Vec<Rc<RefCell<Room>>> = self.get_solution_path();
        dungeon_print!(&self, "Solution path length: {}", solution.len());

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

    // Turn the generated Tree of rooms into a graph, by adding more edges between rooms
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

    /// Normalizes intensity within [0.0, 1.0), as to keep every rooms intensity value (and_other
    /// than the boss room) below 1.0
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

    pub fn is_boss_room_locked(&self) -> bool {
        self.boss_room_locked
    }

    pub fn set_boss_room_locked(&mut self, boss_room_locked: bool) {
        self.boss_room_locked = boss_room_locked;
    }

    pub fn is_generate_goal(&self) -> bool {
        self.generate_goal
    }

    pub fn set_generate_goal(&mut self, generate_goal: bool) {
        self.generate_goal = generate_goal;
    }
}

impl<D, C> Debug for MZDungeonGenerator<D, C>
where
    D: Dungeon,
    C: ?Sized + DungeonConstraints<D>,
{
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "MZDungeonGenerator: Debug not fully implemented, chekc source code"
        )
    }
}
