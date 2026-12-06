use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

pub type ScopeOwnershipModel = Model;
pub type ScopeOwnershipEntity = Entity;
pub type ScopeOwnershipActiveModel = ActiveModel;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "scope_ownership")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub scope_id: String,
    pub scope_kind: String,
    pub scope_ref: Option<String>,
    pub preferred_primary_egress: Option<String>,
    pub standby_egress: Option<String>,
    pub active_egress: Option<String>,
    pub failover_policy: String,
    pub ipv6_policy: String,
    pub state: String,
    pub maintenance: i32,
    pub last_switch_at: Option<i64>,
    pub switch_count_1h: i32,
    pub health_epoch: i32,
    pub last_reason: Option<String>,
    pub version: i32,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {}
