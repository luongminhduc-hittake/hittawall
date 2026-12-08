use std::collections::HashMap;

use glam::{Mat4, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::{
    bones::{BoneTransform, Bones},
    team::Team,
};

// lots of stuff is skipped, that is only for tcp postcard serialization
#[derive(Default, Serialize, Deserialize)]
pub struct Data {
    pub in_game: bool,
    pub is_ffa: bool,
    pub players: Vec<PlayerData>,
    pub friendlies: Vec<PlayerData>,
    pub local_player: PlayerData,
    pub map_name: String,
    #[serde(skip)]
    pub map_build_date: String,
    #[serde(skip)]
    pub view_matrix: Mat4,
    #[serde(skip)]
    pub view_angles: Vec2,
    #[serde(skip)]
    pub window_position: Vec2,
    #[serde(skip)]
    pub window_size: Vec2,
    #[serde(skip)]
    pub esp_active: bool,
}

#[derive(Default, Serialize, Deserialize)]
pub struct PlayerData {
    pub steam_id: u64,
    pub money: i32,
    pub team: Team,
    pub health: i32,
    pub max_health: i32,
    pub armor: i32,
    pub position: Vec3,
    #[serde(skip)]
    pub head: Vec3,
    #[serde(skip)]
    pub bones: HashMap<Bones, Vec3>,
    #[serde(skip)]
    pub skeleton: Vec<BoneTransform>,
    #[serde(skip)]
    pub visible: bool,
    /// obstacle layers between the eye and the checked bones, `0` = visible or unknown
    pub wall_layers: u8,
    #[serde(skip)]
    pub collision_mins: Vec3,
    #[serde(skip)]
    pub collision_maxs: Vec3,
    #[serde(skip)]
    pub collision_transform: Mat4,
}
