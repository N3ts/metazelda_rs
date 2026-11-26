use super::*;
use crate::dungeon::implementations::MZDungeon;

/// Verifies that ordinary room, key, and switch counts are retained.
#[test]
fn ordinary_configuration_preserves_counts() {
    const MAX_ROOMS: usize = 30;
    const MAX_KEYS: usize = 3;
    const MAX_SWITCHES: usize = 1;
    const GRAPHIFICATION_PROBABILITY: f64 = 0.2;
    let constraints = CountConstraints::new(
        MAX_ROOMS,
        MAX_KEYS,
        MAX_SWITCHES,
        GRAPHIFICATION_PROBABILITY,
    );

    assert_eq!(
        <CountConstraints as DungeonConstraints<MZDungeon>>::get_max_rooms(&constraints),
        MAX_ROOMS
    );
    assert_eq!(
        <CountConstraints as DungeonConstraints<MZDungeon>>::get_max_keys(&constraints),
        MAX_KEYS
    );
    assert_eq!(
        <CountConstraints as DungeonConstraints<MZDungeon>>::get_max_switches(&constraints),
        MAX_SWITCHES
    );
}

/// Checks key-count adjustment at the integer half-room threshold for odd and even room counts.
#[test]
fn constructor_adjusts_keys_at_the_integer_half_room_threshold() {
    let key_count_cases = [
        (2, 0, 0),
        (2, 1, 0),
        (9, 3, 3),
        (9, 4, 3),
        (10, 4, 4),
        (10, 5, 4),
        (10, 100, 4),
    ];

    for (rooms, requested_keys, expected_keys) in key_count_cases {
        let constraints = CountConstraints::new(rooms, requested_keys, 0, 0.2);

        assert_eq!(
            constraints.max_keys, expected_keys,
            "Unexpected adjusted key count!\nRooms: {rooms}, Requested keys: {requested_keys}"
        );
    }
}

/// Checks that finite connection probabilities are clamped to the inclusive unit interval.
#[test]
fn finite_connection_probabilities_are_clamped() {
    let probability_cases = [(-0.5, 0.0), (0.0, 0.0), (0.2, 0.2), (1.0, 1.0), (1.5, 1.0)];

    for (requested, expected) in probability_cases {
        let constraints = CountConstraints::new(30, 3, 0, requested);

        assert_eq!(
            <CountConstraints as DungeonConstraints<MZDungeon>>::edge_graphify_probability(
                &constraints,
                0,
                1
            ),
            expected,
            "Unexpected connection probability!\nRequested probability: {requested}"
        );
    }
}

/// Checks stable unique coordinate IDs, reverse lookups, and the entrance at the origin.
#[test]
fn coordinates_retain_unique_ids_and_round_trip() {
    let mut constraints = CountConstraints::new(30, 3, 0, 0.2);
    let mut ids = std::collections::HashSet::new();

    let coordinates = [(0, 0), (-1, 0), (1, -1), (0, -2)];

    for (x, y) in coordinates {
        let position = Vector2i::new(x, y);
        let id = constraints.get_room_id(position);

        assert!(
            ids.insert(id),
            "Assigned the same ID to different coordinates!"
        );
        assert_eq!(
            constraints.get_room_id(position),
            id,
            "Room ID changed for existing coordinates!"
        );
        assert_eq!(constraints.get_room_coords(id), position);
        assert_eq!(
            <CountConstraints as DungeonConstraints<MZDungeon>>::get_coords(&constraints, id),
            vec![position]
        );
    }

    let entrance = <CountConstraints as DungeonConstraints<MZDungeon>>::initial_rooms(&constraints);

    assert_eq!(entrance.len(), 1);
    assert_eq!(constraints.get_room_coords(entrance[0]), Vector2i::ZERO);
}

/// Checks coordinate eligibility and cardinal adjacency at the boundary and inside the permitted region.
#[test]
fn grid_boundary_and_adjacency_respect_the_permitted_region() {
    let mut constraints = CountConstraints::new(30, 3, 0, 0.2);
    let boundary_cases = [(-10, 0, true), (10, -1, true), (0, 1, false)];

    for (x, y, expected) in boundary_cases {
        assert_eq!(
            constraints.valid_room_coords(&Vector2i::new(x, y)),
            expected
        );
    }

    // The boundary excludes the southern neighbor; interior rooms allow all four.
    let boundary_neighbors = vec![
        Vector2i::new(0, -1),
        Vector2i::new(1, 0),
        Vector2i::new(-1, 0),
    ];
    let interior_neighbors = vec![
        Vector2i::new(0, -2),
        Vector2i::new(1, -1),
        Vector2i::ZERO,
        Vector2i::new(-1, -1),
    ];
    let cases = [
        (Vector2i::ZERO, boundary_neighbors),
        (Vector2i::new(0, -1), interior_neighbors),
    ];

    for (position, expected) in cases {
        let id = constraints.get_room_id(position);
        let neighbors = <CountConstraints as DungeonConstraints<MZDungeon>>::get_adjacent_rooms(
            &mut constraints,
            id,
            0,
        );

        assert!(
            neighbors.iter().all(|(weight, _)| *weight == 1.0),
            "Unexpected adjacency weight!"
        );
        assert_eq!(
            neighbors
                .into_iter()
                .map(|(_, id)| constraints.get_room_coords(id))
                .collect::<Vec<_>>(),
            expected
        );
    }
}
