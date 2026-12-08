use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

pub type ScopeCidrModel = Model;
pub type ScopeCidrEntity = Entity;
pub type ScopeCidrActiveModel = ActiveModel;

/// 一个 scope 的成员：客户端源地址前缀。默认 scope 不落成员行。
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "scope_cidr")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub scope_id: String,
    #[sea_orm(primary_key, auto_increment = false)]
    pub cidr: String,
    pub prefixlen: i32,
    pub created_at: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {}
