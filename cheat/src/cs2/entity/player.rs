use std::{collections::HashMap, ops::Deref};

use glam::{Vec2, Vec3};
use shared::{BoneTransform, Bones};
use strum::IntoEnumIterator;

use crate::{
    constants::cs2::MESH_SKELETON_BONE_COUNT,
    cs2::{CS2, entity::base_entity::BaseEntity},
    parser::bvh::{Bvh, BvhHit},
};

const CHECKED_BONES: [Bones; 5] = [
    Bones::Head,
    Bones::LeftFoot,
    Bones::RightFoot,
    Bones::LeftHand,
    Bones::RightHand,
];

/// largest number of obstacle layers between the eye and `CHECKED_BONES`; `None` when any
/// checked bone is visible, missing from `bones`, or the mesh could not be measured.
///
/// A layer is one connected obstacle along a ray: consecutive surface crossings whose
/// perpendicular distance is above `thickness` start a new layer.
fn wall_layers_from_mesh(
    bvh: &Bvh,
    eye: Vec3,
    bones: &HashMap<Bones, Vec3>,
    thickness: f32,
    hits: &mut Vec<BvhHit>,
) -> Option<u8> {
    let mut layers: Option<u8> = None;
    for bone in CHECKED_BONES {
        let position = *bones.get(&bone)?;
        let count = if thickness <= 0.0 {
            // thickness check disabled: only "something is in the way" matters
            bvh.first_hit_distance(eye, position)?;
            1
        } else {
            if !bvh.segment_hits(eye, position, hits) || hits.is_empty() {
                return None;
            }
            let mut count = 1;
            for pair in hits.windows(2) {
                let span = (pair[1].t - pair[0].t) * pair[0].incidence;
                if span > thickness {
                    count += 1;
                }
            }
            count
        };
        layers = Some(layers.map_or(count, |current| current.max(count)));
    }
    layers
}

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
        bone_visibility: bool,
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

        if !bone_visibility {
            for bone in &mut skeleton {
                bone.visibility = 0.0;
            }
            return (bones, skeleton);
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
        CHECKED_BONES
            .iter()
            .any(|bone| self.bone_visible(cs2, local_player, bone.u64()))
    }

    /// `Some(layers)` only when every `CHECKED_BONES` bone is obstructed.
    /// `None` when a bone is visible, the map mesh is missing, or bones could not be read.
    pub fn wall_layers(
        &self,
        cs2: &CS2,
        local_player: &Player,
        bones: &HashMap<Bones, Vec3>,
        thickness: f32,
        hits: &mut Vec<BvhHit>,
    ) -> Option<u8> {
        let bvh = cs2.bvh.as_ref()?;
        wall_layers_from_mesh(bvh, local_player.eye_position(cs2), bones, thickness, hits)
    }
}

impl Deref for Player {
    type Target = BaseEntity;

    fn deref(&self) -> &Self::Target {
        &self.pawn
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use glam::Vec3;
    use shared::Bones;

    use super::{CHECKED_BONES, wall_layers_from_mesh};
    use crate::parser::bvh::{Bvh, Triangle};

    /// tấm tường ở mặt phẳng `x`, đủ rộng để mọi tia gần trục x đều trúng
    fn wall_at(x: f32) -> Triangle {
        Triangle::new(
            Vec3::new(x, -50.0, -50.0),
            Vec3::new(x, 50.0, -50.0),
            Vec3::new(x, 0.0, 50.0),
            0,
            0,
        )
    }

    fn mesh() -> Bvh {
        let mut bvh = Bvh::new();
        bvh.set(vec![wall_at(100.0)], Vec::new());
        bvh.build();
        bvh
    }

    fn mesh_of(triangles: Vec<Triangle>) -> Bvh {
        let mut bvh = Bvh::new();
        bvh.set(triangles, Vec::new());
        bvh.build();
        bvh
    }

    /// tấm nghiêng 60° so với trục x nên `|cos|` với tia `+x` là 0.5; đi qua `center`
    fn tilted_wall(center: Vec3) -> Triangle {
        let s = 3.0f32.sqrt() / 2.0;
        let tangent = Vec3::new(-s, 0.5, 0.0);
        let up = Vec3::new(0.0, 0.0, 1.0);
        Triangle::new(
            center - tangent * 200.0 - up * 200.0,
            center + tangent * 200.0 - up * 200.0,
            center + up * 200.0,
            0,
            0,
        )
    }

    /// tấm hẹp theo trục y (chỉ phủ `y ∈ [-5, 5]`): tia lệch trên 5 unit theo y sẽ trượt
    fn narrow_wall_at(x: f32) -> Triangle {
        Triangle::new(
            Vec3::new(x, -5.0, -50.0),
            Vec3::new(x, 5.0, -50.0),
            Vec3::new(x, 0.0, 50.0),
            0,
            0,
        )
    }

    fn layers(bvh: &Bvh, bones: &HashMap<Bones, Vec3>, thickness: f32) -> Option<u8> {
        wall_layers_from_mesh(bvh, Vec3::ZERO, bones, thickness, &mut Vec::new())
    }

    #[test]
    fn wall_layers_counts_one_slab_as_one_layer() {
        let bvh = mesh_of(vec![wall_at(100.0), wall_at(110.0)]);
        let bones = bones([Vec3::new(400.0, 0.0, 0.0); 5]);

        assert_eq!(
            layers(&bvh, &bones, 32.0),
            Some(1),
            "mot cum (2 mat cat cach 10) la mot lop"
        );
    }

    #[test]
    fn wall_layers_keeps_a_slab_exactly_at_the_limit_as_one_layer() {
        let bvh = mesh_of(vec![wall_at(100.0), wall_at(132.0)]);
        let bones = bones([Vec3::new(400.0, 0.0, 0.0); 5]);

        assert_eq!(
            layers(&bvh, &bones, 32.0),
            Some(1),
            "span dung bang nguong van la mot lop (so sanh la >, khong phai >=)"
        );
    }

    #[test]
    fn wall_layers_counts_two_separated_slabs_as_two() {
        let bvh = mesh_of(vec![
            wall_at(100.0),
            wall_at(110.0),
            wall_at(300.0),
            wall_at(310.0),
        ]);
        let bones = bones([Vec3::new(400.0, 0.0, 0.0); 5]);

        assert_eq!(
            layers(&bvh, &bones, 32.0),
            Some(2),
            "hai cum tach hoan toan la hai lop"
        );
    }

    #[test]
    fn wall_layers_rejects_a_slab_thicker_than_the_limit() {
        let bvh = mesh_of(vec![wall_at(100.0), wall_at(200.0)]);
        let bones = bones([Vec3::new(400.0, 0.0, 0.0); 5]);

        assert_eq!(
            layers(&bvh, &bones, 32.0),
            Some(2),
            "tuong day 100 > 32 nen bi coi la hai lop"
        );
    }

    #[test]
    fn wall_layers_divides_by_incidence() {
        let s = 3.0f32.sqrt() / 2.0;
        let normal = Vec3::new(0.5, s, 0.0);
        let first = Vec3::new(100.0, 0.0, 0.0);
        // cach vuong goc 24 ⇒ doc theo tia la 48 (chia |cos| = 0.5)
        let second = first + normal * 24.0;
        let bvh = mesh_of(vec![tilted_wall(first), tilted_wall(second)]);
        let bones = bones([Vec3::new(400.0, 0.0, 0.0); 5]);

        assert_eq!(
            layers(&bvh, &bones, 32.0),
            Some(1),
            "do day vuong goc 24 <= 32 du Δt = 48"
        );
    }

    #[test]
    fn wall_layers_takes_the_max_over_bones() {
        let bvh = mesh_of(vec![
            wall_at(100.0),
            wall_at(110.0),
            narrow_wall_at(300.0),
            narrow_wall_at(310.0),
        ]);
        let bones = bones([
            Vec3::new(400.0, 0.0, 0.0),
            Vec3::new(400.0, 20.0, 0.0),
            Vec3::new(400.0, 20.0, 0.0),
            Vec3::new(400.0, 20.0, 0.0),
            Vec3::new(400.0, 20.0, 0.0),
        ]);

        assert_eq!(
            layers(&bvh, &bones, 32.0),
            Some(2),
            "mot bone sau hai lop la ca player hai lop (max, khong phai min)"
        );
    }

    #[test]
    fn wall_layers_is_none_when_a_bone_is_visible() {
        let bvh = mesh_of(vec![wall_at(100.0)]);
        let bones = bones([
            Vec3::new(300.0, 0.0, 0.0),
            Vec3::new(300.0, 0.0, 0.0),
            // tia nay ra ngoai tam tuong (truot khoi z = 50) -> khong bi chan
            Vec3::new(300.0, 0.0, 300.0),
            Vec3::new(300.0, 0.0, 0.0),
            Vec3::new(300.0, 0.0, 0.0),
        ]);

        assert_eq!(layers(&bvh, &bones, 32.0), None);
    }

    #[test]
    fn wall_layers_is_none_for_empty_bones() {
        assert_eq!(
            layers(&mesh(), &HashMap::new(), 32.0),
            None,
            "skeleton rong (bone_data == 0) khong duoc coi la dinh tuong"
        );
    }

    #[test]
    fn wall_layers_is_none_when_hits_are_truncated() {
        let slabs = (0..65)
            .map(|index| wall_at(100.0 + index as f32))
            .collect::<Vec<_>>();
        let bvh = mesh_of(slabs);
        let bones = bones([Vec3::new(400.0, 0.0, 0.0); 5]);

        assert_eq!(
            layers(&bvh, &bones, 32.0),
            None,
            "65 mat cat vuot tran 64 -> khong xac dinh, khong duoc doan"
        );
    }

    fn bones(positions: [Vec3; 5]) -> HashMap<Bones, Vec3> {
        CHECKED_BONES
            .iter()
            .zip(positions)
            .map(|(&bone, position)| (bone, position))
            .collect()
    }
}
