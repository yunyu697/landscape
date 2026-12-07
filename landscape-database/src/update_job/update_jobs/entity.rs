use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

pub type UpdateJobModel = Model;
pub type UpdateJobEntity = Entity;
pub type UpdateJobActiveModel = ActiveModel;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "update_jobs")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub job_id: String,
    pub job_kind: String,
    pub app_id: String,
    pub channel: Option<String>,
    pub from_version: Option<String>,
    pub to_version: Option<String>,
    pub stage: String,
    pub interrupted_stage: Option<String>,
    pub progress: i32,
    pub mirror: Option<String>,
    pub sha256: Option<String>,
    pub bytes: Option<i64>,
    pub downtime_ms: Option<i64>,
    pub egress_before: Option<i32>,
    pub egress_after: Option<i32>,
    pub rolled_back: i32,
    pub restore_active_on_success: i32,
    pub skipped: i32,
    pub message: String,
    pub error: Option<String>,
    pub started_at: i64,
    pub finished_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {}
