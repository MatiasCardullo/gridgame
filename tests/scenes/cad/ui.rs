use super::*;

#[test]
fn removing_and_readding_the_only_blueprint_section_is_safe() {
    let mut parameters = BuildingParameters::default();

    assert!(remove_blueprint_section(&mut parameters, 0));
    assert!(parameters.sections.is_empty());
    let mut state = CadSceneState {
        building_parameters: Some(parameters.clone()),
        ..CadSceneState::default()
    };
    assert!(advance_to_windows_step(&mut state).is_err());
    assert_eq!(
        try_add_blueprint_section(&mut parameters, FootprintSection::default()).unwrap(),
        0
    );
    assert_eq!(parameters.sections.len(), 1);
}

#[test]
fn copying_and_pasting_a_blueprint_section_duplicates_its_openings() {
    let opening = FacadeOpening {
        section_index: 0,
        edge_index: 0,
        floor: 0,
        offset: 1.0,
        width: 1.0,
        height: 2.0,
        sill: 0.0,
    };
    let mut parameters = BuildingParameters::default();
    parameters.doors.push(opening);
    parameters.windows.custom.push(opening);

    let clipboard = copy_blueprint_section(&parameters, 0).unwrap();
    assert_eq!(
        paste_blueprint_section(&mut parameters, &clipboard).unwrap(),
        1
    );

    assert_eq!(parameters.sections[1].floors, parameters.sections[0].floors);
    assert!(parameters.sections[1].x > parameters.sections[0].x);
    assert_eq!(parameters.doors[1].section_index, 1);
    assert_eq!(parameters.windows.custom[1].section_index, 1);
}

#[test]
fn blueprint_opening_tool_places_and_toggles_a_door_on_an_edge() {
    let mut state = CadSceneState {
        building_parameters: Some(BuildingParameters::default()),
        building_opening_tool: OpeningTool::Door,
        ..CadSceneState::default()
    };
    let opening = FacadeOpening {
        section_index: 0,
        edge_index: 0,
        floor: 0,
        offset: 2.0,
        width: 1.0,
        height: 1.2,
        sill: 0.9,
    };
    add_blueprint_opening(&mut state, opening);
    let doors = &state.building_parameters.as_ref().unwrap().doors;
    assert_eq!(doors.len(), 1);
    assert!((doors[0].offset - 1.5).abs() < 1e-5);
    assert_eq!(doors[0].height, 2.2);

    let second = FacadeOpening {
        offset: 3.5,
        ..opening
    };
    add_blueprint_opening(&mut state, second);
    assert_eq!(state.building_parameters.as_ref().unwrap().doors.len(), 2);

    add_blueprint_opening(&mut state, opening);
    assert_eq!(state.building_parameters.as_ref().unwrap().doors.len(), 1);
}

#[test]
fn door_tool_can_place_a_door_on_a_shared_section_edge() {
    let parameters = BuildingParameters {
        sections: vec![
            FootprintSection::default(),
            FootprintSection {
                x: 4.0,
                ..FootprintSection::default()
            },
        ],
        ..BuildingParameters::default()
    };
    let mapping = BlueprintMapping {
        center: Vec2::ZERO,
        scale: 10.0,
    };
    let opening = nearest_blueprint_edge(
        &parameters,
        mapping,
        mapping.to_screen([2.0, 0.0]),
        1.0,
        OpeningTool::Door,
        0,
    )
    .unwrap();
    let mut state = CadSceneState {
        building_parameters: Some(parameters),
        building_opening_tool: OpeningTool::Door,
        ..CadSceneState::default()
    };
    add_blueprint_opening(&mut state, opening);
    assert_eq!(state.building_parameters.as_ref().unwrap().doors.len(), 1);
    assert_eq!(opening.section_index, 0);
    assert_eq!(opening.edge_index, 1);
}

#[test]
fn custom_window_uses_selected_floor_and_configured_dimensions() {
    let mut parameters = BuildingParameters {
        sections: vec![FootprintSection {
            floors: 2,
            ..FootprintSection::default()
        }],
        ..BuildingParameters::default()
    };
    parameters.windows.mode = WindowMode::Custom;
    parameters.windows.width = 1.5;
    parameters.windows.height = 1.4;
    parameters.windows.sill = 0.8;
    let mut state = CadSceneState {
        building_parameters: Some(parameters),
        building_opening_tool: OpeningTool::Window,
        building_selected_floor: 1,
        ..CadSceneState::default()
    };
    add_blueprint_opening(
        &mut state,
        FacadeOpening {
            section_index: 0,
            edge_index: 0,
            floor: 0,
            offset: 2.0,
            width: 1.0,
            height: 1.0,
            sill: 0.5,
        },
    );
    let window = state.building_parameters.as_ref().unwrap().windows.custom[0];
    assert_eq!(window.floor, 1);
    assert_eq!(window.width, 1.5);
    assert_eq!(window.height, 1.4);
    assert_eq!(window.sill, 0.8);
    assert_eq!(
        preview_window_openings(state.building_parameters.as_ref().unwrap()),
        vec![window]
    );
}

#[test]
fn blueprint_floor_selection_matches_section_ranges() {
    let section = FootprintSection {
        start_floor: 2,
        floors: 2,
        ..FootprintSection::default()
    };

    assert!(!section_contains_blueprint_floor(&section, 1));
    assert!(section_contains_blueprint_floor(&section, 2));
    assert!(section_contains_blueprint_floor(&section, 3));
    assert!(!section_contains_blueprint_floor(&section, 4));
}

#[test]
fn moving_a_section_shifts_its_openings_by_the_same_floor_offset() {
    let opening = FacadeOpening {
        section_index: 0,
        edge_index: 0,
        floor: 1,
        offset: 1.0,
        width: 1.0,
        height: 1.0,
        sill: 0.5,
    };
    let mut parameters = BuildingParameters {
        sections: vec![FootprintSection {
            floors: 3,
            ..FootprintSection::default()
        }],
        windows: crate::core::building_generator::WindowSettings {
            mode: WindowMode::Custom,
            custom: vec![FacadeOpening {
                floor: 2,
                ..opening
            }],
            ..crate::core::building_generator::WindowSettings::default()
        },
        doors: vec![opening],
        ..BuildingParameters::default()
    };
    parameters.sections[0].start_floor = 2;

    shift_section_openings(&mut parameters, 0, 0, 2, 3);

    assert_eq!(parameters.doors[0].floor, 3);
    assert_eq!(parameters.windows.custom[0].floor, 4);
}

#[test]
fn window_settings_are_clamped_to_section_width_and_floor_height() {
    let mut parameters = BuildingParameters {
        sections: vec![FootprintSection {
            width: 2.5,
            ..FootprintSection::default()
        }],
        floor_height: 3.2,
        windows: crate::core::building_generator::WindowSettings {
            mode: WindowMode::Custom,
            spacing: 3.0,
            width: 4.0,
            height: 3.0,
            sill: 0.9,
            custom: vec![FacadeOpening {
                section_index: 0,
                edge_index: 0,
                floor: 0,
                offset: 0.0,
                width: 4.0,
                height: 3.0,
                sill: 0.9,
            }],
        },
        ..BuildingParameters::default()
    };
    clamp_window_settings_to_sections(&mut parameters);
    assert_eq!(parameters.windows.width, 2.5);
    assert_eq!(parameters.windows.spacing, 1.25);
    assert!((parameters.windows.height - 2.3).abs() < 0.001);
    let opening = parameters.windows.custom[0];
    assert_eq!(opening.width, 2.5);
    assert!((opening.height - 2.3).abs() < 0.001);
}

#[test]
fn upper_floor_openings_target_the_taller_side_of_a_shared_edge() {
    let parameters = BuildingParameters {
        sections: vec![
            FootprintSection::default(),
            FootprintSection {
                x: 4.0,
                floors: 3,
                ..FootprintSection::default()
            },
        ],
        ..BuildingParameters::default()
    };
    let mapping = BlueprintMapping {
        center: Vec2::ZERO,
        scale: 10.0,
    };
    let opening = nearest_blueprint_edge(
        &parameters,
        mapping,
        mapping.to_screen([2.0, 0.0]),
        1.0,
        OpeningTool::Door,
        1,
    )
    .unwrap();
    assert_eq!(opening.section_index, 1);
    assert_eq!(opening.floor, 1);
    assert!(roof_access_door_supported(
        &parameters,
        opening.section_index,
        opening.edge_index,
        opening.floor,
    ));
}

#[test]
fn blueprint_point_hit_testing_handles_inside_and_outside_points() {
    let polygon = [
        vec2(0.0, 0.0),
        vec2(10.0, 0.0),
        vec2(10.0, 10.0),
        vec2(0.0, 10.0),
    ];
    assert!(point_in_polygon(vec2(5.0, 5.0), &polygon));
    assert!(!point_in_polygon(vec2(12.0, 5.0), &polygon));
    assert_eq!(
        point_segment_distance(vec2(5.0, 2.0), vec2(0.0, 0.0), vec2(10.0, 0.0)),
        (2.0, 0.5)
    );
}

#[test]
fn every_footprint_edge_is_a_resize_target() {
    let section = FootprintSection::default();
    let mapping = BlueprintMapping {
        center: Vec2::ZERO,
        scale: 10.0,
    };
    for (edge_index, point) in [
        vec2(0.0, -20.0),
        vec2(20.0, 0.0),
        vec2(0.0, 20.0),
        vec2(-20.0, 0.0),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(
            nearest_section_edge(&section, mapping, point, 1.0).map(|(_, index, _)| index),
            Some(edge_index)
        );
    }
}

#[test]
fn building_action_button_grids_stay_inside_controls() {
    for width in [164.0, 480.0] {
        let controls = Rect::new(100.0, 20.0, width, 400.0);
        let columns = if width >= 240.0 { 4 } else { 2 };
        for index in 0..4 {
            let rect = button_grid_rect(controls, 0.0, index, columns, 4.0, 28.0);
            assert!(rect.x >= controls.x);
            assert!(rect.x + rect.w <= controls.x + controls.w + 0.001);
        }
        assert!(button_grid_height(4, columns, 28.0, 4.0) >= 28.0);
    }
}

#[test]
fn generator_step_navigation_uses_the_bottom_right_anchor() {
    let controls = Rect::new(500.0, 80.0, 460.0, 600.0);
    let navigation = generator_step_navigation_rect(controls);
    assert_eq!(navigation.x + navigation.w, controls.x + controls.w);
    assert_eq!(navigation.y + navigation.h, controls.y + controls.h - 8.0);
}

#[test]
fn adjacent_section_placement_uses_edges_on_the_selected_floor() {
    let parameters = BuildingParameters {
        sections: vec![
            FootprintSection {
                width: 8.0,
                depth: 8.0,
                floors: 6,
                ..FootprintSection::default()
            },
            FootprintSection {
                x: 6.0,
                width: 4.0,
                depth: 4.0,
                start_floor: 3,
                floors: 2,
                ..FootprintSection::default()
            },
        ],
        ..BuildingParameters::default()
    };
    let mapping = BlueprintMapping {
        center: Vec2::ZERO,
        scale: 10.0,
    };
    let shared_edge_point = mapping.to_screen([4.0, 0.0]);

    assert_eq!(
        nearest_blueprint_perimeter_edge(&parameters, mapping, shared_edge_point, 1.0, 0)
            .map(|(edge, _)| edge.section_index),
        Some(0)
    );
    assert_eq!(
        nearest_blueprint_perimeter_edge(&parameters, mapping, shared_edge_point, 1.0, 3),
        None
    );
}

#[test]
fn adding_a_section_succeeds_when_other_neighbors_are_on_disjoint_floor_ranges() {
    let mut parameters = BuildingParameters {
        sections: vec![
            FootprintSection {
                width: 8.0,
                depth: 8.0,
                floors: 6,
                ..FootprintSection::default()
            },
            FootprintSection {
                x: 6.0,
                width: 4.0,
                depth: 4.0,
                floors: 3,
                ..FootprintSection::default()
            },
            FootprintSection {
                x: 6.0,
                width: 4.0,
                depth: 4.0,
                start_floor: 3,
                floors: 3,
                ..FootprintSection::default()
            },
        ],
        ..BuildingParameters::default()
    };
    let source = perimeter_edges_for_floor(&parameters, 0)
        .unwrap()
        .into_iter()
        .find(|edge| edge.section_index == 0 && edge.edge_index == 3)
        .unwrap();
    let (mut attached, _, _, _, _) =
        create_attached_section(FootprintShape::Rectangle, source).unwrap();
    attached.start_floor = 0;

    assert!(try_add_blueprint_section(&mut parameters, attached).is_ok());
    assert_eq!(parameters.sections.len(), 4);
}

#[test]
fn shift_selection_toggles_sections_and_keeps_primary_selection_synced() {
    let mut primary_selection = Some(0);
    let mut selected_sections = Vec::new();

    toggle_blueprint_section_selection(&mut primary_selection, &mut selected_sections, 1);
    assert_eq!(selected_sections, vec![0, 1]);
    assert_eq!(primary_selection, Some(1));

    toggle_blueprint_section_selection(&mut primary_selection, &mut selected_sections, 0);
    assert_eq!(selected_sections, vec![1]);
    assert_eq!(primary_selection, Some(1));

    toggle_blueprint_section_selection(&mut primary_selection, &mut selected_sections, 1);
    assert!(selected_sections.is_empty());
    assert_eq!(primary_selection, None);
}

#[test]
fn blueprint_transform_tools_can_be_selected_and_toggled_off() {
    let mut active_tool = BlueprintTransformTool::None;

    toggle_blueprint_transform_tool(&mut active_tool, BlueprintTransformTool::Move);
    assert_eq!(active_tool, BlueprintTransformTool::Move);
    toggle_blueprint_transform_tool(&mut active_tool, BlueprintTransformTool::Move);
    assert_eq!(active_tool, BlueprintTransformTool::None);
    toggle_blueprint_transform_tool(&mut active_tool, BlueprintTransformTool::Resize);
    assert_eq!(active_tool, BlueprintTransformTool::Resize);
}

#[test]
fn blueprint_rulers_start_at_zero_and_label_interval_multiples() {
    for interval_meters in [1.0, 2.0, 5.0, 10.0, 20.0] {
        assert_eq!(blueprint_ruler_value(0, interval_meters), 0.0);
        assert_eq!(
            blueprint_ruler_value(5, interval_meters),
            interval_meters * 5.0
        );
    }
}

#[test]
fn blueprint_grid_intervals_expand_as_zoom_scale_decreases() {
    assert_eq!(blueprint_grid_interval_meters(30.0), 1.0);
    assert_eq!(blueprint_grid_interval_meters(15.0), 2.0);
    assert_eq!(blueprint_grid_interval_meters(8.0), 5.0);
    assert_eq!(blueprint_grid_interval_meters(3.0), 10.0);
    assert_eq!(blueprint_grid_interval_meters(1.0), 20.0);

    let area = Rect::new(0.0, 0.0, 450.0, 620.0);
    assert!((blueprint_minimum_scale(area) * 500.0 - 620.0).abs() < 0.001);
}

#[test]
fn blueprint_auto_fit_centers_and_fits_resized_sections() {
    let parameters = BuildingParameters {
        sections: vec![FootprintSection {
            width: 120.0,
            depth: 80.0,
            ..FootprintSection::default()
        }],
        ..BuildingParameters::default()
    };
    let canvas = Rect::new(50.0, 40.0, 500.0, 400.0);
    let mapping = blueprint_mapping(&parameters, canvas);
    let points = footprint_section_points(&parameters.sections[0]);
    let screen_points = points
        .iter()
        .map(|&point| mapping.to_screen(point))
        .collect::<Vec<_>>();
    assert!(screen_points.iter().all(|point| {
        point.x >= canvas.x
            && point.x <= canvas.x + canvas.w
            && point.y >= canvas.y
            && point.y <= canvas.y + canvas.h
    }));
    let center = mapping.to_screen([0.0, 0.0]);
    assert!((center.x - (canvas.x + canvas.w * 0.5)).abs() < 0.001);
    assert!((center.y - (canvas.y + canvas.h * 0.5)).abs() < 0.001);
}

#[test]
fn blueprint_zoom_is_incremental_and_keeps_the_cursor_world_point_fixed() {
    let mapping = BlueprintMapping {
        center: vec2(120.0, 340.0),
        scale: 24.0,
    };
    let cursor = vec2(250.0, 180.0);
    let world_point = mapping.to_world(cursor);
    let zoomed = zoom_blueprint_mapping(mapping, cursor, 1.0, 1.0);
    assert!(zoomed.scale > mapping.scale);
    assert!(zoomed.scale < mapping.scale * 1.02);
    assert!(zoomed.to_screen(world_point).distance(cursor) < 0.001);
}

#[test]
fn blueprint_drag_moves_resizes_and_rotates_selected_sections() {
    let mut parameters = BuildingParameters::default();
    let mapping = BlueprintMapping {
        center: Vec2::ZERO,
        scale: 1.0,
    };
    update_blueprint_drag(
        &mut parameters,
        Some(BlueprintDrag::Move {
            section_index: 0,
            start: [0.0, 0.0],
            origin: [0.0, 0.0],
        }),
        mapping,
        vec2(1.24, -2.24),
    );
    assert_eq!(parameters.sections[0].x, 1.0);
    assert_eq!(parameters.sections[0].z, -2.0);

    update_blueprint_drag(
        &mut parameters,
        Some(BlueprintDrag::Resize {
            section_index: 0,
            start: [2.0, -2.0],
            width: 4.0,
            depth: 4.0,
            rotation_degrees: 0.0,
            center: [1.0, -2.0],
            outward: [1.0, 0.0],
            resize_width: true,
        }),
        mapping,
        vec2(2.75, -1.25),
    );
    assert_eq!(parameters.sections[0].width, 5.0);
    assert_eq!(parameters.sections[0].depth, 4.0);
    assert_eq!(parameters.sections[0].x, 1.5);

    update_blueprint_drag(
        &mut parameters,
        Some(BlueprintDrag::Rotate {
            section_index: 0,
            start_angle: 0.0,
            rotation_degrees: 0.0,
        }),
        mapping,
        vec2(1.5, -1.0),
    );
    assert_eq!(parameters.sections[0].rotation_degrees, 90.0);
}

#[test]
fn resizing_a_rectangle_snaps_its_edge_to_a_nearby_section() {
    let mut parameters = BuildingParameters {
        sections: vec![
            FootprintSection {
                width: 4.5,
                x: 0.25,
                ..FootprintSection::default()
            },
            FootprintSection {
                x: 4.25,
                ..FootprintSection::default()
            },
        ],
        ..BuildingParameters::default()
    };

    snap_resized_rectangle_to_adjacent_edge(&mut parameters, 0, vec2(1.0, 0.0), true, 4.0, 0.5);

    assert!((parameters.sections[0].width - 4.25).abs() < 0.001);
    assert!((parameters.sections[0].x - 0.125).abs() < 0.001);
    assert!(perimeter_edges(&parameters).is_ok());
}

#[test]
fn blueprint_snap_ignores_sections_on_other_floor_ranges() {
    let mut parameters = BuildingParameters {
        sections: vec![
            FootprintSection {
                floors: 2,
                ..FootprintSection::default()
            },
            FootprintSection {
                x: 4.5,
                start_floor: 3,
                floors: 1,
                ..FootprintSection::default()
            },
        ],
        ..BuildingParameters::default()
    };

    assert!(!snap_section_to_nearest_shared_edge(
        &mut parameters,
        1,
        1.0
    ));
    assert_eq!(parameters.sections[1].x, 4.5);

    parameters.sections[1].start_floor = 1;
    assert!(snap_section_to_nearest_shared_edge(&mut parameters, 1, 1.0));
    assert_eq!(parameters.sections[1].x, 4.0);
}

#[test]
fn blueprint_drag_draws_a_snapped_rectangle() {
    let mut parameters = BuildingParameters::default();
    update_blueprint_drag(
        &mut parameters,
        Some(BlueprintDrag::Place {
            shape: FootprintShape::Rectangle,
            start: [-2.0, -1.0],
            section_index: 0,
        }),
        BlueprintMapping {
            center: Vec2::ZERO,
            scale: 1.0,
        },
        vec2(2.0, 1.0),
    );
    let section = &parameters.sections[0];
    assert_eq!([section.x, section.z], [0.0, 0.0]);
    assert_eq!([section.width, section.depth], [8.0, 4.0]);
}

#[test]
fn drawing_a_hexagon_keeps_its_dimensions_proportional() {
    let mut parameters = BuildingParameters {
        sections: vec![FootprintSection {
            shape: FootprintShape::Hexagon,
            ..FootprintSection::default()
        }],
        ..BuildingParameters::default()
    };
    update_blueprint_drag(
        &mut parameters,
        Some(BlueprintDrag::Place {
            shape: FootprintShape::Hexagon,
            start: [0.0, 0.0],
            section_index: 0,
        }),
        BlueprintMapping {
            center: Vec2::ZERO,
            scale: 1.0,
        },
        vec2(5.0, 3.0),
    );
    assert_eq!(parameters.sections[0].width, parameters.sections[0].depth);
}

#[test]
fn attached_sections_share_the_clicked_edge_and_resize_outward() {
    let parameters = BuildingParameters::default();
    let source = perimeter_edges(&parameters).unwrap()[0];
    for (shape, expected_edges) in [
        (FootprintShape::Rectangle, 6),
        (FootprintShape::Triangle, 5),
        (FootprintShape::Hexagon, 8),
    ] {
        let (section, edge_index, width_unit, depth_unit, resize_depth) =
            create_attached_section(shape, source).unwrap();
        if shape == FootprintShape::Hexagon {
            assert_eq!(section.width, section.depth);
        }
        let base_width = section.width;
        let base_depth = section.depth;
        let mut attached = parameters.clone();
        attached.sections.push(section);
        assert_eq!(perimeter_edges(&attached).unwrap().len(), expected_edges);

        let start = [
            (source.start[0] + source.end[0]) * 0.5,
            (source.start[1] + source.end[1]) * 0.5,
        ];
        let direction =
            (Vec2::from_array(source.end) - Vec2::from_array(source.start)).normalize_or_zero();
        let outward = vec2(direction.y, -direction.x);
        update_blueprint_drag(
            &mut attached,
            Some(BlueprintDrag::PlaceAdjacent {
                start,
                section_index: 1,
                source,
                edge_index,
                base_width,
                base_depth,
                width_unit,
                depth_unit,
                resize_depth,
            }),
            BlueprintMapping {
                center: Vec2::ZERO,
                scale: 1.0,
            },
            vec2(start[0], start[1]) + outward * 5.0,
        );
        assert_eq!(perimeter_edges(&attached).unwrap().len(), expected_edges);
        if shape == FootprintShape::Hexagon {
            assert_eq!(attached.sections[1].width, attached.sections[1].depth);
        } else if shape == FootprintShape::Triangle {
            assert!(
                (attached.sections[1].depth - attached.sections[1].width * 3.0_f32.sqrt() * 0.5)
                    .abs()
                    < 0.001
            );
        }
    }
}

#[test]
fn attached_hexagons_remain_regular_on_every_rectangle_edge() {
    let parameters = BuildingParameters::default();
    for source in perimeter_edges(&parameters).unwrap() {
        let (section, edge_index, _, _, _) =
            create_attached_section(FootprintShape::Hexagon, source).unwrap();
        assert!((section.width - section.depth).abs() < 0.001);
        let mut attached = parameters.clone();
        attached.sections.push(section);
        assert_eq!(perimeter_edges(&attached).unwrap().len(), 8);
        let section_points = footprint_section_points(&attached.sections[1]);
        let edge_start = Vec2::from_array(section_points[edge_index]);
        let edge_end = Vec2::from_array(section_points[(edge_index + 1) % section_points.len()]);
        assert!((edge_start.distance(edge_end) - source.length).abs() < 0.001);
    }
}

#[test]
fn attached_triangles_keep_equilateral_proportions_on_every_rectangle_edge() {
    let parameters = BuildingParameters::default();
    for source in perimeter_edges(&parameters).unwrap() {
        let (section, edge_index, _, _, _) =
            create_attached_section(FootprintShape::Triangle, source).unwrap();
        assert!((section.depth - section.width * 3.0_f32.sqrt() * 0.5).abs() < 0.001);
        let mut attached = parameters.clone();
        attached.sections.push(section);
        assert_eq!(perimeter_edges(&attached).unwrap().len(), 5);
        let points = footprint_section_points(&attached.sections[1]);
        let start = Vec2::from_array(points[edge_index]);
        let end = Vec2::from_array(points[(edge_index + 1) % points.len()]);
        assert!((start.distance(end) - source.length).abs() < 0.001);
    }
}

#[test]
fn overlapping_sections_snap_to_a_complete_shared_edge() {
    let mut parameters = BuildingParameters {
        sections: vec![
            FootprintSection::default(),
            FootprintSection {
                x: 1.0,
                ..FootprintSection::default()
            },
        ],
        ..BuildingParameters::default()
    };
    assert!(perimeter_edges(&parameters).is_err());
    assert!(snap_section_to_nearest_shared_edge(&mut parameters, 1, 5.0));
    assert_eq!(perimeter_edges(&parameters).unwrap().len(), 6);
    assert!((parameters.sections[1].x - 4.0).abs() < 0.001);
}

#[test]
fn sections_with_partial_edge_lengths_snap_together() {
    let mut parameters = BuildingParameters {
        sections: vec![
            FootprintSection::default(),
            FootprintSection {
                x: 6.0,
                depth: 2.0,
                ..FootprintSection::default()
            },
        ],
        ..BuildingParameters::default()
    };

    assert!(snap_section_to_nearest_shared_edge(&mut parameters, 1, 2.0));

    assert!((parameters.sections[1].x - 4.0).abs() < 0.001);
    assert_eq!(perimeter_edges(&parameters).unwrap().len(), 8);
}

#[test]
fn adding_an_overlapping_section_is_rejected() {
    let mut parameters = BuildingParameters::default();
    let result = try_add_blueprint_section(
        &mut parameters,
        FootprintSection {
            x: 1.0,
            ..FootprintSection::default()
        },
    );
    assert!(result.is_err());
    assert_eq!(parameters.sections.len(), 1);
}

#[test]
fn dragging_a_section_cannot_leave_it_overlapping_another() {
    let mut parameters = BuildingParameters {
        sections: vec![
            FootprintSection::default(),
            FootprintSection {
                x: 8.0,
                ..FootprintSection::default()
            },
        ],
        ..BuildingParameters::default()
    };
    let mapping = BlueprintMapping {
        center: Vec2::ZERO,
        scale: 30.0,
    };
    update_blueprint_drag(
        &mut parameters,
        Some(BlueprintDrag::Move {
            section_index: 1,
            start: [8.0, 0.0],
            origin: [8.0, 0.0],
        }),
        mapping,
        vec2(30.0, 0.0),
    );
    assert!((parameters.sections[1].x - 8.0).abs() < 0.001);
    assert!(perimeter_edges(&parameters).is_ok());
}

#[test]
fn dragging_a_section_snaps_to_a_shorter_adjacent_edge() {
    let mut parameters = BuildingParameters {
        sections: vec![
            FootprintSection::default(),
            FootprintSection {
                x: 4.25,
                depth: 2.0,
                ..FootprintSection::default()
            },
        ],
        ..BuildingParameters::default()
    };
    let mapping = BlueprintMapping {
        center: Vec2::ZERO,
        scale: 30.0,
    };

    update_blueprint_drag(
        &mut parameters,
        Some(BlueprintDrag::Move {
            section_index: 1,
            start: [4.25, 0.0],
            origin: [4.25, 0.0],
        }),
        mapping,
        vec2(135.0, 0.0),
    );

    assert!((parameters.sections[1].x - 4.0).abs() < 0.001);
    assert!(perimeter_edges(&parameters).is_ok());
}

#[test]
fn attached_rectangle_can_resize_beyond_one_hundred_meters() {
    let mut parameters = BuildingParameters::default();
    parameters.sections[0].x = 240.0;
    parameters.sections[0].z = -110.0;
    parameters.sections[0].width = 300.0;
    parameters.sections[0].rotation_degrees = 37.0;
    let source = perimeter_edges(&parameters).unwrap()[0];
    let (section, edge_index, width_unit, depth_unit, resize_depth) =
        create_attached_section(FootprintShape::Rectangle, source).unwrap();
    let section_index = try_add_blueprint_section(&mut parameters, section).unwrap();
    let start = (Vec2::from_array(source.start) + Vec2::from_array(source.end)) * 0.5;
    let direction =
        (Vec2::from_array(source.end) - Vec2::from_array(source.start)).normalize_or_zero();
    let outward = vec2(direction.y, -direction.x);
    let base_width = parameters.sections[section_index].width;
    let base_depth = parameters.sections[section_index].depth;
    update_blueprint_drag(
        &mut parameters,
        Some(BlueprintDrag::PlaceAdjacent {
            start: [start.x, start.y],
            section_index,
            source,
            edge_index,
            base_width,
            base_depth,
            width_unit,
            depth_unit,
            resize_depth,
        }),
        BlueprintMapping {
            center: Vec2::ZERO,
            scale: 1.0,
        },
        start + outward * 150.0,
    );
    assert!(parameters.sections[section_index].depth > 100.0);
    assert!(perimeter_edges(&parameters).is_ok());
}

#[test]
fn next_requires_doors_and_back_returns_to_footprint_editing() {
    let mut state = CadSceneState {
        building_parameters: Some(BuildingParameters::default()),
        ..CadSceneState::default()
    };
    assert!(advance_to_windows_step(&mut state).is_err());
    assert_eq!(
        state.building_generator_step,
        BuildingGeneratorStep::Footprint
    );
    state
        .building_parameters
        .as_mut()
        .unwrap()
        .sections
        .push(FootprintSection {
            x: 4.0,
            ..FootprintSection::default()
        });
    assert!(advance_to_windows_step(&mut state).is_err());

    state
        .building_parameters
        .as_mut()
        .unwrap()
        .doors
        .push(FacadeOpening {
            section_index: 0,
            edge_index: 0,
            floor: 0,
            offset: 1.0,
            width: 1.0,
            height: 2.2,
            sill: 0.0,
        });
    state
        .building_parameters
        .as_mut()
        .unwrap()
        .doors
        .push(FacadeOpening {
            section_index: 1,
            edge_index: 3,
            floor: 0,
            offset: 1.0,
            width: 1.0,
            height: 2.2,
            sill: 0.0,
        });
    advance_to_windows_step(&mut state).unwrap();
    assert_eq!(
        state.building_generator_step,
        BuildingGeneratorStep::Windows
    );
    return_to_footprint_step(
        &mut state.building_generator_step,
        &mut state.building_opening_tool,
        &mut state.building_pending_shape,
        &mut state.building_blueprint_drag,
        &mut state.building_blueprint_view,
        true,
        &mut state.building_asset_name_focused,
        &mut state.building_asset_name_selected,
    );
    assert_eq!(
        state.building_generator_step,
        BuildingGeneratorStep::Footprint
    );
}

#[test]
fn window_step_preview_shows_spaced_windows_and_hides_door_overlaps() {
    let mut parameters = BuildingParameters::default();
    parameters.doors.push(FacadeOpening {
        section_index: 0,
        edge_index: 0,
        floor: 0,
        offset: 0.25,
        width: 1.0,
        height: 2.2,
        sill: 0.0,
    });
    let windows = preview_window_openings(&parameters);
    assert_eq!(windows.len(), 4);
    assert!(
        windows
            .iter()
            .all(|window| window.section_index == 0 && window.floor == 0)
    );
    assert!(
        windows
            .iter()
            .any(|window| window.edge_index == 0 && window.offset > 1.0)
    );
}
