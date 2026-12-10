use crate::{
    constants::cs2,
    cs2::{CS2, schema::Schema},
    error::AppError,
};

/// How many offsets the popup spells out before it switches to "and N more". The
/// window is 750x450, so a longer list would grow past it; the Details section and
/// `hittawall.log` keep every line.
pub(crate) const LISTED_IN_MESSAGE: usize = 6;

/// The one popup id for a broken offset set. It is cleared when a resolve finds
/// every offset, so the next game update is not swallowed by the sink's dedupe.
const OFFSETS_ERROR_ID: &str = "offsets";

/// Every offset one resolve could not find. The resolve loop keeps going instead
/// of bailing on the first one, so the user sees the whole set in one popup
/// rather than one popup per restart.
#[derive(Default)]
pub struct MissingOffsets {
    entries: Vec<MissingOffset>,
}

struct MissingOffset {
    path: String,
    detail: String,
}

impl MissingOffsets {
    pub(crate) fn record(&mut self, path: impl Into<String>, detail: impl Into<String>) {
        self.entries.push(MissingOffset {
            path: path.into(),
            detail: detail.into(),
        });
    }

    fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Ends one resolve. A missing offset is one popup; a build that matches again
    /// clears the popup id, because a popup that is never resolved would swallow
    /// every later break the sink dedupes by id.
    pub fn finish(&self) {
        let Some(error) = self.to_error() else {
            crate::error::resolve(OFFSETS_ERROR_ID);
            return;
        };
        // the popup is deduped by id and so is the log: a failure that persists
        // reports again every five seconds and must not write the list every time
        if crate::error::report(error) {
            self.log_entries();
        }
    }

    /// Every entry, uncut: the popup drops the tail, the log keeps it.
    fn log_entries(&self) {
        for entry in &self.entries {
            utils::warn!("missing offset: {} ({})", entry.path, entry.detail);
        }
    }

    /// `None` when nothing is missing: a resolve that found every offset must read
    /// exactly as it did before the list was grouped.
    pub(crate) fn to_error(&self) -> Option<AppError> {
        if self.entries.is_empty() {
            return None;
        }
        let count = self.entries.len();
        let mut lines: Vec<String> = self
            .entries
            .iter()
            .take(LISTED_IN_MESSAGE)
            .map(|entry| format!("- {} {}", entry.path, entry.detail))
            .collect();
        let hidden = count - LISTED_IN_MESSAGE.min(count);
        if hidden > 0 {
            lines.push(format!("- and {hidden} more"));
        }
        Some(
            AppError::new(
                OFFSETS_ERROR_ID,
                "CS2 offsets are out of date",
                format!(
                    "hittawall could not find {count} offset{} this build of the game needs. \
                     The game was probably updated.\n\n{}",
                    if count == 1 { "" } else { "s" },
                    lines.join("\n"),
                ),
            )
            .details(
                self.entries
                    .iter()
                    .map(|entry| format!("{} ({})", entry.path, entry.detail))
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
            .fix("Update hittawall to a build that matches this CS2 version.")
            .fix("hittawall.log lists every missing offset, including the ones the popup cuts."),
        )
    }
}

macro_rules! resolve_field {
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, lib ($lib:ident)) => {{
        $off.$field.$fdef = $proc.module_base_address(cs2::$lib)?;
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, interface ($lib:ident, $name:literal)) => {{
        // every `?` here fails this one field: `field_stmt!` records why and the
        // resolve carries on to the next one
        $off.$field.$fdef = $proc.get_interface_offset($off.library.$lib, $name)?;
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, convar ($name:literal)) => {{
        $off.$field.$fdef = $proc.get_convar($off.interface.cvar, $name)?;
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, scan ($sig:literal, $lib:ident, rel($a:literal, $b:literal))) => {{
        let $fdef = $proc.scan($sig, $off.library.$lib)?;
        $off.$field.$fdef = $proc.get_relative_address($fdef, $a, $b);
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, scan ($sig:literal, $lib:ident, rel($a:literal, $b:literal, $c:literal))) => {{
        let $fdef = $proc.scan($sig, $off.library.$lib)?;
        $off.$field.$fdef = $proc.get_relative_address($fdef + $a, $b, $c);
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, scan_ptr ($sig:literal, $lib:ident, rel($a:literal, $b:literal))) => {{
        let $fdef = $proc.scan($sig, $off.library.$lib)?;
        let $fdef = $proc.get_relative_address($fdef, $a, $b);
        $off.$field.$fdef = $proc.read($fdef);
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, class_size ($class:literal)) => {{
        $off.$field.$fdef = $client.get_class($class)?.size() as _;
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, fixed ($value:literal)) => {{
        $off.$field.$fdef = $value;
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, schema ($class:literal, $field_name:literal)) => {{
        $off.$field.$fdef = $client.get($class, $field_name)?;
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, phys ($class:literal, $field_name:literal)) => {{
        $off.$field.$fdef = $physics.get($class, $field_name)?;
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, schema_sub ($class:literal, $field_name:literal, $sub:literal)) => {{
        $off.$field.$fdef = match $client.get($class, $field_name) {{
            Some(offset) => offset - $sub,
            None => {{
                return None;
            }}
        }};
    }};
    ($proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, schema_add ($class:literal, $field_name:literal, $add:literal)) => {{
        $off.$field.$fdef = match $client.get($class, $field_name) {{
            Some(offset) => offset + $add,
            None => {{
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
        let window = $proc.get_module_export($off.library.$lib, $name)?;
        let window = $proc.get_relative_address(window, $a, $b);
        let window = $proc.read(window);
        $off.$field.$fdef = $proc.get_relative_address(window, $c, $d);
    }};
}

/// One field statement. The arms above stay quiet: a missing offset is recorded
/// here once, and `MissingOffsets::finish` is the only thing that writes about it.
/// Logging from the arms too meant a line per field per five second retry. The resolve runs inside its own scope and hands the
/// failure to `$missing` instead of returning it: a field that a game update
/// broke must not hide the fields behind it, or the user only ever sees the
/// first missing offset and has to restart the game once per offset.
macro_rules! field_stmt {
    ($missing:ident, $proc:ident, $off:ident, $client:ident, $physics:ident, $field:ident, $fdef:ident, $kind:ident $args:tt) => {{
        let mut resolve = || -> Option<()> {
            resolve_field!($proc, $off, $client, $physics, $field, $fdef, $kind $args);
            Some(())
        };
        let resolved = resolve();
        if resolved.is_none() {
            $missing.record(
                concat!(stringify!($field), ".", stringify!($fdef)),
                stringify!($kind $args),
            );
        }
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

    (@fn $proc:ident $off:ident $schema:ident $client:ident $physics:ident $missing:ident $field:ident : $name:ident { $($fdef:ident : $kind:ident $args:tt ,)* } $($rest:tt)+) => {
        $(field_stmt!($missing, $proc, $off, $client, $physics, $field, $fdef, $kind $args);)*
        schema!(@fn $proc $off $schema $client $physics $missing $($rest)*);
    };
    (@fn $proc:ident $off:ident $schema:ident $client:ident $physics:ident $missing:ident $field:ident : $name:ident { $($fdef:ident : $kind:ident $args:tt ,)* }) => {
        $(field_stmt!($missing, $proc, $off, $client, $physics, $field, $fdef, $kind $args);)*
    };
    (@fn $proc:ident $off:ident $schema:ident $client:ident $physics:ident $missing:ident client: { $($inner:tt)* } $($rest:tt)+) => {
        let Some($schema) = Schema::new($proc, $off.library.schema) else {
            $missing.record("schema", "the schema module could not be read");
            return None;
        };
        let Some($client) = $schema.get_library(cs2::CLIENT_LIB) else {
            $missing.record("schema.client", "the client schema scope is missing");
            return None;
        };
        schema!(@fn $proc $off $schema $client $physics $missing $($inner)* $($rest)*);
    };
    (@fn $proc:ident $off:ident $schema:ident $client:ident $physics:ident $missing:ident client: { $($inner:tt)* }) => {
        let Some($schema) = Schema::new($proc, $off.library.schema) else {
            $missing.record("schema", "the schema module could not be read");
            return None;
        };
        let Some($client) = $schema.get_library(cs2::CLIENT_LIB) else {
            $missing.record("schema.client", "the client schema scope is missing");
            return None;
        };
        schema!(@fn $proc $off $schema $client $physics $missing $($inner)*)
    };
    (@fn $proc:ident $off:ident $schema:ident $client:ident $physics:ident $missing:ident physics: { $($inner:tt)* } $($rest:tt)+) => {
        let Some($physics) = $schema.get_library(cs2::PHYSICS_LIB) else {
            $missing.record("schema.physics", "the physics schema scope is missing");
            return None;
        };
        schema!(@fn $proc $off $schema $client $physics $missing $($inner)* $($rest)*);
    };
    (@fn $proc:ident $off:ident $schema:ident $client:ident $physics:ident $missing:ident physics: { $($inner:tt)* }) => {
        let Some($physics) = $schema.get_library(cs2::PHYSICS_LIB) else {
            $missing.record("schema.physics", "the physics schema scope is missing");
            return None;
        };
        schema!(@fn $proc $off $schema $client $physics $missing $($inner)*)
    };
    (@fn $proc:ident $off:ident $schema:ident $client:ident $physics:ident $missing:ident) => {};

    ($($group:tt)*) => {
        schema!(@struct $($group)*);
        schema!(@offsets_acc {} $($group)*);
        macro_rules! find_offsets_body {
            ($proc:ident, $off:ident, $schema:ident, $client:ident, $physics:ident, $missing:ident) => {
                schema!(@fn $proc $off $schema $client $physics $missing $($group)*)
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

impl CS2 {
    /// Resolves every offset once. A patch that renames three schema fields comes
    /// back as one popup naming all three, not as three popups five seconds apart.
    pub fn find_offsets(&self) -> Option<Offsets> {
        let proc = &self.process;
        let mut offsets = Offsets::default();
        let mut missing = MissingOffsets::default();
        let mut resolve = || -> Option<()> {
            find_offsets_body!(proc, offsets, schema, client, physics, missing);
            Some(())
        };
        let resolved = resolve();
        // one popup for the whole batch, or the id cleared when every offset is back
        missing.finish();
        // a missing offset is still a failed resolve: only the reporting changed
        (resolved.is_some() && missing.is_empty()).then_some(offsets)
    }
}

#[cfg(test)]
mod tests {
    use super::{LISTED_IN_MESSAGE, MissingOffsets, OFFSETS_ERROR_ID, Offsets};
    use crate::{constants::cs2, cs2::schema::ModuleScope, os::process::Process};

    /// The fake game: two schema fields resolve, everything else is gone, which is
    /// what a patch that renames half the netvars looks like.
    fn fake_scope(class: &str, fields: &[(&str, usize)]) -> ModuleScope {
        ModuleScope::for_test(&[(class, fields)])
    }

    /// The error sink and the log file are process wide, and the sink dedupes by
    /// id. The two tests that touch them take turns and each starts from a cleared
    /// id, so neither reads the other's popup.
    fn exclusive_sink() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

        let guard = LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        crate::error::resolve(OFFSETS_ERROR_ID);
        let _ = crate::error::drain();
        guard
    }

    /// The regression this whole buffer exists for: three broken offsets used to be
    /// three restarts, because the resolve stopped at the first `return None`. Now
    /// one resolve records all three and reports them together.
    #[test]
    fn three_missing_offsets_come_out_as_one_report() {
        // the schema lookups below never touch the process, and a real one needs a
        // live cs2: an invalid handle proves the resolve does not depend on it
        let _proc = Process::new(-1);
        let client = fake_scope("C_BasePlayerPawn", &[("v_angle", 0x88)]);
        let physics = fake_scope("RnMesh_t", &[]);
        let mut offsets = Offsets::default();
        let mut missing = MissingOffsets::default();

        // three fields the overlay reads, with their schema fields renamed away
        field_stmt!(
            missing,
            _proc,
            offsets,
            client,
            physics,
            pawn,
            armor,
            schema("C_CSPlayerPawn", "m_ArmorValue")
        );
        field_stmt!(
            missing,
            _proc,
            offsets,
            client,
            physics,
            pawn,
            view_angles,
            schema("C_BasePlayerPawn", "v_angle")
        );
        field_stmt!(
            missing,
            _proc,
            offsets,
            client,
            physics,
            entity,
            health,
            schema("C_BaseEntity", "m_iHealth")
        );
        field_stmt!(
            missing,
            _proc,
            offsets,
            client,
            physics,
            mesh,
            triangles,
            phys("RnMesh_t", "m_Triangles")
        );

        assert_eq!(
            missing.entries.len(),
            3,
            "the resolve must keep going after a missing offset: {:?}",
            missing
                .entries
                .iter()
                .map(|entry| &entry.path)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            offsets.pawn.view_angles, 0x88,
            "a field after the broken one must still resolve"
        );

        let error = missing.to_error().expect("one report, not three");
        for broken in ["pawn.armor", "entity.health", "mesh.triangles"] {
            assert!(
                error.message.contains(broken),
                "the one popup must name {broken}: {}",
                error.message
            );
        }
        assert!(
            error.message.contains("C_CSPlayerPawn") && error.message.contains("m_ArmorValue"),
            "the popup must still name the schema field: {}",
            error.message
        );
        assert!(
            error.message.contains("3 offsets"),
            "the popup must say how many broke: {}",
            error.message
        );
        assert_eq!(
            error.details.as_deref().unwrap_or("").lines().count(),
            3,
            "the details carry every entry the message may cut"
        );
    }

    /// A resolve that found everything must report nothing, and must not look like
    /// an error to the ui.
    #[test]
    fn a_resolve_that_finds_every_offset_reports_nothing() {
        let missing = MissingOffsets::default();
        assert!(missing.to_error().is_none());
    }

    /// The module base used to fail with a bare `?`: the resolve stopped and said
    /// nothing. It names itself now, so a popup is never empty.
    #[test]
    fn a_module_that_is_not_loaded_is_named_in_the_report() {
        let proc = Process::new(-1);
        // the module base is read before the schema, so no scope is used yet
        let _client = fake_scope("C_BaseEntity", &[]);
        let _physics = fake_scope("RnMesh_t", &[]);
        let mut offsets = Offsets::default();
        let mut missing = MissingOffsets::default();

        field_stmt!(
            missing,
            proc,
            offsets,
            _client,
            _physics,
            library,
            client,
            lib(CLIENT_LIB)
        );

        let error = missing.to_error().expect("a report");
        assert!(
            error.message.contains("library.client"),
            "a missing module must name itself: {}",
            error.message
        );
    }

    /// The popup cuts the list, so the log has to keep every line — and only once
    /// per break, or a broken build writes the list again every five seconds.
    #[test]
    fn the_log_keeps_every_offset_once_per_break() {
        let _sink = exclusive_sink();
        let log =
            std::env::temp_dir().join(format!("hittawall-offsets-log-{}.log", std::process::id()));
        utils::log::init_ext(
            utils::log::LoggerOptions::default()
                .level(utils::log::Level::Info)
                .file(&log)
                .truncate(true),
        )
        .expect("a log file in the temp folder");

        let mut missing = MissingOffsets::default();
        let broken: Vec<String> = (0..LISTED_IN_MESSAGE + 3)
            .map(|index| format!("client.pawn.logged_{index}"))
            .collect();
        for entry in &broken {
            missing.record(entry, "schema(\"C_CSPlayerPawn\", \"m_Gone\")");
        }

        missing.finish();
        let first = std::fs::read_to_string(&log).expect("the log file must exist");
        // the same broken build, five seconds later: no popup, so no second copy
        missing.finish();
        let retried = std::fs::read_to_string(&log).expect("the log file must exist");

        for entry in &broken {
            let line = format!("missing offset: {entry} (");
            assert_eq!(
                first.matches(&line).count(),
                1,
                "the log must keep {entry}: {first}"
            );
            assert_eq!(
                retried.matches(&line).count(),
                1,
                "a retry must not write {entry} again: {retried}"
            );
        }
        let _ = std::fs::remove_file(&log);
    }

    /// The sink dedupes popups by id, so the id has to be cleared when a resolve
    /// finds every offset: an id that is never resolved would let the first broken
    /// build swallow every later one.
    #[test]
    fn a_second_break_after_a_fixed_one_reports_again() {
        let _sink = exclusive_sink();

        // what this id did, oldest first: true is a popup, false is a resolve
        fn events() -> Vec<bool> {
            use crate::error::{ErrorEvent, drain};

            drain()
                .into_iter()
                .filter_map(|event| match event {
                    ErrorEvent::Show(error) if error.id == OFFSETS_ERROR_ID => Some(true),
                    ErrorEvent::Resolve(id) if id == OFFSETS_ERROR_ID => Some(false),
                    _ => None,
                })
                .collect()
        }

        let mut broken = MissingOffsets::default();
        broken.record("pawn.armor", "schema(\"C_CSPlayerPawn\", \"m_ArmorValue\")");

        broken.finish();
        assert_eq!(events(), vec![true], "a broken resolve raises one popup");

        // still broken, five seconds later: the retry must not stack a second popup
        broken.finish();
        assert!(events().is_empty(), "a persistent failure repeats no popup");

        // the game matches the offsets again
        MissingOffsets::default().finish();
        assert_eq!(events(), vec![false], "a fixed resolve clears the popup id");

        // a different build breaks later
        broken.finish();
        assert_eq!(
            events(),
            vec![true],
            "the next break must not be swallowed by the dedupe"
        );
    }

    /// The popup has 750x450 to work with, so the message cuts the list and says
    /// how much it cut; the details and the log keep every line.
    #[test]
    fn a_long_list_is_cut_in_the_message_and_kept_whole_in_the_details() {
        let mut missing = MissingOffsets::default();
        let broken: Vec<String> = (0..LISTED_IN_MESSAGE + 4)
            .map(|index| format!("client.pawn.field_{index}"))
            .collect();
        for path in &broken {
            missing.record(path, "schema(\"C_CSPlayerPawn\", \"m_Gone\")");
        }

        let error = missing.to_error().expect("one report");
        assert!(
            error.message.contains("and 4 more"),
            "the cut list must say how much it hides: {}",
            error.message
        );
        assert!(
            !error.message.contains("field_9"),
            "beyond the cut belongs in the details, not in the message: {}",
            error.message
        );
        let details = error.details.as_deref().unwrap_or("");
        for path in &broken {
            assert!(details.contains(path), "the details must keep {path}");
        }
        assert_eq!(details.lines().count(), broken.len());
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
