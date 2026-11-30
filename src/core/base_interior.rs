use crate::core::common::{Axial, MachineBlock, MachineBlockType, axial_neighbors};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InteriorPartKind {
    ChassisFrame,
    WheelAssembly,
    EngineCore,
    ControlModule,
    ForkCarriage,
    MastSegment,
    HydraulicSet,
    SensorPack,
    FastenerBundle,
    BuilderTenderKit,
    CargoHaulerKit,
    SiteShuttleKit,
}

impl InteriorPartKind {
    /// Returns the UI label for this part kind.
    pub fn label(self) -> &'static str {
        match self {
            InteriorPartKind::ChassisFrame => "Chassis Frame",
            InteriorPartKind::WheelAssembly => "Wheel Assembly",
            InteriorPartKind::EngineCore => "Engine Core",
            InteriorPartKind::ControlModule => "Control Module",
            InteriorPartKind::ForkCarriage => "Fork Carriage",
            InteriorPartKind::MastSegment => "Mast Segment",
            InteriorPartKind::HydraulicSet => "Hydraulic Set",
            InteriorPartKind::SensorPack => "Sensor Pack",
            InteriorPartKind::FastenerBundle => "Fastener Bundle",
            InteriorPartKind::BuilderTenderKit => "Dump Truck Kit",
            InteriorPartKind::CargoHaulerKit => "Haul Truck Kit",
            InteriorPartKind::SiteShuttleKit => "Container Truck Kit",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InteriorPartStack {
    pub kind: InteriorPartKind,
    pub amount: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InteriorBlockRecord {
    pub hex: Axial,
    pub block: MachineBlock,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InteriorContainerRecord {
    pub hex: Axial,
    #[serde(default)]
    pub items: Vec<InteriorPartStack>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InteriorBeltItem {
    pub hex: Axial,
    pub kind: InteriorPartKind,
    #[serde(default)]
    pub progress: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MechanicArmInputMode {
    #[default]
    AnyNeighbor,
    ExplicitInputs,
}

impl MechanicArmInputMode {
    /// Returns the display label for this input mode.
    pub fn label(self) -> &'static str {
        match self {
            MechanicArmInputMode::AnyNeighbor => "Any neighbor",
            MechanicArmInputMode::ExplicitInputs => "Explicit inputs",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MechanicArmActionStage {
    #[default]
    Idle,
    Pickup,
    Deliver,
    Retract,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MechanicArmState {
    pub hex: Axial,
    #[serde(default)]
    pub held: Option<InteriorPartKind>,
    #[serde(default)]
    pub cooldown: f32,
    #[serde(default)]
    pub output_hexes: Vec<Axial>,
    #[serde(default)]
    pub input_mode: MechanicArmInputMode,
    #[serde(default)]
    pub input_hexes: Vec<Axial>,
    #[serde(default)]
    pub filters: Vec<InteriorPartKind>,
    #[serde(default)]
    pub action_stage: MechanicArmActionStage,
    #[serde(default)]
    pub action_origin: Option<Axial>,
    #[serde(default)]
    pub action_target: Option<Axial>,
    #[serde(default)]
    pub action_progress: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InteriorForkliftState {
    pub id: u32,
    pub hex: Axial,
    pub home: Axial,
    #[serde(default)]
    pub target: Option<Axial>,
    #[serde(default)]
    pub carried: Option<InteriorPartKind>,
    #[serde(default)]
    pub move_progress: f32,
    #[serde(default)]
    pub request_target: Option<Axial>,
    #[serde(default)]
    pub source_hex: Option<Axial>,
    #[serde(default)]
    pub carried_block: Option<MachineBlockType>,
    #[serde(default)]
    pub carried_items: Vec<InteriorPartStack>,
    #[serde(default)]
    pub route: Vec<Axial>,
    #[serde(default)]
    pub route_index: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AssemblerRecipeId {
    #[default]
    BuilderTender,
    CargoHauler,
    SiteShuttle,
}

impl AssemblerRecipeId {
    /// Returns the UI label for this recipe.
    pub fn label(self) -> &'static str {
        match self {
            AssemblerRecipeId::BuilderTender => "Dump Truck",
            AssemblerRecipeId::CargoHauler => "Haul Truck",
            AssemblerRecipeId::SiteShuttle => "Container Truck",
        }
    }

    /// Returns the part kind produced by this recipe.
    pub fn output_kind(self) -> InteriorPartKind {
        match self {
            AssemblerRecipeId::BuilderTender => InteriorPartKind::BuilderTenderKit,
            AssemblerRecipeId::CargoHauler => InteriorPartKind::CargoHaulerKit,
            AssemblerRecipeId::SiteShuttle => InteriorPartKind::SiteShuttleKit,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AssemblyNodeState {
    pub hex: Axial,
    #[serde(default)]
    pub selected_recipe: AssemblerRecipeId,
    #[serde(default)]
    pub inserted: Vec<InteriorPartKind>,
    #[serde(default)]
    pub completed_outputs: Vec<InteriorPartStack>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InteriorLogisticsRequest {
    pub requester_hex: Axial,
    pub target_hex: Axial,
    #[serde(default)]
    pub required_filter: Option<InteriorPartKind>,
    #[serde(default)]
    pub assigned_forklift: Option<u32>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct InteriorCameraState {
    #[serde(default = "default_interior_camera_yaw")]
    pub yaw: f32,
    #[serde(default = "default_interior_camera_pitch")]
    pub pitch: f32,
    #[serde(default = "default_interior_camera_distance")]
    pub distance: f32,
    #[serde(default)]
    pub focus_x: f32,
    #[serde(default)]
    pub focus_z: f32,
}

fn default_interior_camera_yaw() -> f32 {
    0.85
}

fn default_interior_camera_pitch() -> f32 {
    -0.65
}

fn default_interior_camera_distance() -> f32 {
    100.0
}

/// Creates the default camera pose for a base interior view.
pub fn default_interior_camera() -> InteriorCameraState {
    InteriorCameraState {
        yaw: default_interior_camera_yaw(),
        pitch: default_interior_camera_pitch(),
        distance: default_interior_camera_distance(),
        focus_x: 0.0,
        focus_z: 0.0,
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BaseInteriorState {
    #[serde(default)]
    pub blocks: Vec<InteriorBlockRecord>,
    #[serde(default)]
    pub containers: Vec<InteriorContainerRecord>,
    #[serde(default)]
    pub belt_items: Vec<InteriorBeltItem>,
    #[serde(default)]
    pub mechanic_arms: Vec<MechanicArmState>,
    #[serde(default)]
    pub assembly_nodes: Vec<AssemblyNodeState>,
    #[serde(default)]
    pub forklifts: Vec<InteriorForkliftState>,
    #[serde(default)]
    pub logistics_requests: Vec<InteriorLogisticsRequest>,
    #[serde(default = "default_interior_camera")]
    pub camera: InteriorCameraState,
}

impl Default for BaseInteriorState {
    fn default() -> Self {
        default_base_interior()
    }
}

impl BaseInteriorState {
    /// Looks up a block at an axial coordinate.
    pub fn block_at(&self, hex: Axial) -> Option<&MachineBlock> {
        self.blocks
            .iter()
            .find(|record| record.hex == hex)
            .map(|record| &record.block)
    }

    /// Mutably looks up a block at an axial coordinate.
    pub fn block_at_mut(&mut self, hex: Axial) -> Option<&mut MachineBlock> {
        self.blocks
            .iter_mut()
            .find(|record| record.hex == hex)
            .map(|record| &mut record.block)
    }

    /// Inserts or replaces a block and synchronizes its runtime state.
    pub fn upsert_block(&mut self, hex: Axial, block: MachineBlock) {
        if let Some(existing) = self.blocks.iter_mut().find(|record| record.hex == hex) {
            existing.block = block;
            self.sync_runtime_for_block(hex);
            return;
        }
        self.blocks.push(InteriorBlockRecord { hex, block });
        self.sync_runtime_for_block(hex);
    }

    /// Removes a block and associated machine state and references.
    pub fn remove_block(&mut self, hex: Axial) {
        self.blocks.retain(|record| record.hex != hex);
        self.containers.retain(|record| record.hex != hex);
        self.mechanic_arms.retain(|record| record.hex != hex);
        self.assembly_nodes.retain(|record| record.hex != hex);
        self.belt_items.retain(|record| record.hex != hex);
        self.logistics_requests
            .retain(|request| request.target_hex != hex);
        for arm in self.mechanic_arms.iter_mut() {
            arm.output_hexes.retain(|target| *target != hex);
            arm.input_hexes.retain(|target| *target != hex);
        }
    }

    /// Creates missing runtime records required by the block at `hex`.
    pub fn sync_runtime_for_block(&mut self, hex: Axial) {
        let Some(block) = self.block_at(hex).cloned() else {
            return;
        };
        match block.kind {
            MachineBlockType::Pallet | MachineBlockType::Crate => {
                if self.containers.iter().all(|record| record.hex != hex) {
                    self.containers.push(InteriorContainerRecord {
                        hex,
                        items: Vec::new(),
                    });
                }
            }
            MachineBlockType::MechanicArm => {
                if self.mechanic_arms.iter().all(|record| record.hex != hex) {
                    self.mechanic_arms.push(MechanicArmState {
                        hex,
                        held: None,
                        cooldown: 0.0,
                        output_hexes: Vec::new(),
                        input_mode: MechanicArmInputMode::AnyNeighbor,
                        input_hexes: Vec::new(),
                        filters: Vec::new(),
                        action_stage: MechanicArmActionStage::Idle,
                        action_origin: None,
                        action_target: None,
                        action_progress: 0.0,
                    });
                }
            }
            MachineBlockType::Assembler => {
                if self.assembly_nodes.iter().all(|record| record.hex != hex) {
                    self.assembly_nodes.push(AssemblyNodeState {
                        hex,
                        selected_recipe: AssemblerRecipeId::BuilderTender,
                        inserted: Vec::new(),
                        completed_outputs: Vec::new(),
                    });
                }
            }
            MachineBlockType::ConveyorBelt
            | MachineBlockType::Chest
            | MachineBlockType::Furnace => {}
        }
    }

    /// Ensures each block has the runtime records required by its type.
    pub fn ensure_runtime_state(&mut self) {
        let block_hexes: Vec<Axial> = self.blocks.iter().map(|record| record.hex).collect();
        for hex in block_hexes {
            self.sync_runtime_for_block(hex);
        }
    }

    /// Counts completed builder-tender kits in assembler output storage.
    pub fn builder_tender_kits(&self) -> u32 {
        self.assembly_nodes
            .iter()
            .flat_map(|node| node.completed_outputs.iter())
            .filter(|stack| stack.kind == InteriorPartKind::BuilderTenderKit)
            .map(|stack| stack.amount)
            .sum()
    }

    /// Consumes one completed builder-tender kit, if any is available.
    pub fn consume_builder_tender_kit(&mut self) -> bool {
        for node in self.assembly_nodes.iter_mut() {
            if take_part(
                &mut node.completed_outputs,
                InteriorPartKind::BuilderTenderKit,
            ) {
                return true;
            }
        }
        false
    }

    /// Looks up a mechanic arm at an axial coordinate.
    pub fn mechanic_arm(&self, hex: Axial) -> Option<&MechanicArmState> {
        self.mechanic_arms.iter().find(|arm| arm.hex == hex)
    }

    /// Mutably looks up a mechanic arm at an axial coordinate.
    pub fn mechanic_arm_mut(&mut self, hex: Axial) -> Option<&mut MechanicArmState> {
        self.mechanic_arms.iter_mut().find(|arm| arm.hex == hex)
    }

    /// Looks up an assembler node at an axial coordinate.
    pub fn assembly_node(&self, hex: Axial) -> Option<&AssemblyNodeState> {
        self.assembly_nodes.iter().find(|node| node.hex == hex)
    }

    /// Mutably looks up an assembler node at an axial coordinate.
    pub fn assembly_node_mut(&mut self, hex: Axial) -> Option<&mut AssemblyNodeState> {
        self.assembly_nodes.iter_mut().find(|node| node.hex == hex)
    }

    /// Sets an arm's input mode, clearing explicit inputs for neighbor mode.
    pub fn set_arm_input_mode(&mut self, arm_hex: Axial, mode: MechanicArmInputMode) {
        if let Some(arm) = self.mechanic_arm_mut(arm_hex) {
            arm.input_mode = mode;
            if mode == MechanicArmInputMode::AnyNeighbor {
                arm.input_hexes.clear();
            }
        }
    }

    /// Toggles a neighboring output coordinate on the arm's output list.
    pub fn toggle_arm_output_hex(&mut self, arm_hex: Axial, target_hex: Axial) {
        if let Some(arm) = self.mechanic_arm_mut(arm_hex) {
            if let Some(index) = arm.output_hexes.iter().position(|hex| *hex == target_hex) {
                arm.output_hexes.remove(index);
            } else if axial_neighbors(arm_hex).contains(&target_hex) {
                arm.output_hexes.push(target_hex);
            }
        }
    }

    /// Toggles a neighboring input coordinate on the arm's input list.
    pub fn toggle_arm_input_hex(&mut self, arm_hex: Axial, target_hex: Axial) {
        if let Some(arm) = self.mechanic_arm_mut(arm_hex) {
            if let Some(index) = arm.input_hexes.iter().position(|hex| *hex == target_hex) {
                arm.input_hexes.remove(index);
            } else if axial_neighbors(arm_hex).contains(&target_hex) {
                arm.input_hexes.push(target_hex);
            }
        }
    }

    /// Toggles a part-kind filter on the arm.
    pub fn toggle_arm_filter(&mut self, arm_hex: Axial, part_kind: InteriorPartKind) {
        if let Some(arm) = self.mechanic_arm_mut(arm_hex) {
            if let Some(index) = arm.filters.iter().position(|kind| *kind == part_kind) {
                arm.filters.remove(index);
            } else {
                arm.filters.push(part_kind);
            }
        }
    }

    /// Changes a recipe only when the assembler has no inserted or completed parts.
    pub fn set_assembler_recipe(&mut self, hex: Axial, recipe: AssemblerRecipeId) -> bool {
        let Some(node) = self.assembly_node_mut(hex) else {
            return false;
        };
        if !node.inserted.is_empty() || !node.completed_outputs.is_empty() {
            return false;
        }
        node.selected_recipe = recipe;
        true
    }
}

/// Returns the display label for a machine block type.
pub fn machine_block_label(kind: MachineBlockType) -> &'static str {
    match kind {
        MachineBlockType::ConveyorBelt => "Conveyor Belt",
        MachineBlockType::MechanicArm => "Mechanic Arm",
        MachineBlockType::Chest => "Chest",
        MachineBlockType::Assembler => "Assembler",
        MachineBlockType::Furnace => "Furnace",
        MachineBlockType::Pallet => "Pallet",
        MachineBlockType::Crate => "Crate",
    }
}

/// Returns the supported assembler recipe IDs in display order.
pub fn assembly_recipe_ids() -> &'static [AssemblerRecipeId] {
    &[
        AssemblerRecipeId::BuilderTender,
        AssemblerRecipeId::CargoHauler,
        AssemblerRecipeId::SiteShuttle,
    ]
}

/// Returns the ordered parts required by an assembler recipe.
pub fn assembly_recipe_parts(recipe: AssemblerRecipeId) -> &'static [InteriorPartKind] {
    match recipe {
        AssemblerRecipeId::BuilderTender => &[
            InteriorPartKind::ChassisFrame,
            InteriorPartKind::WheelAssembly,
            InteriorPartKind::EngineCore,
            InteriorPartKind::ControlModule,
            InteriorPartKind::ForkCarriage,
            InteriorPartKind::MastSegment,
            InteriorPartKind::HydraulicSet,
            InteriorPartKind::SensorPack,
            InteriorPartKind::FastenerBundle,
        ],
        AssemblerRecipeId::CargoHauler => &[
            InteriorPartKind::ChassisFrame,
            InteriorPartKind::WheelAssembly,
            InteriorPartKind::WheelAssembly,
            InteriorPartKind::EngineCore,
            InteriorPartKind::ControlModule,
            InteriorPartKind::FastenerBundle,
        ],
        AssemblerRecipeId::SiteShuttle => &[
            InteriorPartKind::ChassisFrame,
            InteriorPartKind::EngineCore,
            InteriorPartKind::ControlModule,
            InteriorPartKind::SensorPack,
            InteriorPartKind::FastenerBundle,
        ],
    }
}

/// Returns the part kinds accepted by interior filters.
pub fn all_interior_filter_parts() -> &'static [InteriorPartKind] {
    &[
        InteriorPartKind::ChassisFrame,
        InteriorPartKind::WheelAssembly,
        InteriorPartKind::EngineCore,
        InteriorPartKind::ControlModule,
        InteriorPartKind::ForkCarriage,
        InteriorPartKind::MastSegment,
        InteriorPartKind::HydraulicSet,
        InteriorPartKind::SensorPack,
        InteriorPartKind::FastenerBundle,
    ]
}

/// Creates an interior populated with the initial base layout and machine state.
pub fn default_base_interior() -> BaseInteriorState {
    let mut state = BaseInteriorState {
        blocks: vec![
            InteriorBlockRecord {
                hex: Axial { q: -3, r: 0 },
                block: MachineBlock {
                    kind: MachineBlockType::Pallet,
                    rotation: 0,
                },
            },
            InteriorBlockRecord {
                hex: Axial { q: -3, r: 1 },
                block: MachineBlock {
                    kind: MachineBlockType::Crate,
                    rotation: 0,
                },
            },
        ],
        containers: vec![
            InteriorContainerRecord {
                hex: Axial { q: -3, r: 0 },
                items: vec![
                    InteriorPartStack {
                        kind: InteriorPartKind::ChassisFrame,
                        amount: 2,
                    },
                    InteriorPartStack {
                        kind: InteriorPartKind::WheelAssembly,
                        amount: 4,
                    },
                    InteriorPartStack {
                        kind: InteriorPartKind::ForkCarriage,
                        amount: 2,
                    },
                    InteriorPartStack {
                        kind: InteriorPartKind::MastSegment,
                        amount: 2,
                    },
                ],
            },
            InteriorContainerRecord {
                hex: Axial { q: -3, r: 1 },
                items: vec![
                    InteriorPartStack {
                        kind: InteriorPartKind::EngineCore,
                        amount: 2,
                    },
                    InteriorPartStack {
                        kind: InteriorPartKind::ControlModule,
                        amount: 2,
                    },
                    InteriorPartStack {
                        kind: InteriorPartKind::HydraulicSet,
                        amount: 2,
                    },
                    InteriorPartStack {
                        kind: InteriorPartKind::SensorPack,
                        amount: 2,
                    },
                    InteriorPartStack {
                        kind: InteriorPartKind::FastenerBundle,
                        amount: 4,
                    },
                ],
            },
        ],
        belt_items: Vec::new(),
        mechanic_arms: Vec::new(),
        assembly_nodes: Vec::new(),
        forklifts: vec![
            InteriorForkliftState {
                id: 1,
                hex: Axial { q: -4, r: 0 },
                home: Axial { q: -4, r: 0 },
                target: None,
                carried: None,
                move_progress: 0.0,
                request_target: None,
                source_hex: None,
                carried_block: None,
                carried_items: Vec::new(),
                route: Vec::new(),
                route_index: 0,
            },
            InteriorForkliftState {
                id: 2,
                hex: Axial { q: -4, r: 1 },
                home: Axial { q: -4, r: 1 },
                target: None,
                carried: None,
                move_progress: 0.0,
                request_target: None,
                source_hex: None,
                carried_block: None,
                carried_items: Vec::new(),
                route: Vec::new(),
                route_index: 0,
            },
        ],
        logistics_requests: Vec::new(),
        camera: default_interior_camera(),
    };
    state.ensure_runtime_state();
    state
}

fn direction_hex(hex: Axial, rotation: u8) -> Axial {
    axial_neighbors(hex)[rotation as usize % 6]
}

fn container_at_mut(
    interior: &mut BaseInteriorState,
    hex: Axial,
) -> Option<&mut InteriorContainerRecord> {
    interior
        .containers
        .iter_mut()
        .find(|record| record.hex == hex)
}

fn take_part(items: &mut Vec<InteriorPartStack>, kind: InteriorPartKind) -> bool {
    if let Some(stack) = items
        .iter_mut()
        .find(|stack| stack.kind == kind && stack.amount > 0)
    {
        stack.amount -= 1;
        if stack.amount == 0 {
            items.retain(|entry| entry.amount > 0);
        }
        return true;
    }
    false
}

fn push_part(items: &mut Vec<InteriorPartStack>, kind: InteriorPartKind) {
    if let Some(stack) = items.iter_mut().find(|stack| stack.kind == kind) {
        stack.amount += 1;
    } else {
        items.push(InteriorPartStack { kind, amount: 1 });
    }
}

fn belt_has_item(interior: &BaseInteriorState, hex: Axial) -> bool {
    interior.belt_items.iter().any(|item| item.hex == hex)
}

fn assembly_can_accept(node: &AssemblyNodeState, part: InteriorPartKind) -> bool {
    if !node.completed_outputs.is_empty() {
        return false;
    }
    let recipe = assembly_recipe_parts(node.selected_recipe);
    recipe.get(node.inserted.len()).copied() == Some(part)
}

fn part_passes_filter(arm: &MechanicArmState, part: InteriorPartKind) -> bool {
    arm.filters.is_empty() || arm.filters.contains(&part)
}

fn push_unique_part(parts: &mut Vec<InteriorPartKind>, kind: InteriorPartKind) {
    if !parts.contains(&kind) {
        parts.push(kind);
    }
}

/// Collects the next required part for each compatible assembler output.
fn arm_output_demands(
    interior: &BaseInteriorState,
    arm: &MechanicArmState,
) -> Vec<InteriorPartKind> {
    let mut demanded = Vec::new();
    for output_hex in &arm.output_hexes {
        if let Some(node) = interior.assembly_node(*output_hex) {
            if let Some(next_part) = assembly_recipe_parts(node.selected_recipe)
                .get(node.inserted.len())
                .copied()
            {
                push_unique_part(&mut demanded, next_part);
            }
        }
    }
    demanded
}

fn output_accepts_part(
    interior: &BaseInteriorState,
    output_hex: Axial,
    part: InteriorPartKind,
) -> bool {
    if interior
        .block_at(output_hex)
        .map(|block| block.kind == MachineBlockType::ConveyorBelt)
        .unwrap_or(false)
        && !belt_has_item(interior, output_hex)
    {
        return true;
    }
    if let Some(node) = interior.assembly_node(output_hex) {
        return assembly_can_accept(node, part);
    }
    interior
        .containers
        .iter()
        .any(|container| container.hex == output_hex)
}

fn arm_can_deliver_part(
    interior: &BaseInteriorState,
    arm: &MechanicArmState,
    part: InteriorPartKind,
) -> bool {
    arm.output_hexes
        .iter()
        .any(|output_hex| output_accepts_part(interior, *output_hex, part))
}

/// Selects an item matching arm filters and, when available, output demands.
fn select_stack_part_for_arm(
    interior: &BaseInteriorState,
    arm: &MechanicArmState,
    items: &[InteriorPartStack],
) -> Option<InteriorPartKind> {
    let demanded = arm_output_demands(interior, arm);
    let demand_is_strict = !demanded.is_empty();
    for stack in items {
        if stack.amount == 0 {
            continue;
        }
        if !part_passes_filter(arm, stack.kind) {
            continue;
        }
        if demand_is_strict && !demanded.contains(&stack.kind) {
            continue;
        }
        if arm_can_deliver_part(interior, arm, stack.kind) {
            return Some(stack.kind);
        }
    }
    None
}

/// Selects and removes a deliverable part from an allowed neighboring input.
fn pickup_for_arm(
    interior: &mut BaseInteriorState,
    arm_hex: Axial,
    excluded_hex: Option<Axial>,
) -> Option<(Axial, InteriorPartKind)> {
    let arm = interior.mechanic_arm(arm_hex)?.clone();
    if arm.output_hexes.is_empty() {
        return None;
    }
    let candidates = match arm.input_mode {
        MechanicArmInputMode::AnyNeighbor => axial_neighbors(arm_hex).to_vec(),
        MechanicArmInputMode::ExplicitInputs => arm.input_hexes.clone(),
    };
    let demanded = arm_output_demands(interior, &arm);
    let demand_is_strict = !demanded.is_empty();
    for candidate in candidates {
        if Some(candidate) == excluded_hex {
            continue;
        }
        let selected_from_container = interior
            .containers
            .iter()
            .find(|container| container.hex == candidate)
            .and_then(|container| select_stack_part_for_arm(interior, &arm, &container.items));
        if let Some(kind) = selected_from_container {
            if let Some(container) = container_at_mut(interior, candidate) {
                if take_part(&mut container.items, kind) {
                    return Some((candidate, kind));
                }
            }
        }
        let selected_from_assembler = interior
            .assembly_nodes
            .iter()
            .find(|node| node.hex == candidate)
            .and_then(|node| select_stack_part_for_arm(interior, &arm, &node.completed_outputs));
        if let Some(kind) = selected_from_assembler {
            if let Some(node) = interior.assembly_node_mut(candidate) {
                if take_part(&mut node.completed_outputs, kind) {
                    return Some((candidate, kind));
                }
            }
        }
        let belt_kind = interior
            .belt_items
            .iter()
            .find(|item| item.hex == candidate)
            .filter(|item| item.progress >= 0.5)
            .map(|item| item.kind);
        if let Some(kind) = belt_kind {
            if part_passes_filter(&arm, kind)
                && (!demand_is_strict || demanded.contains(&kind))
                && arm_can_deliver_part(interior, &arm, kind)
            {
                interior
                    .belt_items
                    .retain(|belt_item| belt_item.hex != candidate);
                return Some((candidate, kind));
            }
        }
        if arm.input_mode == MechanicArmInputMode::ExplicitInputs
            && interior.block_at(candidate).is_none()
        {
            let demanded = arm_output_demands(interior, &arm);
            crate::core::build_units::request_container_delivery(
                interior,
                arm_hex,
                candidate,
                demanded
                    .first()
                    .copied()
                    .or_else(|| arm.filters.first().copied()),
            );
        }
    }
    None
}

/// Finds the first configured output that can accept the held part.
fn delivery_target_for_arm(
    interior: &BaseInteriorState,
    arm_hex: Axial,
    held_kind: InteriorPartKind,
) -> Option<Axial> {
    let arm = interior.mechanic_arm(arm_hex)?;
    arm.output_hexes
        .iter()
        .copied()
        .find(|output_hex| output_accepts_part(interior, *output_hex, held_kind))
}

/// Transfers a held part to a belt, compatible assembler, or container.
fn complete_delivery_to_target(
    interior: &mut BaseInteriorState,
    target_hex: Axial,
    held_kind: InteriorPartKind,
) -> bool {
    if interior
        .block_at(target_hex)
        .map(|block| block.kind == MachineBlockType::ConveyorBelt)
        .unwrap_or(false)
        && !belt_has_item(interior, target_hex)
    {
        interior.belt_items.push(InteriorBeltItem {
            hex: target_hex,
            kind: held_kind,
            progress: 0.0,
        });
        return true;
    }
    if let Some(node) = interior.assembly_node_mut(target_hex) {
        if assembly_can_accept(node, held_kind) {
            node.inserted.push(held_kind);
            if node.inserted.len() == assembly_recipe_parts(node.selected_recipe).len() {
                push_part(
                    &mut node.completed_outputs,
                    node.selected_recipe.output_kind(),
                );
                node.inserted.clear();
            }
            return true;
        }
    }
    if let Some(container) = container_at_mut(interior, target_hex) {
        push_part(&mut container.items, held_kind);
        return true;
    }
    false
}

/// Advances belt items and moves completed items when the next belt is available.
fn tick_belts(interior: &mut BaseInteriorState, dt: f32) {
    let mut moves: Vec<(usize, Axial)> = Vec::new();
    let snapshot = interior.belt_items.clone();
    for (index, snapshot_item) in snapshot.iter().enumerate() {
        let new_progress = snapshot_item.progress + dt * 0.65;
        let mut capped_progress = new_progress;
        if new_progress < 1.0 {
            if let Some(item) = interior.belt_items.get_mut(index) {
                item.progress = new_progress;
            }
            continue;
        }
        let Some(block) = interior.block_at(snapshot_item.hex) else {
            if let Some(item) = interior.belt_items.get_mut(index) {
                item.progress = new_progress;
            }
            continue;
        };
        if block.kind != MachineBlockType::ConveyorBelt {
            if let Some(item) = interior.belt_items.get_mut(index) {
                item.progress = new_progress;
            }
            continue;
        }
        let next_hex = direction_hex(snapshot_item.hex, block.rotation);
        let can_move = interior
            .block_at(next_hex)
            .map(|next| next.kind == MachineBlockType::ConveyorBelt)
            .unwrap_or(false)
            && !belt_has_item(interior, next_hex);
        if can_move {
            moves.push((index, next_hex));
        } else {
            capped_progress = 0.98;
        }
        if let Some(item) = interior.belt_items.get_mut(index) {
            item.progress = capped_progress;
        }
    }
    for (index, next_hex) in moves.into_iter().rev() {
        if let Some(item) = interior.belt_items.get_mut(index) {
            item.hex = next_hex;
            item.progress = 0.0;
        }
    }
}

/// Advances arm animation stages and transfers filtered parts between machines.
fn tick_mechanic_arms(interior: &mut BaseInteriorState, dt: f32) {
    let arm_hexes: Vec<Axial> = interior.mechanic_arms.iter().map(|arm| arm.hex).collect();
    for arm_hex in arm_hexes {
        let Some(index) = interior
            .mechanic_arms
            .iter()
            .position(|arm| arm.hex == arm_hex)
        else {
            continue;
        };
        if let Some(arm) = interior.mechanic_arms.get_mut(index) {
            if arm.action_stage != MechanicArmActionStage::Idle {
                arm.action_progress += dt * 1.8;
                if arm.action_progress < 1.0 {
                    continue;
                }
                arm.action_progress = 0.0;
                match arm.action_stage {
                    // Keep the source as the transfer origin so delivery starts at the input.
                    MechanicArmActionStage::Pickup => {
                        let source_hex = arm.action_target;
                        let held = arm.held;
                        let _ = arm;
                        let output_hex =
                            held.and_then(|kind| delivery_target_for_arm(interior, arm_hex, kind));
                        if let Some(arm) = interior.mechanic_arms.get_mut(index) {
                            if let Some(output_hex) = output_hex {
                                arm.action_stage = MechanicArmActionStage::Deliver;
                                arm.action_origin = source_hex;
                                arm.action_target = Some(output_hex);
                            } else {
                                arm.action_stage = MechanicArmActionStage::Retract;
                            }
                            arm.action_progress = 0.0;
                        }
                        continue;
                    }
                    MechanicArmActionStage::Deliver => {
                        let target = arm.action_target;
                        let held = arm.held;
                        let _ = arm;
                        let delivered = match (target, held) {
                            (Some(target_hex), Some(held_kind)) => {
                                complete_delivery_to_target(interior, target_hex, held_kind)
                            }
                            _ => false,
                        };
                        let next_pickup = if delivered {
                            pickup_for_arm(interior, arm_hex, target)
                        } else {
                            None
                        };
                        if let Some(arm) = interior.mechanic_arms.get_mut(index) {
                            if let Some((source_hex, kind)) = next_pickup {
                                arm.action_stage = MechanicArmActionStage::Pickup;
                                arm.action_origin = target;
                                arm.action_target = Some(source_hex);
                                arm.held = Some(kind);
                            } else {
                                arm.action_stage = MechanicArmActionStage::Retract;
                                arm.action_origin = None;
                                if delivered {
                                    arm.held = None;
                                }
                            }
                            arm.action_progress = 0.0;
                        }
                        continue;
                    }
                    MechanicArmActionStage::Retract => {
                        arm.action_stage = MechanicArmActionStage::Idle;
                        arm.action_origin = None;
                        arm.action_target = None;
                        arm.cooldown = 0.12;
                    }
                    MechanicArmActionStage::Idle => {}
                }
            }
            if arm.cooldown > 0.0 {
                arm.cooldown = (arm.cooldown - dt).max(0.0);
                continue;
            }
        }
        let held = interior.mechanic_arms[index].held;
        if held.is_none() {
            if let Some((source_hex, kind)) = pickup_for_arm(interior, arm_hex, None) {
                if let Some(arm) = interior.mechanic_arms.get_mut(index) {
                    arm.held = Some(kind);
                    arm.action_stage = MechanicArmActionStage::Pickup;
                    arm.action_origin = None;
                    arm.action_target = Some(source_hex);
                    arm.action_progress = 0.0;
                }
            }
            continue;
        }
        if let Some(target_hex) = delivery_target_for_arm(interior, arm_hex, held.unwrap()) {
            if let Some(arm) = interior.mechanic_arms.get_mut(index) {
                arm.action_stage = MechanicArmActionStage::Deliver;
                arm.action_origin = None;
                arm.action_target = Some(target_hex);
                arm.action_progress = 0.0;
            }
        }
    }
}

/// Advances conveyor belts, mechanic arms, and logistics forklifts by `dt`.
pub fn tick_base_interior(interior: &mut BaseInteriorState, dt: f32) {
    interior.ensure_runtime_state();
    tick_belts(interior, dt);
    tick_mechanic_arms(interior, dt);
    crate::core::build_units::tick_interior_forklifts(interior, dt);
}

#[cfg(test)]
#[path = "../../tests/core/base_interior.rs"]
mod tests;
