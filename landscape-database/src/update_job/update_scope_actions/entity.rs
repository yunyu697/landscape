use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

pub type UpdateScopeActionModel = Model;
pub type UpdateScopeActionEntity = Entity;
pub type UpdateScopeActionActiveModel = ActiveModel;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "update_scope_actions")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub job_id: String,
    #[sea_orm(primary_key, auto_increment = false)]
    pub scope_id: String,
    pub action_kind: String,
    pub before_active: Option<String>,
    pub before_active_app: Option<String>,
    pub switched_to: Option<String>,
    pub switched_to_app: Option<String>,
    pub fallback_action: Option<String>,
    pub restore_active: i32,
    pub result: String,
    pub error: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {}
