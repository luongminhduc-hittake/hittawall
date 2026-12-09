use crate::{
    constants::cs2,
    cs2::{CS2, schema::Schema},
};

macro_rules! field_stmt {
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, lib ($lib:ident)) => {{
        $off.$field.$fdef = $proc.module_base_address(cs2::$lib)?;
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, interface ($lib:ident, $name:literal)) => {{
        let Some($fdef) = $proc.get_interface_offset($off.library.$lib, $name) else {
            utils::warn!(concat!(
                "could not find '",
                stringify!($fdef),
                "' interface offset"
            ));
            return None;
        };
        $off.$field.$fdef = $fdef;
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, convar ($name:literal)) => {{
        let Some($fdef) = $proc.get_convar($off.interface.cvar, $name) else {
            utils::warn!(concat!(
                "could not find '",
                stringify!($fdef),
                "' convar offset"
            ));
            return None;
        };
        $off.$field.$fdef = $fdef;
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, scan ($sig:literal, $lib:ident, rel($a:literal, $b:literal))) => {{
        let Some($fdef) = $proc.scan($sig, $off.library.$lib) else {
            utils::warn!(concat!("could not find '", stringify!($fdef), "' offset"));
            return None;
        };
        $off.$field.$fdef = $proc.get_relative_address($fdef, $a, $b);
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, scan ($sig:literal, $lib:ident, rel($a:literal, $b:literal, $c:literal))) => {{
        let Some($fdef) = $proc.scan($sig, $off.library.$lib) else {
            utils::warn!(concat!("could not find '", stringify!($fdef), "' offset"));
            return None;
        };
        $off.$field.$fdef = $proc.get_relative_address($fdef + $a, $b, $c);
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, scan_ptr ($sig:literal, $lib:ident, rel($a:literal, $b:literal))) => {{
        let Some($fdef) = $proc.scan($sig, $off.library.$lib) else {
            utils::warn!(concat!("could not find '", stringify!($fdef), "' offset"));
            return None;
        };
        let $fdef = $proc.get_relative_address($fdef, $a, $b);
        $off.$field.$fdef = $proc.read($fdef);
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, class_size ($class:literal)) => {{
        let Some(class) = $client.get_class($class) else {{
            crate::error::report(missing_schema_offset(
                concat!(stringify!($field), ".", stringify!($fdef)),
                $class,
                "class size",
            ));
            return None;
        }};
        $off.$field.$fdef = class.size() as _;
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, fixed ($value:literal)) => {{
        $off.$field.$fdef = $value;
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, schema ($class:literal, $field_name:literal)) => {{
        let Some($fdef) = $client.get($class, $field_name) else {{
            crate::error::report(missing_schema_offset(
                concat!(stringify!($field), ".", stringify!($fdef)),
                $class,
                $field_name,
            ));
            return None;
        }};
        $off.$field.$fdef = $fdef;
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, phys ($class:literal, $field_name:literal)) => {{
        let Some($fdef) = $physics.get($class, $field_name) else {{
            crate::error::report(missing_schema_offset(
                concat!(stringify!($field), ".", stringify!($fdef)),
                $class,
                $field_name,
            ));
            return None;
        }};
        $off.$field.$fdef = $fdef;
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, schema_sub ($class:literal, $field_name:literal, $sub:literal)) => {{
        $off.$field.$fdef = match $client.get($class, $field_name) {{
            Some(offset) => offset - $sub,
            None => {{
                crate::error::report(missing_schema_offset(
                    concat!(stringify!($field), ".", stringify!($fdef)),
                    $class,
                    $field_name,
                ));
                return None;
            }}
        }};
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, schema_add ($class:literal, $field_name:literal, $add:literal)) => {{
        $off.$field.$fdef = match $client.get($class, $field_name) {{
            Some(offset) => offset + $add,
            None => {{
                crate::error::report(missing_schema_offset(
                    concat!(stringify!($field), ".", stringify!($fdef)),
                    $class,
                    $field_name,
                ));
                return None;
            }}
        }};
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, deref ($src:ident, $off_lit:literal, $add_lit:literal)) => {{
        $off.$field.$fdef = $proc.read::<usize>($off.$field.$src + $off_lit) + $add_lit;
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, interface_fn ($grp:ident, $src:ident, $idx:literal, $off_lit:literal)) => {{
        $off.$field.$fdef = $proc
            .read::<u32>($proc.get_interface_function($off.$grp.$src, $idx) + $off_lit)
            as usize;
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, module_export ($lib:ident, $name:literal, rel($a:literal, $b:literal, $c:literal, $d:literal))) => {{
        let Some(window) = $proc.get_module_export($off.library.$lib, $name) else {
            utils::warn!(concat!("could not find '", stringify!($fdef), "' offset"));
            return None;
        };
        let window = $proc.get_relative_address(window, $a, $b);
        let window = $proc.read(window);
        $off.$field.$fdef = $proc.get_relative_address(window, $c, $d);
    }};
}

macro_rules! schema {
    (@struct $field:ident : $name:ident { $($def:tt)* } $($rest:tt)*) => {
        schema!(@sdef $name $($def)*);
        schema!(@struct $($rest)*);
    };
    (@struct $scope:ident : { $($inner:tt)* } $($rest:tt)*) => {
        schema!(@struct $($inner)*);
        schema!(@struct $($rest)*);
    };
    (@struct) => {};

    (@sdef $name:ident $($fdef:ident : $kind:ident $args:tt ,)*) => {
        #[derive(Default)]
        pub struct $name {
            $(pub $fdef: usize,)*
        }
    };

    (@offsets_acc { $($fields:tt)* } $field:ident : $name:ident { $($def:tt)* } $($rest:tt)*) => {
        schema!(@offsets_acc { $($fields)* pub $field: $name, } $($rest)*);
    };
    (@offsets_acc { $($fields:tt)* } $scope:ident : { $($inner:tt)* } $($rest:tt)*) => {
        schema!(@offsets_acc { $($fields)* } $($inner)* $($rest)*);
    };
    (@offsets_acc { $($fields:tt)* }) => {
        #[derive(Default)]
        pub struct Offsets {
            $($fields)*
        }
    };

    (@fn $proc:ident $off:ident $schema:ident $client:ident $physics:ident $field:ident : $name:ident { $($fdef:ident : $kind:ident $args:tt ,)* } $($rest:tt)+) => {
        $(field_stmt!($proc, $off, $client, $physics, $field, $fdef, $kind $args);)*
        schema!(@fn $proc $off $schema $client $physics $($rest)*);
    };
    (@fn $proc:ident $off:ident $schema:ident $client:ident $physics:ident $field:ident : $name:ident { $($fdef:ident : $kind:ident $args:tt ,)* }) => {
        $(field_stmt!($proc, $off, $client, $physics, $field, $fdef, $kind $args);)*
    };
    (@fn $proc:ident $off:ident $schema:ident $client:ident $physics:ident client: { $($inner:tt)* } $($rest:tt)+) => {
        let $schema = Schema::new($proc, $off.library.schema)?;
        let $client = $schema.get_library(cs2::CLIENT_LIB)?;
        schema!(@fn $proc $off $schema $client $physics $($inner)* $($rest)*);
    };
    (@fn $proc:ident $off:ident $schema:ident $client:ident $physics:ident client: { $($inner:tt)* }) => {
        let $schema = Schema::new($proc, $off.library.schema)?;
        let $client = $schema.get_library(cs2::CLIENT_LIB)?;
        schema!(@fn $proc $off $schema $client $physics $($inner)*)
    };
    (@fn $proc:ident $off:ident $schema:ident $client:ident $physics:ident physics: { $($inner:tt)* } $($rest:tt)+) => {
        let $physics = $schema.get_library(cs2::PHYSICS_LIB)?;
        schema!(@fn $proc $off $schema $client $physics $($inner)* $($rest)*);
    };
    (@fn $proc:ident $off:ident $schema:ident $client:ident $physics:ident physics: { $($inner:tt)* }) => {
        let $physics = $schema.get_library(cs2::PHYSICS_LIB)?;
        schema!(@fn $proc $off $schema $client $physics $($inner)*)
    };
    (@fn $proc:ident $off:ident $schema:ident $client:ident $physics:ident) => {};

    ($($group:tt)*) => {
        schema!(@struct $($group)*);
        schema!(@offsets_acc {} $($group)*);
        macro_rules! find_offsets_body {
            ($proc:ident, $off:ident, $schema:ident, $client:ident, $physics:ident) => {
                schema!(@fn $proc $off $schema $client $physics $($group)*)
            };
        }
    };
}

schema! {
    library: LibraryOffsets {
        client: lib(CLIENT_LIB),
        engine: lib(ENGINE_LIB),
        tier0: lib(TIER0_LIB),
        input: lib(INPUT_LIB),
        sdl: lib(SDL_LIB),
        schema: lib(SCHEMA_LIB),
        physics: lib(PHYSICS_LIB),
    }

    interface: InterfaceOffsets {
        resource: interface(engine, "GameResourceServiceClientV0"),
        entity: deref(resource, 0x50, 0x10),
        cvar: interface(tier0, "VEngineCvar0"),
        input: interface(input, "InputSystemVersion0"),
    }

    direct: DirectOffsets {
        local_player: scan("48 83 3D ? ? ? ? 00 0F 95 C0 C3", client, rel(0x03, 0x08)),
        button_state: interface_fn(interface, input, 19, 0x14),
        view_matrix: scan("C6 83 ? ? 00 00 01 4C 8D 05", client, rel(0x0A, 0x00, 0x04)),
        sdl_window: module_export(sdl, "SDL_GetKeyboardFocus", rel(0x02, 0x06, 0x03, 0x07)),
        global_vars: scan("48 8D 05 ? ? ? ? 45 31 E4 48 8B 00 44 8B 40 10", client, rel(0x03, 0x07)),
        vphys_world: scan_ptr("4c 8d 35 ? ? ? ? 49 8b 3e e8 ? ? ? ? 48 89 c2", client, rel(3, 7)),
        surface_properties: scan_ptr("48 8B 1D ? ? ? ? 48 85 DB 74 33 81 7B 34 ? ? ? ? 48 8D 05", client, rel(3, 7)),
        build_date: scan("4c 89 e6 e8 ? ? ? ? 48 8d 35 ? ? ? ? 48 8d 3d", engine, rel(11, 15)),
    }

    convar: ConvarOffsets {
        ffa: convar("mp_teammates_are_enemies"),
    }

    // only what the esp reads: every line here is a way for a CS2 patch to stop
    // the tool from attaching, so a dead field is a pure liability
    client: {
        controller: PlayerControllerOffsets {
            steam_id: schema("CBasePlayerController", "m_steamID"),
            money_services: schema("CCSPlayerController", "m_pInGameMoneyServices"),
            money: schema(
                "CCSPlayerController_InGameMoneyServices",
                "m_iAccount"
            ),
            pawn: schema("CBasePlayerController", "m_hPawn"),
        }
        entity: EntityOffsets {
            health: schema("C_BaseEntity", "m_iHealth"),
            max_health: schema("C_BaseEntity", "m_iMaxHealth"),
            team: schema("C_BaseEntity", "m_iTeamNum"),
            life_state: schema("C_BaseEntity", "m_lifeState"),
            game_scene_node: schema("C_BaseEntity", "m_pGameSceneNode"),
            collision: schema("C_BaseEntity", "m_pCollision"),
        }
        collision: CollisionOffsets {
            mins: schema("CCollisionProperty", "m_vecMins"),
            maxs: schema("CCollisionProperty", "m_vecMaxs"),
        }
        pawn: PawnOffsets {
            armor: schema("C_CSPlayerPawn", "m_ArmorValue"),
            eye_offset: schema("C_BaseModelEntity", "m_vecViewOffset"),
            view_angles: schema("C_BasePlayerPawn", "v_angle"),
            deathmatch_immunity: schema("C_CSPlayerPawn", "m_bGunGameImmunity"),
            observer_services: schema("C_BasePlayerPawn", "m_pObserverServices"),
            spotted_state: schema("C_CSPlayerPawn", "m_entitySpottedState"),
        }
        game_scene_node: GameSceneNodeOffsets {
            dormant: schema("CGameSceneNode", "m_bDormant"),
            origin: schema("CGameSceneNode", "m_vecAbsOrigin"),
            node_to_world: schema("CGameSceneNode", "m_nodeToWorld"),
            model_state: schema("CSkeletonInstance", "m_modelState"),
        }
        spotted_state: SpottedStateOffsets {
            mask: schema("EntitySpottedState_t", "m_bSpottedByMask"),
        }
        observer_services: ObserverServicesOffsets {
            target: schema("CPlayer_ObserverServices", "m_hObserverTarget"),
        }
        model_state: ModelState {
            skeleton_instance: schema("CBodyComponentSkeletonInstance", "m_skeletonInstance"),
        }
        entity_identity: EntityIdentityOffsets {
            size: class_size("CEntityIdentity"),
        }
    }

    physics: {
        hull: PhysHullOffsets {
            vertices: phys("RnHull_t", "m_VertexPositions"),
            edges: phys("RnHull_t", "m_Edges"),
            faces: phys("RnHull_t", "m_Faces"),
        }
        mesh: PhysMeshOffsets {
            vertices: phys("RnMesh_t", "m_Vertices"),
            triangles: phys("RnMesh_t", "m_Triangles"),
            materials: phys("RnMesh_t", "m_Materials"),
        }
    }
}

/// The popup for an offset the schema lookup could not find. A missing offset
/// used to be a warn line and a tool that never attaches, with nothing on screen.
pub fn missing_schema_offset(path: &str, class: &str, field: &str) -> crate::error::AppError {
    crate::error::AppError::new(
        format!("offset:{path}"),
        "CS2 offsets are out of date",
        format!(
            "hittawall could not find the offset `{path}` ({class}::{field}). The game was probably updated."
        ),
    )
    .details(format!("missing schema field: {class}::{field}"))
    .fix("Update hittawall to a build that matches this CS2 version.")
}

impl CS2 {
    pub fn find_offsets(&self) -> Option<Offsets> {
        let proc = &self.process;
        let mut offsets = Offsets::default();
        find_offsets_body!(proc, offsets, schema, client, physics);
        Some(offsets)
    }
}

#[cfg(test)]
mod tests {
    use super::missing_schema_offset;

    #[test]
    fn a_missing_offset_names_itself_in_the_popup() {
        let error = missing_schema_offset("pawn.armor", "C_CSPlayerPawn", "m_ArmorValue");

        assert!(
            error.message.contains("pawn.armor"),
            "the popup must name the offset that broke: {}",
            error.message
        );
        assert!(
            error.message.contains("C_CSPlayerPawn") && error.message.contains("m_ArmorValue"),
            "the popup must name the schema field too: {}",
            error.message
        );
        assert!(
            error
                .details
                .as_deref()
                .unwrap_or("")
                .contains("m_ArmorValue"),
            "the details must carry the schema field"
        );
    }

    /// Every field the schema block resolves must be one the esp actually reads:
    /// a dead field is a field Valve can rename to stop the tool from attaching.
    #[test]
    fn the_schema_block_asks_only_for_offsets_the_esp_reads() {
        assert_eq!(schema_field_paths(), REQUIRED_OFFSETS);
    }

    /// `scope.owner.field`, straight out of the `schema!` block.
    fn schema_field_paths() -> Vec<String> {
        let source = include_str!("offsets.rs");
        let start = source
            .find("schema! {\n    library")
            .expect("the schema block");
        let mut scope = String::new();
        let mut owner = String::new();
        let mut paths = Vec::new();

        for raw in source[start..].lines() {
            let line = raw.trim();
            // `client: {` opens a scope, `pawn: PawnOffsets {` an owner struct
            if let Some(scope_name) = line.strip_suffix(": {")
                && !scope_name.contains([' ', ':'])
            {
                scope = scope_name.to_owned();
                continue;
            }
            let Some((name, rest)) = line.split_once(": ") else {
                continue;
            };
            if rest.ends_with('{') {
                owner = name.to_owned();
                continue;
            }
            let is_leaf = [
                "schema(",
                "schema_add(",
                "schema_sub(",
                "phys(",
                "class_size(",
            ]
            .iter()
            .any(|kind| rest.starts_with(kind));
            if is_leaf {
                paths.push(format!("{scope}.{owner}.{name}"));
            }
        }
        paths
    }

    /// The offsets the overlay reads. Its name says it is a whitelist: adding a
    /// line here means the esp now needs it, and a CS2 patch that renames it can
    /// stop the tool from attaching.
    const REQUIRED_OFFSETS: &[&str] = &[
        "client.controller.steam_id",
        "client.controller.money_services",
        "client.controller.money",
        "client.controller.pawn",
        "client.entity.health",
        "client.entity.max_health",
        "client.entity.team",
        "client.entity.life_state",
        "client.entity.game_scene_node",
        "client.entity.collision",
        "client.collision.mins",
        "client.collision.maxs",
        "client.pawn.armor",
        "client.pawn.eye_offset",
        "client.pawn.view_angles",
        "client.pawn.deathmatch_immunity",
        "client.pawn.observer_services",
        "client.pawn.spotted_state",
        "client.game_scene_node.dormant",
        "client.game_scene_node.origin",
        "client.game_scene_node.node_to_world",
        "client.game_scene_node.model_state",
        "client.spotted_state.mask",
        "client.observer_services.target",
        "client.model_state.skeleton_instance",
        "client.entity_identity.size",
        "physics.hull.vertices",
        "physics.hull.edges",
        "physics.hull.faces",
        "physics.mesh.vertices",
        "physics.mesh.triangles",
        "physics.mesh.materials",
    ];
}
