use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

use crate::DBJson;

pub type FailoverEventModel = Model;
pub type FailoverEventEntity = Entity;
pub type FailoverEventActiveModel = ActiveModel;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "failover_event")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub event_id: String,
    pub scope_id: String,
    pub event_type: String,
    pub from_egress: Option<String>,
    pub to_egress: Option<String>,
    pub reason: String,
    pub actor: String,
    pub result: String,
    pub occurred_at: i64,
    pub completed_at: Option<i64>,
    pub duration_ms: Option<i32>,
    pub detail_json: DBJson,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {}
