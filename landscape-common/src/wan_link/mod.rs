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
///
/// 命名规则：`<应用>-tun`，与应用 id 强绑定，人一眼就能认出这张网卡属于哪个
/// 应用（历史上叫 `landscape-tun`/`landscape-tun2`，只差一个序号，看不出归属）。
/// 长度受内核 `IFNAMSIZ` 限制（≤15 字节），所以不带 `landscape-` 前缀。
pub const MIHOMO_TUN_IFACE: &str = "mihomo-tun";

/// 旧命名，仅用于识别升级前遗留的网卡；新配置一律写新名字。
pub const MIHOMO_TUN_IFACE_LEGACY: &str = "landscape-tun";

/// sing-box TUN 的固定链路 id。与 mihomo 分开：两张网卡必须能被同一条
/// `system_flow` 区分为不同的出口，切换时才不会把旧链路的默认标记留下。
pub const SINGBOX_TUN_LINK_ID: uuid::Uuid =
    uuid::Uuid::from_u128(0x8a4b_2c1d_6e3f_4a50_9b62_3c4d_5e6f_7081);

/// sing-box TUN 的网卡名，同样按 `<应用>-tun` 命名。
pub const SINGBOX_TUN_IFACE: &str = "singbox-tun";

/// 旧命名，仅用于识别升级前遗留的网卡。
pub const SINGBOX_TUN_IFACE_LEGACY: &str = "landscape-tun2";

/// 虚拟链路的 id → 名字。目前只有两张应用 TUN。
pub fn virtual_link_name(link_id: &uuid::Uuid) -> Option<&'static str> {
    if *link_id == MIHOMO_TUN_LINK_ID {
        Some(MIHOMO_TUN_IFACE)
    } else if *link_id == SINGBOX_TUN_LINK_ID {
        Some(SINGBOX_TUN_IFACE)
    } else {
        None
    }
}
