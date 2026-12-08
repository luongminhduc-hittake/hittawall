use std::{collections::HashMap, ops::Deref};

use glam::{Vec2, Vec3};
use shared::{BoneTransform, Bones};
use strum::IntoEnumIterator;

use crate::{
    constants::cs2::MESH_SKELETON_BONE_COUNT,
    cs2::{CS2, entity::base_entity::BaseEntity},
};

#[derive(Clone, Copy, PartialEq)]
pub struct Player {
    controller: usize,
    pub(crate) pawn: BaseEntity,
}

impl Player {
    pub fn entity(entity: usize) -> Self {
        Self {
            controller: 0,
            pawn: BaseEntity::new(entity),
        }
    }

    #[allow(unused)]
    pub fn index(cs2: &CS2, index: usize) -> Option<Self> {
        let controller = Self::get_client_entity(cs2, index)?;
        let pawn_handle: i32 = cs2.process.read(controller + cs2.offsets.controller.pawn);
        if pawn_handle == -1 {
            return None;
        }
        Self::get_entity(cs2, pawn_handle).map(|pawn| Self {
            controller,
            pawn: BaseEntity::new(pawn),
        })
    }

    pub fn local_player(cs2: &CS2) -> Option<Self> {
        let controller = cs2.process.read(cs2.offsets.direct.local_player);
        if controller == 0 {
            return None;
        }
        let pawn_handle: i32 = cs2.process.read(controller + cs2.offsets.controller.pawn);
        if pawn_handle == -1 {
            return None;
        }
        Self::get_entity(cs2, pawn_handle).map(|pawn| Self {
            controller,
            pawn: BaseEntity::new(pawn),
        })
    }

    pub fn from_controller(controller: usize, cs2: &CS2) -> Option<Self> {
        let pawn_handle: i32 = cs2.process.read(controller + cs2.offsets.controller.pawn);
        if pawn_handle == -1 {
            return None;
        }
        Self::get_entity(cs2, pawn_handle).map(|pawn| Self {
            controller,
            pawn: BaseEntity::new(pawn),
        })
    }

    pub fn get_client_entity(cs2: &CS2, index: usize) -> Option<usize> {
        let bucket_index = index >> 9;
        let index_in_bucket = index & 0x1FF;
        let bucket_ptr: usize = cs2
            .process
            .read(cs2.offsets.interface.entity + 0x08 * bucket_index);
        if bucket_ptr == 0 {
            return None;
        }
        let entity = cs2
            .process
            .read(bucket_ptr + cs2.offsets.entity_identity.size * index_in_bucket);
        if entity == 0 {
            return None;
        }
        Some(entity)
    }

    fn get_entity(cs2: &CS2, handle: i32) -> Option<usize> {
        let index = handle as usize & 0x7FFF;
        let bucket_index = index >> 9;
        let index_in_bucket = index & 0x1FF;
        let bucket_ptr: usize = cs2
            .process
            .read(cs2.offsets.interface.entity + 8 * bucket_index);
        if bucket_ptr == 0 {
            return None;
        }

        let entity = cs2
            .process
            .read(bucket_ptr + cs2.offsets.entity_identity.size * index_in_bucket);
        if entity == 0 {
            return None;
        }
        Some(entity)
    }

    pub fn armor(&self, cs2: &CS2) -> i32 {
        cs2.process.read(*self.pawn + cs2.offsets.pawn.armor)
    }

    pub fn steam_id(&self, cs2: &CS2) -> u64 {
        cs2.process
            .read(self.controller + cs2.offsets.controller.steam_id)
    }

    pub fn money(&self, cs2: &CS2) -> i32 {
        let services: usize = cs2
            .process
            .read(self.controller + cs2.offsets.controller.money_services);
        if services == 0 {
            return 0;
        }

        cs2.process.read(services + cs2.offsets.controller.money)
    }

    /// returns a pawn-only player
    pub fn spectator_target(&self, cs2: &CS2) -> Option<Self> {
        let observer_services: usize = cs2
            .process
            .read(*self.pawn + cs2.offsets.pawn.observer_services);
        if observer_services == 0 {
            return None;
        }

        let target: i32 = cs2
            .process
            .read(observer_services + cs2.offsets.observer_services.target);
        if target == -1 {
            return None;
        }

        let pawn = Player::get_entity(cs2, target)?;
        Some(Player::entity(pawn))
    }

    pub fn deathmatch_immunity(&self, cs2: &CS2) -> bool {
        cs2.process
            .read::<u8>(*self.pawn + cs2.offsets.pawn.deathmatch_immunity)
            != 0
    }

    fn is_dormant(&self, cs2: &CS2) -> bool {
        let gs_node = self.game_scene_node(cs2);
        cs2.process
            .read::<u8>(gs_node + cs2.offsets.game_scene_node.dormant)
            != 0
    }

    pub fn eye_position(&self, cs2: &CS2) -> Vec3 {
        let position = self.position(cs2);
        let eye_offset: Vec3 = cs2.process.read(*self.pawn + cs2.offsets.pawn.eye_offset);

        position + eye_offset
    }

    pub fn bone_position(&self, cs2: &CS2, bone_index: u64) -> Vec3 {
        let gs_node = self.game_scene_node(cs2);
        let bone_data: usize = cs2.process.read(
            gs_node
                + cs2.offsets.game_scene_node.model_state
                + cs2.offsets.model_state.skeleton_instance,
        );

        if bone_data == 0 {
            return Vec3::ZERO;
        }

        cs2.process.read(bone_data + (bone_index as usize * 32))
    }

    pub fn skeleton_and_bones_with_visibility(
        &self,
        cs2: &CS2,
        local_player: &Player,
    ) -> (HashMap<Bones, Vec3>, Vec<BoneTransform>) {
        // read the skeleton once for esp and models
        let mut bones = HashMap::with_capacity(Bones::iter().len());
        let gs_node = self.game_scene_node(cs2);
        let bone_data: usize = cs2.process.read(
            gs_node
                + cs2.offsets.game_scene_node.model_state
                + cs2.offsets.model_state.skeleton_instance,
        );
        if bone_data == 0 {
            return (bones, Vec::new());
        }

        let mut skeleton = (0..MESH_SKELETON_BONE_COUNT)
            .map(|index| BoneTransform::from_memory(cs2.process.read(bone_data + index * 32)))
            .collect::<Vec<_>>();
        for bone in Bones::iter() {
            bones.insert(bone, skeleton[bone.u64() as usize].position);
        }

        let eye_position = local_player.eye_position(cs2);
        let spotted = self.spotted_mask(cs2) & (1 << cs2.local_pawn_index) != 0;
        for bone in &mut skeleton {
            bone.visibility = cs2
                .bvh
                .as_ref()
                .map(|bvh| bvh.has_line_of_sight(eye_position, bone.position) as u8 as f32)
                .unwrap_or(spotted as u8 as f32);
        }
        (bones, skeleton)
    }

    pub fn spotted_mask(&self, cs2: &CS2) -> i64 {
        cs2.process
            .read(*self.pawn + cs2.offsets.pawn.spotted_state + cs2.offsets.spotted_state.mask)
    }

    pub fn is_valid(&self, cs2: &CS2) -> bool {
        if self.is_dormant(cs2) {
            return false;
        }

        if self.health(cs2) <= 0 {
            return false;
        }

        if !self.life_state(cs2).is_alive() {
            return false;
        }

        if self.deathmatch_immunity(cs2) {
            return false;
        }

        true
    }

    pub fn view_angles(&self, cs2: &CS2) -> Vec2 {
        cs2.process.read(*self.pawn + cs2.offsets.pawn.view_angles)
    }

    fn action_tracking_services(&self, cs2: &CS2) -> usize {
        cs2.process
            .read(self.controller + cs2.offsets.controller.action_tracking_services)
    }

    #[allow(dead_code)]
    pub fn round_damage(&self, cs2: &CS2) -> Option<f32> {
        let action_tracking_services = self.action_tracking_services(cs2);
        if action_tracking_services == 0 {
            return None;
        }

        Some(
            cs2.process
                .read(action_tracking_services + cs2.offsets.action_tracking.round_damage),
        )
    }

    pub fn bone_visible(&self, cs2: &CS2, local_player: &Player, bone: u64) -> bool {
        if let Some(bvh) = &cs2.bvh {
            return bvh.has_line_of_sight(
                local_player.eye_position(cs2),
                self.bone_position(cs2, bone),
            );
        }

        (self.spotted_mask(cs2) & (1 << cs2.local_pawn_index)) != 0
    }

    pub fn visible(&self, cs2: &CS2, local_player: &Player) -> bool {
        const CHECKED_BONES: [Bones; 5] = [
            Bones::Head,
            Bones::LeftFoot,
            Bones::RightFoot,
            Bones::LeftHand,
            Bones::RightHand,
        ];

        CHECKED_BONES
            .iter()
            .any(|bone| self.bone_visible(cs2, local_player, bone.u64()))
    }
}

impl Deref for Player {
    type Target = BaseEntity;

    fn deref(&self) -> &Self::Target {
        &self.pawn
    }
}
