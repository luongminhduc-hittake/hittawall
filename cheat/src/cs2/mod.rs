use std::time::{Duration, Instant};

use glam::{IVec2, Mat4, Vec2};
use shared::{Bones, Data, PlayerData};

use crate::{
    config::{Config, key::KeyMode, player::VisibilityMode},
    constants::cs2,
    cs2::{
        entity::player::Player, features::esp_toggle::EspToggle, input::Input, key_codes::KeyCode,
        offsets::Offsets,
    },
    os::process::Process,
    parser::{
        bvh::{Bvh, BvhHit},
        load_map, read_map, save_map,
    },
};

pub mod bvh;
pub mod class;
pub mod entity;
mod features;
mod input;
pub mod key_codes;
mod offsets;
mod schema;

pub struct CS2 {
    is_valid: bool,
    memory_error: Option<String>,
    process: Process,
    offsets: Offsets,
    input: Input,
    bvh: Option<Bvh>,
    current_bvh: String,
    local_pawn_index: u64,
    players: Vec<Player>,
    esp: EspToggle,
    last_cache: Instant,
}

impl CS2 {
    pub fn memory_error(&self) -> Option<&str> {
        self.memory_error.as_deref()
    }

    pub fn is_valid(&self) -> bool {
        self.is_valid && self.process.is_valid()
    }

    pub fn setup(&mut self) {
        let Some(process) = Process::open(cs2::PROCESS_NAME) else {
            self.is_valid = false;
            self.memory_error = None;
            return;
        };
        self.memory_error = process.mem_error().map(str::to_owned);
        utils::info!("process found, pid: {}", process.pid);
        self.process = process;

        self.offsets = match self.find_offsets() {
            Some(offsets) => offsets,
            None => {
                self.process = Process::new(-1);
                self.is_valid = false;
                return;
            }
        };
        utils::info!("offsets found");

        self.is_valid = true;
    }

    pub fn run(&mut self, config: &Config) {
        if !self.process.is_valid() {
            self.is_valid = false;
            utils::debug!("process is no longer valid");
            return;
        }

        self.input.update(&self.process, &self.offsets);

        if self.last_cache.elapsed() > Duration::from_millis(200) {
            self.cache_entities();
            self.check_bvh();
            self.last_cache = Instant::now();
        }

        self.esp_toggle(config);
    }

    pub fn data(&mut self, config: &Config, data: &mut Data) {
        data.players.clear();
        data.friendlies.clear();
        data.map_build_date.clear();

        let sdl_window: usize = self.process.read(self.offsets.direct.sdl_window);
        if sdl_window == 0 {
            data.window_position = Vec2::ZERO;
            data.window_size = Vec2::ONE;
        } else {
            data.window_position = self.process.read::<IVec2>(sdl_window + 0x18).as_vec2();
            data.window_size = self
                .process
                .read::<IVec2>(sdl_window + 0x18 + 0x08)
                .as_vec2();
        }

        let Some(local_player) = Player::local_player(self) else {
            data.in_game = false;
            return;
        };
        let spectator_target = local_player.spectator_target(self);
        if spectator_target.is_none()
            && (!local_player.team(self).is_playing() || local_player.health(self) <= 0)
        {
            data.in_game = false;
            data.esp_active = false;
            return;
        }
        let observer = spectator_target.as_ref().unwrap_or(&local_player);
        let local_team = observer.team(self);

        let is_ffa = self.is_ffa();
        let active_pawn = observer.pawn;

        let behind_wall = config.player.visibility == VisibilityMode::BehindWall;
        // mode BehindWall: điều kiện duy nhất là một lớp tường, không giới hạn tầm
        let max_distance = config.player.effective_max_distance();
        let observer_position = observer.position(self);
        let mut hits: Vec<BvhHit> = Vec::new();

        for player in &self.players {
            if spectator_target.is_some() && player.pawn == active_pawn {
                continue;
            }

            // fail-closed: a NaN distance can never pass an enabled range filter
            if max_distance > 0.0 {
                let distance = observer_position.distance(player.position(self));
                if distance.is_nan() || distance > max_distance {
                    continue;
                }
            }

            let (bones, skeleton) = player.skeleton_and_bones_with_visibility(
                self,
                observer,
                config.player.needs_bone_visibility(),
            );
            let wall_layers = if behind_wall {
                player.wall_layers(
                    self,
                    observer,
                    &bones,
                    config.player.wall_thickness,
                    &mut hits,
                )
            } else {
                None
            };
            let player_data = PlayerData {
                steam_id: player.steam_id(self),
                money: player.money(self),
                team: player.team(self),
                health: player.health(self),
                max_health: player.max_health(self),
                armor: player.armor(self),
                position: player.position(self),
                head: player.bone_position(self, Bones::Head.u64()),
                bones,
                skeleton,
                wall_layers: wall_layers.unwrap_or(0),
                visible: if behind_wall {
                    wall_layers.is_none()
                } else {
                    player.visible(self, observer)
                },
                collision_mins: player.collision_bounds(self).0,
                collision_maxs: player.collision_bounds(self).1,
                collision_transform: player.collision_transform(self),
            };

            if !is_ffa && player.team(self) == local_team {
                data.friendlies.push(player_data);
            } else {
                data.players.push(player_data);
            }
        }

        let (local_bones, local_skeleton) = local_player.skeleton_and_bones_with_visibility(
            self,
            &local_player,
            config.player.needs_bone_visibility(),
        );
        data.local_player = PlayerData {
            steam_id: local_player.steam_id(self),
            money: local_player.money(self),
            team: local_team,
            health: local_player.health(self),
            max_health: local_player.max_health(self),
            armor: local_player.armor(self),
            position: observer.position(self),
            head: local_player.bone_position(self, Bones::Head.u64()),
            bones: local_bones,
            skeleton: local_skeleton,
            wall_layers: 0,
            visible: true,
            collision_mins: local_player.collision_bounds(self).0,
            collision_maxs: local_player.collision_bounds(self).1,
            collision_transform: local_player.collision_transform(self),
        };

        data.in_game = true;
        data.is_ffa = is_ffa;
        data.map_name = self.current_map();
        data.map_build_date = self.process.read_string(self.offsets.direct.build_date);
        data.esp_active = self.esp_enabled(config);

        data.view_matrix = self.process.read::<Mat4>(self.offsets.direct.view_matrix);
        data.view_angles = local_player.view_angles(self);
    }

    pub fn new() -> Self {
        Self {
            is_valid: false,
            memory_error: None,
            process: Process::new(-1),
            offsets: Offsets::default(),
            input: Input::new(),
            bvh: None,
            current_bvh: String::new(),
            local_pawn_index: 0,
            players: Vec::with_capacity(64),
            esp: EspToggle::default(),
            last_cache: Instant::now(),
        }
    }

    fn is_ffa(&self) -> bool {
        self.process.read::<u8>(self.offsets.convar.ffa + 0x58) == 1
    }

    fn current_map(&self) -> String {
        let global_vars: usize = self.process.read(self.offsets.direct.global_vars);
        self.process
            .read_string(self.process.read(global_vars + 0x198))
    }

    fn check_bvh(&mut self) {
        let current_map = self.current_map();
        if current_map != self.current_bvh {
            let build_date = self.process.read_string(self.offsets.direct.build_date);
            self.bvh = load_map(&current_map, &build_date);
            let loaded_from_cache = self.bvh.is_some();

            if self.bvh.is_none()
                && let Some(bvh) = read_map(self)
            {
                save_map(&current_map, &build_date, &bvh);
                self.bvh = Some(bvh);
            }

            if self.bvh.is_some() {
                if loaded_from_cache {
                    utils::info!("loaded cached bvh for {current_map}");
                } else {
                    utils::info!("built bvh for {current_map}");
                }
                self.current_bvh = current_map;
            }
        }
    }

    fn check_hotkey(input: &Input, mode: KeyMode, key: KeyCode, active: &mut bool) -> bool {
        match mode {
            KeyMode::Hold => input.is_key_pressed(key),
            KeyMode::Toggle => {
                if input.key_just_pressed(key) {
                    *active = !*active;
                }
                *active
            }
        }
    }
}
