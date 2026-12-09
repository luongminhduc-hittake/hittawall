use crate::{
    constants::cs2::class,
    cs2::{CS2, entity::player::Player},
};

pub mod base_entity;
pub mod player;

/// Index of a pawn in the entity list, or `None` for the "no entity" handle.
fn pawn_index(handle: u32) -> Option<u64> {
    Some(u64::from((handle & 0x7FFF).checked_sub(1)?))
}

impl CS2 {
    pub fn cache_entities(&mut self) {
        self.players.clear();

        let Some(local_player) = Player::local_player(self) else {
            return;
        };

        const NUM_BUCKETS: usize = 64;
        let bucket_pointers = self
            .process
            .read_vec(self.offsets.interface.entity, 0x8 * NUM_BUCKETS);
        for bucket_index in 0..64 {
            let bucket_pointer =
                *bytemuck::from_bytes(&bucket_pointers[bucket_index * 8..(bucket_index + 1) * 8]);
            self.get_entities_in_bucket(bucket_index, bucket_pointer, &local_player);
        }
    }

    fn get_entities_in_bucket(
        &mut self,
        bucket_index: usize,
        bucket_ptr: usize,
        local_player: &Player,
    ) {
        if bucket_ptr == 0 || bucket_ptr >> 48 != 0 {
            return;
        }
        const IDENTITIES_PER_BUCKET: usize = 512;
        let bucket = self.process.read_vec(
            bucket_ptr,
            IDENTITIES_PER_BUCKET * self.offsets.entity_identity.size,
        );
        for index_in_bucket in 0..IDENTITIES_PER_BUCKET {
            let identity_offset = index_in_bucket * self.offsets.entity_identity.size;

            let entity: usize =
                *bytemuck::from_bytes(&bucket[identity_offset..identity_offset + 8]);
            if entity == 0 {
                continue;
            }

            let handle_start = identity_offset + 0x10;
            let handle: u32 = *bytemuck::from_bytes(&bucket[handle_start..handle_start + 4]);
            let handle_index = handle & 0x7FFF;
            let entity_index = (bucket_index * IDENTITIES_PER_BUCKET + index_in_bucket) as u32;
            if entity_index != handle_index {
                continue;
            }

            let vtable: usize = self.process.read(entity);
            let rtti: usize = self.process.read(vtable - 0x8);
            let name_ptr: usize = self.process.read(rtti + 0x8);
            let name = self.process.read_string(name_ptr);

            match name.as_str() {
                class::PLAYER_CONTROLLER => {
                    let Some(player) = Player::from_controller(entity, self) else {
                        continue;
                    };

                    if !player.is_valid(self) {
                        continue;
                    }

                    if player == *local_player {
                        // the null handle has no index: subtracting one from it
                        // wraps to u64::MAX and the spotted shift goes wild
                        if let Some(index) = pawn_index(handle) {
                            self.local_pawn_index = index;
                        }
                    } else {
                        self.players.push(player);
                    }
                }
                _ => {
                    // only players are tracked
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::pawn_index;

    #[test]
    fn the_null_handle_has_no_index() {
        assert_eq!(pawn_index(0), None);
        // bit 15 is the "high" flag: masked away, it leaves 0 as well
        assert_eq!(pawn_index(0x8000), None);
    }

    #[test]
    fn the_index_is_the_handle_minus_one() {
        assert_eq!(pawn_index(1), Some(0));
        assert_eq!(pawn_index(0x7FFF), Some(0x7FFE));
    }
}
