use super::*;
use godot::prelude::{Rect2i, Vector2i};
use implementations::MZDungeon;

/// Creates a single-cell room for data-structure tests.
fn room(id: usize, x: i32, y: i32, item: Option<i32>) -> Rc<RefCell<Room>> {
    Rc::new(RefCell::new(Room::new_from_coords(
        id,
        Vector2i::new(x, y),
        None,
        item.map(Symbol::new),
        Condition::new(),
    )))
}

//
// Rooms and Space
//

/// Checks missing lookups, shared storage, counts, and removal of an isolated room.
#[test]
fn rooms_can_be_added_retrieved_and_removed() {
    let mut dungeon = MZDungeon::new();
    assert_eq!(dungeon.room_count(), 0);
    assert!(dungeon.get_room(7).is_none());

    let stored = room(7, 0, 0, Some(0));

    dungeon.add_room(Rc::clone(&stored));

    assert!(Rc::ptr_eq(&stored, &dungeon.get_room(7).unwrap()));
    assert_eq!(dungeon.room_count(), 1);
    assert_eq!(dungeon.get_item_count(), 1);

    let (parent, children, item) = dungeon.remove_room(7);
    assert!(parent.is_none());
    assert!(children.is_empty());
    assert_eq!(item.map(|s| s.get_value()), Some(0));
    assert!(dungeon.get_room(7).is_none());
    assert_eq!(dungeon.room_count(), 0);
    assert_eq!(dungeon.get_item_count(), 0);

    let (parent, children, item) = dungeon.remove_room(7);
    assert!(
        parent.is_none() && children.is_empty() && item.is_none(),
        "Removing an absent room returned relationships!"
    );
}

/// Checks directed and bidirectional linking, requirement replacement, and unlinking.
#[test]
fn connections_preserve_direction_and_requirements() {
    let mut dungeon = MZDungeon::new();
    let first = room(7, 0, 0, None);
    let second = room(9, 1, 0, None);

    let rooms = [&first, &second];

    for room in rooms {
        dungeon.add_room(Rc::clone(room));
    }

    dungeon.link_one_way(&first, &second);
    assert!(first.borrow().get_edge(9).is_some());
    assert!(second.borrow().get_edge(7).is_none());

    dungeon.link_conditionally(&first, &second, &Some(Symbol::new(0)));
    let directed_connections = [(&first, 9), (&second, 7)];

    for (source, target) in directed_connections {
        assert_eq!(
            source
                .borrow()
                .get_edge(target)
                .unwrap()
                .get_symbol()
                .map(|s| s.get_value()),
            Some(0)
        );
        assert_eq!(
            source.borrow().link_count(),
            1,
            "Updating a connection created duplicate edges!"
        );
    }

    dungeon.unlink_one_way(&first, &second);
    assert!(first.borrow().get_edge(9).is_none());
    assert!(second.borrow().get_edge(7).is_some());

    dungeon.link(&first, &second);
    assert!(first.borrow().get_edge(9).unwrap().get_symbol().is_none());
    assert!(second.borrow().get_edge(7).unwrap().get_symbol().is_none());

    dungeon.unlink(&first, &second);
    dungeon.unlink(&first, &second);
    assert_eq!(first.borrow().link_count(), 0);
    assert_eq!(second.borrow().link_count(), 0);
}

/// Verifies that removing a middle room detaches its hierarchy and incoming edges.
#[test]
fn removal_detaches_parent_children_and_incoming_connections() {
    let mut dungeon = MZDungeon::new();
    let parent = room(7, 0, 0, Some(START));
    let middle = room(9, 1, 0, Some(0));
    let child = room(11, 2, 0, None);

    let rooms = [&parent, &middle, &child];

    for room in rooms {
        dungeon.add_room(Rc::clone(room));
    }

    parent.borrow_mut().add_child(Rc::clone(&middle));
    middle.borrow_mut().set_parent(Some(Rc::downgrade(&parent)));
    middle.borrow_mut().add_child(Rc::clone(&child));
    child.borrow_mut().set_parent(Some(Rc::downgrade(&middle)));

    dungeon.link(&parent, &middle);
    dungeon.link(&middle, &child);

    let (former_parent, former_children, item) = dungeon.remove_room(9);
    assert!(Rc::ptr_eq(&former_parent.unwrap(), &parent));
    assert_eq!(former_children.len(), 1);
    assert!(Rc::ptr_eq(&former_children[0], &child));
    assert_eq!(item.map(|s| s.get_value()), Some(0));
    assert!(parent.borrow().children().is_empty());
    assert!(child.borrow_mut().get_parent().is_none());
    assert!(middle.borrow_mut().get_parent().is_none());
    assert!(middle.borrow().children().is_empty());

    let remaining_rooms = [&parent, &child];

    for room in remaining_rooms {
        assert!(room.borrow().get_edge(9).is_none());
    }
    assert_eq!(dungeon.room_count(), 2);
    assert_eq!(dungeon.get_item_count(), 1);
}

/// Checks that a deep clone uses independent rooms and rebuilds internal hierarchy references.
#[test]
fn deep_clone_preserves_structure_without_sharing_rooms() {
    let mut dungeon = MZDungeon::new();
    let parent = room(7, 0, 0, Some(START));
    let child = room(9, 1, 0, Some(0));

    parent.borrow_mut().add_child(Rc::clone(&child));
    child.borrow_mut().set_parent(Some(Rc::downgrade(&parent)));

    let rooms = [&parent, &child];

    for room in rooms {
        dungeon.add_room(Rc::clone(room));
    }

    dungeon.link_conditionally(&parent, &child, &Some(Symbol::new(0)));

    let mut dungeon_copy = dungeon.clone();
    let copied_parent = dungeon_copy.get_room(7).unwrap();
    let copied_child = dungeon_copy.get_room(9).unwrap();
    assert!(!Rc::ptr_eq(&parent, &copied_parent));
    assert!(!Rc::ptr_eq(&child, &copied_child));
    assert!(Rc::ptr_eq(
        &copied_parent.borrow().children()[0],
        &copied_child
    ));
    assert!(Rc::ptr_eq(
        &copied_child.borrow_mut().get_parent().unwrap(),
        &copied_parent
    ));
    assert_eq!(
        copied_parent
            .borrow()
            .get_edge(9)
            .unwrap()
            .get_symbol()
            .map(|s| s.get_value()),
        Some(0)
    );

    copied_child.borrow_mut().set_intensity(0.75);
    assert_eq!(child.borrow().get_intensity(), 0.0);

    dungeon_copy.remove_room(9);
    assert_eq!(dungeon.room_count(), 2);
    assert_eq!(parent.borrow().children().len(), 1);
    assert!(parent.borrow().get_edge(9).is_some());
}

/// Checks spatial measurements across insertion, removal, and insertion after recalculation.
#[test]
fn spatial_measurements_update_after_room_changes() {
    let mut dungeon = MZDungeon::new();
    let rooms = [
        room(7, 0, 0, None),
        room(9, 2, 3, None),
        room(11, -1, 1, None),
    ];

    for room in rooms {
        dungeon.add_room(room);
    }

    assert_eq!(
        dungeon.get_extent_bounds(),
        Rect2i::new(Vector2i::new(-1, 0), Vector2i::new(4, 4))
    );
    assert_eq!(dungeon.get_manhattan_diameter(), 5);

    dungeon.remove_room(9);
    assert_eq!(
        dungeon.get_extent_bounds(),
        Rect2i::new(Vector2i::new(-1, 0), Vector2i::new(2, 2))
    );
    assert_eq!(dungeon.get_manhattan_diameter(), 2);

    dungeon.add_room(room(13, 4, -2, None));
    assert_eq!(dungeon.get_manhattan_diameter(), 8);

    dungeon.remove_room(7);
    dungeon.remove_room(11);
    dungeon.remove_room(13);
    assert_eq!(dungeon.get_manhattan_diameter(), 0);

    dungeon.add_room(room(17, 20, 30, None));
    assert_eq!(dungeon.get_manhattan_diameter(), 0);
}

//
// Symbols
//

/// Checks unrestricted defaults and construction from key and switch requirements.
#[test]
fn condition_constructors_preserve_key_and_switch_requirements() {
    let default_conditions = [Condition::new(), Condition::default()];

    for condition in default_conditions {
        assert_eq!(condition.get_key_level(), 0);
        assert!(condition.get_switch_state() == SwitchState::Either);
    }

    for i in 0..=25 {
        let (key, level) = (i, i + 1);
        let condition = Condition::new_from_symbol(Symbol::new(key));

        assert_eq!(condition.get_key_level(), level);
        assert!(condition.get_switch_state() == SwitchState::Either);
    }

    let symbol_states = [(SWITCH_ON, SwitchState::On), (SWITCH_OFF, SwitchState::Off)];
    for (symbol, state) in symbol_states {
        let from_symbol = Condition::new_from_symbol(Symbol::new(symbol));
        let from_state = Condition::new_from_switch_state(state);

        assert_eq!(from_symbol.get_key_level(), 0);
        assert!(
            from_symbol == from_state,
            "Switch condition constructors disagree!"
        );
    }
}

/// Verifies that added keys retain the highest level and switch symbols replace the state.
#[test]
fn adding_symbols_preserves_keys_and_replaces_switch_requirements() {
    let original = Condition::new_from_symbol(Symbol::new(2));
    let combined = original
        .and_symbol(Symbol::new(0))
        .and_symbol(Symbol::new(SWITCH_ON));
    assert_eq!(combined.get_key_level(), 3);
    assert!(combined.get_switch_state() == SwitchState::On);

    let replaced = combined.and_symbol(Symbol::new(SWITCH_OFF));
    assert_eq!(replaced.get_key_level(), 3);
    assert!(replaced.get_switch_state() == SwitchState::Off);
    assert!(
        original.get_switch_state() == SwitchState::Either,
        "Combining symbols changed the original condition!"
    );
}

/// Verifies that an Either receiver adopts the incoming switch state and retains the
/// greater key level.
#[test]
fn combining_conditions_adopts_incoming_switch_state_when_current_is_either() {
    let switch_states = [SwitchState::Either, SwitchState::On, SwitchState::Off];

    for state in switch_states {
        let key_level_cases = [(2, 0, 3), (0, 2, 3)];

        for (current_key, incoming_key, expected_level) in key_level_cases {
            let current = Condition::new_from_symbol(Symbol::new(current_key));
            let incoming = Condition::new_from_symbol(Symbol::new(incoming_key))
                .and_other(Condition::new_from_switch_state(state));
            let combined = current.and_other(incoming);

            assert!(
                combined.get_switch_state() == state,
                "Either receiver did not adopt the incoming switch requirement!"
            );
            assert_eq!(combined.get_key_level(), expected_level);
            assert!(
                current.get_switch_state() == SwitchState::Either,
                "Combining conditions changed the original receiver!"
            );
            assert_eq!(current.get_key_level(), current_key + 1);
            assert!(incoming.get_switch_state() == state);
            assert_eq!(incoming.get_key_level(), incoming_key + 1);
        }
    }
}

/// Checks implication across ordered key levels and all pairs of switch requirements.
#[test]
fn condition_implication_respects_key_levels_and_switch_states() {
    let keys = [(0, 0, true), (2, 0, true), (0, 2, false)];
    for (available_key, required_key, expected) in keys {
        let available = Condition::new_from_symbol(Symbol::new(available_key));
        let required = Condition::new_from_symbol(Symbol::new(required_key));

        assert_eq!(available.implies_condition(required), expected);
        assert_eq!(
            available.implies_symbol(Symbol::new(required_key)),
            expected
        );
        assert!(available.implies_condition(Condition::new()));
    }

    let source_states = [SwitchState::Either, SwitchState::On, SwitchState::Off];
    for source in source_states {
        let target_states = [SwitchState::Either, SwitchState::On, SwitchState::Off];
        for target in target_states {
            let condition = Condition::new_from_switch_state(source);
            let expected = target == SwitchState::Either || source == target;

            assert_eq!(
                condition.implies_condition(Condition::new_from_switch_state(target)),
                expected
            );

            if let Some(symbol) = target.to_symbol() {
                assert_eq!(condition.implies_symbol(symbol), expected);
            }
        }
    }
}

/// Checks symmetric single-symbol differences, including nonconsecutive keys and incompatible states.
#[test]
fn condition_difference_identifies_only_a_single_requirement_component() {
    let unrestricted = Condition::new();
    let key_a = Condition::new_from_symbol(Symbol::new(0));
    let key_c = Condition::new_from_symbol(Symbol::new(2));
    let on = Condition::new_from_switch_state(SwitchState::On);
    let off = Condition::new_from_switch_state(SwitchState::Off);
    let test_values = [
        (unrestricted, unrestricted, None),
        (unrestricted, key_a, Some(0)),
        (key_a, key_c, Some(2)),
        (unrestricted, on, Some(SWITCH_ON)),
        (unrestricted, off, Some(SWITCH_OFF)),
        (on, off, None),
        (key_a, on, None),
    ];

    for (first, second, expected) in test_values {
        let operand_orders = [(first, second), (second, first)];

        for (left, right) in operand_orders {
            assert_eq!(
                left.single_symbol_difference(right).map(|s| s.get_value()),
                expected,
                "Unexpected single-symbol difference!"
            );
        }
    }
}

/// Checks switch inversion and conversion to traversal-requirement symbols.
#[test]
fn switch_states_invert_and_convert_to_symbols() {
    let test_values = [
        (SwitchState::Either, SwitchState::Either, None),
        (SwitchState::On, SwitchState::Off, Some(SWITCH_ON)),
        (SwitchState::Off, SwitchState::On, Some(SWITCH_OFF)),
    ];
    for (state, inverted, symbol) in test_values {
        assert!(
            state.invert() == inverted,
            "Unexpected inverted switch state!"
        );
        assert!(state.invert().invert() == state);
        assert_eq!(state.to_symbol().map(|s| s.get_value()), symbol);
    }
}

/// Checks alphabetic key names, numeric fallback names, and display formatting.
#[test]
fn symbols_name_keys_and_numeric_fallbacks() {
    let test_values = [(0, "A"), (1, "B"), (25, "Z"), (26, "26"), (-7, "-7")];
    for (value, expected) in test_values {
        let symbol = Symbol::new(value);

        assert_eq!(symbol.get_value(), value);
        assert_eq!(symbol.get_name(), expected);
        assert_eq!(symbol.to_string(), expected);
        assert!(
            !symbol.is_start()
                && !symbol.is_boss()
                && !symbol.is_goal()
                && !symbol.is_switch()
                && !symbol.is_switch_state(),
            "Ordinary symbol classified as a special marker!"
        );
    }
}

/// Checks the names and mutually exclusive classifications of all special markers.
#[test]
fn symbols_classify_special_markers() {
    let special_symbols = [
        (START, "Start"),
        (BOSS, "Boss"),
        (GOAL, "Goal"),
        (SWITCH, "SW"),
        (SWITCH_ON, "ON"),
        (SWITCH_OFF, "OFF"),
    ];

    for (value, name) in special_symbols {
        let symbol = Symbol::new(value);
        assert_eq!(symbol.get_name(), name);
        assert_eq!(symbol.to_string(), name);
        assert_eq!(symbol.is_start(), value == START);
        assert_eq!(symbol.is_boss(), value == BOSS);
        assert_eq!(symbol.is_goal(), value == GOAL);
        assert_eq!(symbol.is_switch(), value == SWITCH);
        assert_eq!(
            symbol.is_switch_state(),
            value == SWITCH_ON || value == SWITCH_OFF
        );
        assert!(symbol == symbol.clone(), "Cloning changed the symbol!");
    }
}
