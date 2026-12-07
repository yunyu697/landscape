pub mod config;
pub mod health;
pub mod runtime;
pub mod runtime_status;
pub mod state;
pub mod status;

pub use config::*;
pub use health::*;
pub use runtime::*;
pub use runtime_status::*;
pub use state::*;
pub use status::*;

/// mihomo TUN 在路由层的固定链路 id。
///
/// 它不进 `wan_links` 表（那条表代表用户配置的物理/拨号链路），而是由应用启动时
/// 直接注册进路由槽。但流量规则的外键校验是**查表**的，只认表里的 id，于是会出现
/// 「路由层有、规则里选不了」的割裂。这里给校验层留一个显式的白名单：
/// 虚拟链路只按 id 认名字，不做其它推导。
pub const MIHOMO_TUN_LINK_ID: uuid::Uuid =
    uuid::Uuid::from_u128(0x6d3f_0e2a_9b41_4c07_8a55_1f2d_6c0b_7e91);

/// mihomo TUN 的网卡名，也是它出现在链路/规则里的显示名。
pub const MIHOMO_TUN_IFACE: &str = "landscape-tun";

/// 虚拟链路的 id → 名字。目前只有 mihomo TUN 一条。
pub fn virtual_link_name(link_id: &uuid::Uuid) -> Option<&'static str> {
    (*link_id == MIHOMO_TUN_LINK_ID).then_some(MIHOMO_TUN_IFACE)
}
