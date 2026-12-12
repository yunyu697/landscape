use sea_orm_migration::prelude::*;

use crate::tables::iface::NetIfaceConfigs;

/// `net_iface_configs` 增加 VLAN 子接口的两个字段：父网口与 802.1Q VID。
///
/// 这两列只对 `create_dev_type = vlan` 的行有值；旧行保持 NULL，启动重建时
/// 仍按原类型处理。回滚只删列，不尝试把已有的 VLAN 行降级成物理口。
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // SQLite 每次 ALTER 只能带一个选项；两列必须拆两次，否则
        // sea-query 会抛 "Sqlite doesn't support multiple alter options"。
        manager
            .alter_table(
                Table::alter()
                    .table(NetIfaceConfigs::Table)
                    .add_column(ColumnDef::new(NetIfaceConfigs::VlanParent).string().null())
                    .to_owned(),
            )
            .await?;
        manager
            .alter_table(
                Table::alter()
                    .table(NetIfaceConfigs::Table)
                    .add_column(ColumnDef::new(NetIfaceConfigs::VlanId).integer().null())
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(NetIfaceConfigs::Table)
                    .drop_column(NetIfaceConfigs::VlanParent)
                    .to_owned(),
            )
            .await?;
        manager
            .alter_table(
                Table::alter()
                    .table(NetIfaceConfigs::Table)
                    .drop_column(NetIfaceConfigs::VlanId)
                    .to_owned(),
            )
            .await
    }
}
