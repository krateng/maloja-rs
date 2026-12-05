use sea_orm::{ActiveModelBehavior, DeriveEntityModel, DeriveRelation, EnumIter};
use serde::Serialize;
use sea_orm::entity::prelude::*;
use crate::entity::MetaKey;

#[derive(Eq, PartialEq, Hash, Debug, Clone, DeriveEntityModel, Serialize)]
#[sea_orm(table_name = "meta_versions")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub key: MetaKey,
    pub value: u32,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

