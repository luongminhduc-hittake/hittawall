use crate::cs2::{
    CS2,
    entity::{GrenadeInfo, base_entity::BaseEntity, grenade_info},
};

#[derive(Clone, PartialEq)]
pub struct Smoke {
    entity: BaseEntity,
}

impl Smoke {
    pub fn new(entity: usize) -> Self {
        Self {
            entity: BaseEntity::new(entity),
        }
    }

    pub fn info(&self, cs2: &CS2) -> GrenadeInfo {
        grenade_info(self.entity, "Smoke", cs2)
    }
}
