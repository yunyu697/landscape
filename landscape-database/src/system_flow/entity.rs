use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

use crate::DBJson;

pub type SystemFlowModel = Model;
pub type SystemFlowEntity = Entity;
pub type SystemFlowActiveModel = ActiveModel;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "system_flow")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub system_flow_id: String,
    pub flow_id: Option<i32>,
    pub flow_config_id: Option<String>,
    pub scope_id: String,
    pub target_egress: Option<String>,
    pub fallback_action: String,
    pub match_summary_json: DBJson,
    pub match_hash: String,
    pub compiled_revision: i32,
    pub state: String,
    pub readonly: i32,
    pub last_compiled_at: Option<i64>,
    pub last_error: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {}
