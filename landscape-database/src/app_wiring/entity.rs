use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

use crate::DBJson;

pub type AppWiringModel = Model;
pub type AppWiringEntity = Entity;
pub type AppWiringActiveModel = ActiveModel;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "app_wiring")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub wiring_id: String,
    pub app_id: String,
    pub wiring_kind: String,
    pub iface_name: String,
    pub subnet: String,
    pub link_id: String,
    pub mtu: i32,
    pub mixed_port: i32,
    pub controller_port: i32,
    pub dns_port: i32,
    pub dns_upstream: String,
    pub state: String,
    pub health_json: DBJson,
    pub last_ifindex: Option<i32>,
    pub managed_config_hash: Option<String>,
    pub last_error: Option<String>,
    pub materialized_at: Option<i64>,
    pub last_health_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
    pub readonly: i32,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {}
