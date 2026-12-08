use sea_orm_migration::prelude::*;

/// 应用 TUN 的网卡名改成 `<应用>-tun`。
///
/// 旧名 `landscape-tun` / `landscape-tun2` 只差一个序号，看不出网卡属于哪个
/// 应用；新名与应用 id 强绑定，`ip link` 一眼可辨。这里只改 `app_wiring`
/// 里的登记值（`link_id` 不变，路由与 scope 归属都按 id），运行中的网卡由
/// 应用下次启动按新配置重建，面板在过渡期两个名字都认。
#[derive(DeriveMigrationName)]
pub struct Migration;

const RENAMES: &[(&str, &str, &str)] =
    &[("mihomo", "landscape-tun", "mihomo-tun"), ("sing-box", "landscape-tun2", "singbox-tun")];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        for (app_id, old, new) in RENAMES {
            db.execute_unprepared(&format!(
                "UPDATE app_wiring SET iface_name = '{new}' \
                 WHERE app_id = '{app_id}' AND iface_name = '{old}'"
            ))
            .await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();
        for (app_id, old, new) in RENAMES {
            db.execute_unprepared(&format!(
                "UPDATE app_wiring SET iface_name = '{old}' \
                 WHERE app_id = '{app_id}' AND iface_name = '{new}'"
            ))
            .await?;
        }
        Ok(())
    }
}
