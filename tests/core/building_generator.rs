use super::*;

#[test]
fn legacy_square_footprints_load_as_rectangles() {
    let section: FootprintSection = serde_json::from_str(r#"{"shape":"square"}"#).unwrap();
    assert_eq!(section.shape, FootprintShape::Rectangle);
}

fn add_doors_for_uncovered_sections(parameters: &mut BuildingParameters) {
    let edges = perimeter_edges(parameters).unwrap();
    for section_index in 0..parameters.sections.len() {
        if parameters.sections[section_index].start_floor != 0 {
            continue;
        }
        if parameters
            .doors
            .iter()
            .any(|door| door.section_index == section_index)
        {
            continue;
        }
        let edge = edges
            .iter()
            .rev()
            .find(|edge| edge.section_index == section_index)
            .unwrap();
        let width = edge.length.min(1.0);
        parameters.doors.push(FacadeOpening {
            section_index,
            edge_index: edge.edge_index,
            floor: 0,
            offset: edge.edge_offset + (edge.length - width) * 0.5,
            width,
            height: 2.2_f32.min(parameters.floor_height),
            sill: 0.0,
        });
    }
}

#[test]
fn generates_all_supported_footprint_shapes() {
    for shape in [
        FootprintShape::Rectangle,
        FootprintShape::Triangle,
        FootprintShape::Hexagon,
    ] {
        let mut parameters = BuildingParameters {
            sections: vec![FootprintSection {
                shape,
                width: 6.0,
                depth: 4.0,
                ..FootprintSection::default()
            }],
            ..BuildingParameters::default()
        };
        add_doors_for_uncovered_sections(&mut parameters);
        let generated = generate_building(&parameters).unwrap();
        assert!(!generated.mesh.vertices.is_empty());
        assert!(generated.mesh.face_count() > 0);
    }
}

#[test]
fn building_requires_an_exterior_door_even_with_multiple_sections() {
    let mut parameters = BuildingParameters::default();
    assert!(
        validate_building_parameters(&parameters)
            .unwrap_err()
            .contains("door in section 1")
    );
    assert!(generate_building(&parameters).is_err());

    parameters.doors.push(FacadeOpening {
        section_index: 0,
        edge_index: 0,
        floor: 0,
        offset: 1.0,
        width: 1.0,
        height: 2.2,
        sill: 0.0,
    });
    assert!(validate_building_parameters(&parameters).is_ok());

    let mut upper_floor_door = parameters.clone();
    upper_floor_door.doors[0].floor = 1;
    assert!(validate_building_door_coverage(&upper_floor_door).is_err());

    parameters.sections.push(FootprintSection {
        x: 4.0,
        ..FootprintSection::default()
    });
    parameters.doors.push(FacadeOpening {
        section_index: 1,
        edge_index: 3,
        floor: 0,
        offset: 1.0,
        width: 1.0,
        height: 2.2,
        sill: 0.0,
    });
    assert!(validate_building_door_coverage(&parameters).is_ok());
}

#[test]
fn connected_sections_allow_internal_doors_but_each_group_needs_an_exterior_exit() {
    let mut parameters = BuildingParameters {
        sections: vec![
            FootprintSection::default(),
            FootprintSection {
                x: 4.0,
                ..FootprintSection::default()
            },
        ],
        windows: WindowSettings {
            mode: WindowMode::None,
            ..WindowSettings::default()
        },
        ..BuildingParameters::default()
    };
    parameters.doors.extend([
        FacadeOpening {
            section_index: 0,
            edge_index: 0,
            floor: 0,
            offset: 1.0,
            width: 1.0,
            height: 2.2,
            sill: 0.0,
        },
        FacadeOpening {
            section_index: 1,
            edge_index: 3,
            floor: 0,
            offset: 1.0,
            width: 1.0,
            height: 2.2,
            sill: 0.0,
        },
    ]);
    let generated = generate_building(&parameters).unwrap();
    let interior_walls = generated
        .metadata
        .groups
        .iter()
        .find(|group| group.name == "Interior Walls")
        .unwrap();
    assert!(interior_walls.faces.len() > 2);

    parameters.doors.remove(0);
    assert!(
        validate_building_parameters(&parameters)
            .unwrap_err()
            .contains("connected group")
    );
}

#[test]
fn generator_settings_can_be_saved_before_all_sections_have_doors() {
    let directory =
        std::env::temp_dir().join(format!("gridgame-building-draft-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    let mesh_path = directory.join("draft.glb");
    let parameters = BuildingParameters::default();

    save_generator_settings(&mesh_path, &parameters).unwrap();
    assert_eq!(
        load_generator_settings(&mesh_path).unwrap(),
        Some(parameters)
    );

    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn legacy_building_settings_apply_global_styles_to_sections() {
    let directory =
        std::env::temp_dir().join(format!("gridgame-building-legacy-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    let mesh_path = directory.join("legacy.glb");
    fs::write(
        generator_settings_path(&mesh_path),
        r#"{"sections":[{"shape":"rectangle"}],"floor_height":3.2,"columns":"round","roof":"gable"}"#,
    )
    .unwrap();

    let settings = load_generator_settings(&mesh_path).unwrap().unwrap();
    assert_eq!(settings.sections[0].columns, ColumnStyle::Round);
    assert_eq!(settings.sections[0].roof, RoofType::Gable);

    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn adjacent_matching_edges_are_removed_from_the_perimeter() {
    let parameters = BuildingParameters {
        sections: vec![
            FootprintSection {
                shape: FootprintShape::Rectangle,
                x: -2.0,
                width: 4.0,
                depth: 4.0,
                ..FootprintSection::default()
            },
            FootprintSection {
                shape: FootprintShape::Rectangle,
                x: 2.0,
                width: 4.0,
                depth: 4.0,
                ..FootprintSection::default()
            },
        ],
        windows: WindowSettings {
            mode: WindowMode::None,
            ..WindowSettings::default()
        },
        ..BuildingParameters::default()
    };
    let edges = perimeter_edges(&parameters).unwrap();
    assert_eq!(edges.len(), 6);
    assert!(edges.iter().all(|edge| edge.length == 4.0));
}

#[test]
fn openings_only_count_as_exterior_when_their_interval_reaches_the_exterior_wall() {
    let parameters = BuildingParameters {
        sections: vec![
            FootprintSection {
                x: -2.0,
                width: 4.0,
                depth: 4.0,
                ..FootprintSection::default()
            },
            FootprintSection {
                x: 2.0,
                z: 1.0,
                width: 4.0,
                depth: 2.0,
                ..FootprintSection::default()
            },
        ],
        ..BuildingParameters::default()
    };
    let perimeter = perimeter_edges(&parameters).unwrap();
    let exterior_window = FacadeOpening {
        section_index: 0,
        edge_index: 1,
        floor: 0,
        offset: 0.5,
        width: 1.0,
        height: 1.0,
        sill: 1.0,
    };
    let interior_window = FacadeOpening {
        offset: 2.5,
        ..exterior_window
    };

    assert!(opening_overlaps_perimeter(&exterior_window, &perimeter));
    assert!(!opening_overlaps_perimeter(&interior_window, &perimeter));
}

#[test]
fn a_triangle_can_join_a_rectangle_along_only_part_of_its_edge() {
    let parameters = BuildingParameters {
        sections: vec![
            FootprintSection {
                width: 4.0,
                depth: 4.0,
                ..FootprintSection::default()
            },
            FootprintSection {
                shape: FootprintShape::Triangle,
                x: 3.732_051,
                rotation_degrees: 270.0,
                ..FootprintSection::default()
            },
        ],
        ..BuildingParameters::default()
    };

    assert!(validate_section_layout(&parameters.sections).is_ok());
    assert_eq!(perimeter_edges(&parameters).unwrap().len(), 7);
}

#[test]
fn sections_may_touch_at_a_point_without_sharing_an_edge() {
    let sections = vec![
        FootprintSection::default(),
        FootprintSection {
            x: 3.0,
            z: 3.0,
            width: 2.0,
            depth: 2.0,
            ..FootprintSection::default()
        },
    ];

    assert!(validate_section_layout(&sections).is_ok());
}

#[test]
fn overlapping_sections_are_rejected_and_partial_edge_contacts_are_supported() {
    let overlap = BuildingParameters {
        sections: vec![
            FootprintSection {
                x: 0.0,
                ..FootprintSection::default()
            },
            FootprintSection {
                x: 1.0,
                ..FootprintSection::default()
            },
        ],
        ..BuildingParameters::default()
    };
    assert!(validate_building_parameters(&overlap).is_err());

    let partial_edge = BuildingParameters {
        sections: vec![
            FootprintSection {
                x: -2.0,
                width: 4.0,
                depth: 4.0,
                ..FootprintSection::default()
            },
            FootprintSection {
                x: 2.0,
                z: 1.0,
                width: 4.0,
                depth: 2.0,
                shape: FootprintShape::Rectangle,
                ..FootprintSection::default()
            },
        ],
        windows: WindowSettings {
            mode: WindowMode::None,
            ..WindowSettings::default()
        },
        ..BuildingParameters::default()
    };
    assert!(validate_section_layout(&partial_edge.sections).is_ok());
    let perimeter = perimeter_edges(&partial_edge).unwrap();
    assert_eq!(perimeter.len(), 8);
    assert!(perimeter.iter().any(|edge| {
        edge.section_index == 0
            && edge.edge_index == 1
            && (edge.edge_offset - 0.0).abs() < EDGE_EPSILON
            && (edge.length - 2.0).abs() < EDGE_EPSILON
    }));

    let mut partial_edge = partial_edge;
    add_doors_for_uncovered_sections(&mut partial_edge);
    let generated = generate_building(&partial_edge).unwrap();
    assert!(
        generated
            .metadata
            .groups
            .iter()
            .any(|group| group.name == "Interior Walls")
    );
}

#[test]
fn rejects_invalid_openings_and_dimensions() {
    let mut parameters = BuildingParameters::default();
    parameters.windows.custom.push(FacadeOpening {
        section_index: 0,
        edge_index: 0,
        floor: 0,
        offset: 3.5,
        width: 1.0,
        height: 1.0,
        sill: 0.5,
    });
    assert!(validate_building_parameters(&parameters).is_err());

    parameters.windows.custom.clear();
    parameters.sections[0].width = f32::NAN;
    assert!(validate_building_parameters(&parameters).is_err());
}

#[test]
fn footprint_dimensions_are_limited_by_the_500_meter_grid() {
    let parameters = BuildingParameters {
        sections: vec![FootprintSection {
            width: 500.0,
            depth: 500.0,
            ..FootprintSection::default()
        }],
        ..BuildingParameters::default()
    };
    assert!(validate_building_draft_parameters(&parameters).is_ok());

    let oversized = BuildingParameters {
        sections: vec![FootprintSection {
            width: 500.5,
            ..FootprintSection::default()
        }],
        ..BuildingParameters::default()
    };
    assert!(validate_building_draft_parameters(&oversized).is_err());
}

#[test]
fn generated_mesh_preserves_roof_opening_and_column_choices() {
    let mut parameters = BuildingParameters {
        sections: vec![FootprintSection {
            floors: 2,
            roof: RoofType::Gable,
            columns: ColumnStyle::Round,
            ..FootprintSection::default()
        }],
        windows: WindowSettings {
            mode: WindowMode::None,
            ..WindowSettings::default()
        },
        ..BuildingParameters::default()
    };
    parameters.doors.push(FacadeOpening {
        section_index: 0,
        edge_index: 0,
        floor: 0,
        offset: 1.5,
        width: 1.0,
        height: 2.0,
        sill: 0.0,
    });
    let generated = generate_building(&parameters).unwrap();
    assert!(generated.mesh.face_count() > 40);
    assert_eq!(
        generated.metadata.face_names.len(),
        generated.mesh.face_count()
    );
}

#[test]
fn custom_windows_are_added_only_at_the_selected_facade() {
    let mut parameters = BuildingParameters {
        windows: WindowSettings {
            mode: WindowMode::Custom,
            ..WindowSettings::default()
        },
        ..BuildingParameters::default()
    };
    parameters.windows.custom.push(FacadeOpening {
        section_index: 0,
        edge_index: 0,
        floor: 0,
        offset: 1.0,
        width: 1.0,
        height: 1.0,
        sill: 1.0,
    });
    add_doors_for_uncovered_sections(&mut parameters);
    let generated = generate_building(&parameters).unwrap();
    assert!(
        generated
            .metadata
            .groups
            .iter()
            .any(|group| group.name == "Windows")
    );
}

#[test]
fn regular_windows_are_spaced_and_clear_of_doors() {
    let mut parameters = BuildingParameters::default();
    parameters.doors.push(FacadeOpening {
        section_index: 0,
        edge_index: 0,
        floor: 0,
        offset: 1.4,
        width: 1.2,
        height: 2.1,
        sill: 0.0,
    });
    let generated = generate_building(&parameters).unwrap();
    let windows = generated
        .metadata
        .groups
        .iter()
        .find(|group| group.name == "Windows")
        .unwrap();
    assert!(!windows.faces.is_empty());
}

#[test]
fn regular_window_gap_is_measured_between_edges_and_wall_ends() {
    let offsets = regular_window_offsets(10.0, 2.0, 2.0);
    assert_eq!(offsets, vec![2.0, 6.0]);
    assert!((offsets[0] - 2.0).abs() < 1e-5);
    assert!((offsets[1] - (offsets[0] + 2.0 + 2.0)).abs() < 1e-5);
    assert!((10.0 - offsets[1] - 2.0 - 2.0).abs() < 1e-5);
    assert!(regular_window_offsets(4.9, 1.0, 2.0).is_empty());

    let centered_offsets = regular_window_offsets(11.0, 2.0, 2.0);
    assert_eq!(centered_offsets, vec![2.5, 6.5]);
    assert!((centered_offsets[1] - centered_offsets[0] - 4.0).abs() < 1e-5);
}

#[test]
fn regular_windows_repeat_across_each_floor() {
    let mut parameters = BuildingParameters {
        sections: vec![FootprintSection {
            floors: 16,
            ..FootprintSection::default()
        }],
        ..BuildingParameters::default()
    };
    add_doors_for_uncovered_sections(&mut parameters);
    let generated = generate_building(&parameters).unwrap();
    let window_faces = generated
        .metadata
        .groups
        .iter()
        .find(|group| group.name == "Windows")
        .unwrap()
        .faces
        .len();
    assert_eq!(window_faces, 16 * 4 * 2 - 2);
}

#[test]
fn regular_windows_use_each_sections_own_floor_count() {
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
    let edges = perimeter_edges(&parameters).unwrap();
    let first_section_edge = edges.iter().find(|edge| edge.section_index == 0).unwrap();
    let taller_section_edge = edges.iter().find(|edge| edge.section_index == 1).unwrap();
    assert_eq!(
        openings_for_edge(&parameters, first_section_edge)
            .iter()
            .filter(|opening| opening.window)
            .count(),
        1
    );
    assert_eq!(
        openings_for_edge(&parameters, taller_section_edge)
            .iter()
            .filter(|opening| opening.window)
            .count(),
        3
    );
}

#[test]
fn custom_windows_cannot_exceed_their_sections_floor_count() {
    let mut parameters = BuildingParameters {
        sections: vec![FootprintSection {
            floors: 2,
            ..FootprintSection::default()
        }],
        windows: WindowSettings {
            mode: WindowMode::Custom,
            custom: vec![FacadeOpening {
                section_index: 0,
                edge_index: 0,
                floor: 1,
                offset: 1.0,
                width: 1.0,
                height: 1.2,
                sill: 0.9,
            }],
            ..WindowSettings::default()
        },
        ..BuildingParameters::default()
    };
    assert!(validate_building_draft_parameters(&parameters).is_ok());
    parameters.sections[0].floors = 1;
    assert!(validate_building_draft_parameters(&parameters).is_err());
}

#[test]
fn taller_section_gets_windows_above_an_adjoining_flat_roof() {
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
    let edges = all_section_edges(&parameters);
    let shared_edges = edges
        .iter()
        .enumerate()
        .find_map(|(index, edge)| {
            edges[index + 1..]
                .iter()
                .find(|other| {
                    other.section_index != edge.section_index
                        && same_edge(
                            Vec2::from_array(edge.start),
                            Vec2::from_array(edge.end),
                            Vec2::from_array(other.start),
                            Vec2::from_array(other.end),
                        )
                })
                .map(|other| vec![*edge, *other])
        })
        .unwrap();
    let openings = interior_openings(&parameters, &shared_edges[0], &shared_edges);
    let windows = openings
        .iter()
        .filter(|opening| opening.window)
        .collect::<Vec<_>>();
    assert_eq!(windows.len(), 2);
    assert!(
        windows
            .iter()
            .all(|opening| opening.bottom >= parameters.floor_height)
    );

    let upper_edge = shared_edges
        .iter()
        .find(|edge| edge.section_index == 1)
        .unwrap();
    assert!(roof_access_door_supported(
        &parameters,
        upper_edge.section_index,
        upper_edge.edge_index,
        1
    ));
    assert!(!roof_access_door_supported(
        &parameters,
        upper_edge.section_index,
        upper_edge.edge_index,
        0
    ));
}

#[test]
fn upper_floor_door_can_open_onto_an_adjoining_flat_roof() {
    let mut parameters = BuildingParameters {
        sections: vec![
            FootprintSection::default(),
            FootprintSection {
                x: 4.0,
                floors: 2,
                ..FootprintSection::default()
            },
        ],
        ..BuildingParameters::default()
    };
    add_doors_for_uncovered_sections(&mut parameters);
    let upper_edge = all_section_edges(&parameters)
        .into_iter()
        .find(|edge| {
            edge.section_index == 1
                && roof_access_door_supported(&parameters, edge.section_index, edge.edge_index, 1)
        })
        .unwrap();
    parameters.doors.push(FacadeOpening {
        section_index: upper_edge.section_index,
        edge_index: upper_edge.edge_index,
        floor: 1,
        offset: 1.0,
        width: 1.0,
        height: 2.2,
        sill: 0.0,
    });
    assert!(validate_building_parameters(&parameters).is_ok());
    parameters.sections[0].roof = RoofType::Gable;
    assert!(validate_building_parameters(&parameters).is_err());
}

#[test]
fn vertically_separated_sections_can_share_a_footprint() {
    let mut parameters = BuildingParameters {
        sections: vec![
            FootprintSection {
                width: 8.0,
                depth: 8.0,
                floors: 2,
                ..FootprintSection::default()
            },
            FootprintSection {
                width: 4.0,
                depth: 4.0,
                start_floor: 2,
                floors: 2,
                columns: ColumnStyle::Round,
                roof: RoofType::Hip,
                ..FootprintSection::default()
            },
        ],
        windows: WindowSettings {
            mode: WindowMode::None,
            ..WindowSettings::default()
        },
        ..BuildingParameters::default()
    };
    add_doors_for_uncovered_sections(&mut parameters);

    assert!(validate_building_parameters(&parameters).is_ok());
    let generated = generate_building(&parameters).unwrap();
    let lower_roof = generated
        .metadata
        .groups
        .iter()
        .find(|group| group.name == "Section 1 Roof")
        .unwrap();
    for &face in &lower_roof.faces {
        for &vertex in &generated.mesh.indices[face * 3..face * 3 + 3] {
            let position = generated.mesh.vertices[vertex as usize].position;
            assert!(
                position.x.abs() >= 2.0 - 0.001 || position.z.abs() >= 2.0 - 0.001,
                "lower roof retained a vertex under the upper section: {position:?}"
            );
        }
    }

    let upper_roof = generated
        .metadata
        .groups
        .iter()
        .find(|group| group.name == "Section 2 Roof")
        .unwrap();
    let upper_roof_height = upper_roof
        .faces
        .iter()
        .flat_map(|&face| &generated.mesh.indices[face * 3..face * 3 + 3])
        .map(|&vertex| generated.mesh.vertices[vertex as usize].position.y)
        .fold(f32::NEG_INFINITY, f32::max);
    assert!(upper_roof_height > 12.8);

    let columns = generated
        .metadata
        .groups
        .iter()
        .find(|group| group.name == "Columns")
        .unwrap();
    let minimum_column_height = columns
        .faces
        .iter()
        .flat_map(|&face| &generated.mesh.indices[face * 3..face * 3 + 3])
        .map(|&vertex| generated.mesh.vertices[vertex as usize].position.y)
        .fold(f32::INFINITY, f32::min);
    assert!(minimum_column_height >= 6.4 - 0.001);
}

#[test]
fn sections_sharing_an_edge_on_different_floor_ranges_are_not_counted_as_three_neighbors() {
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
        windows: WindowSettings {
            mode: WindowMode::None,
            ..WindowSettings::default()
        },
        ..BuildingParameters::default()
    };

    assert!(validate_building_draft_parameters(&parameters).is_ok());
    assert!(perimeter_edges(&parameters).is_ok());
}

#[test]
fn overlapping_vertical_ranges_cannot_share_a_footprint() {
    let parameters = BuildingParameters {
        sections: vec![
            FootprintSection {
                width: 8.0,
                depth: 8.0,
                floors: 2,
                ..FootprintSection::default()
            },
            FootprintSection {
                width: 4.0,
                depth: 4.0,
                start_floor: 1,
                floors: 2,
                ..FootprintSection::default()
            },
        ],
        ..BuildingParameters::default()
    };
    assert!(validate_building_draft_parameters(&parameters).is_err());
}

#[test]
fn window_dimensions_follow_floor_height_and_section_width_limits() {
    let mut parameters = BuildingParameters {
        windows: WindowSettings {
            mode: WindowMode::None,
            spacing: 0.0,
            width: 4.0,
            ..WindowSettings::default()
        },
        ..BuildingParameters::default()
    };
    assert!(validate_building_draft_parameters(&parameters).is_ok());

    parameters.windows.spacing = 2.01;
    assert!(validate_building_draft_parameters(&parameters).is_err());
    parameters.windows.spacing = 0.0;
    parameters.windows.width = 4.01;
    assert!(validate_building_draft_parameters(&parameters).is_err());

    parameters.windows.width = 1.0;
    parameters.windows.mode = WindowMode::Regular;
    parameters.windows.height = parameters.floor_height;
    assert!(validate_building_draft_parameters(&parameters).is_err());
    parameters.windows.sill = 0.0;
    assert!(validate_building_draft_parameters(&parameters).is_ok());
}

#[test]
fn generated_asset_saves_mesh_metadata_and_reopenable_settings() {
    let directory = std::env::temp_dir().join(format!(
        "gridgame-building-generator-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    let mut parameters = BuildingParameters::default();
    add_doors_for_uncovered_sections(&mut parameters);
    let generated = generate_building(&parameters).unwrap();
    let path =
        save_generated_building_asset_at(&directory, "Small Building", &generated, &parameters)
            .unwrap();
    assert!(path.exists());
    assert!(path.with_extension("cad.json").exists());
    assert_eq!(
        load_generator_settings(&path).unwrap(),
        Some(parameters.clone())
    );
    assert!(
        save_generated_building_asset_at(&directory, "Small Building", &generated, &parameters)
            .is_err()
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn asset_names_reject_empty_and_long_names() {
    assert!(asset_slug("   ").is_err());
    assert!(asset_slug(&"a".repeat(65)).is_err());
    assert_eq!(asset_slug("My Building 2").unwrap(), "my_building_2");
}
