//! 应用配置模型。
//!
//! 设计前提：Landscape 自身承担数据面（eBPF + TC + TPROXY + DNS），
//! 因此这里的模型完全不表达「TUN / 劫持 53 / 改默认网关 / 放通防火墙」这类
//! 系统级改造，用户也不应该有机会改到这些。模型只表达「出口从哪来」和
//! 「哪些流量走哪个出口」。

use serde::{Deserialize, Serialize};

/// 规则最终指向的策略目标。用户永远只在这几个语义项之间选择，
/// 不会直接接触到策略组名或节点名。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PolicyTarget {
    /// 自动选择最优节点（默认真实出口）
    #[default]
    Auto,
    /// 强制走代理出口
    Proxy,
    /// 流媒体专用出口
    Media,
    /// AI 服务专用出口
    Ai,
    /// 直连，不经过代理
    Direct,
    /// 拒绝
    Reject,
}

impl PolicyTarget {
    pub fn group_name(self) -> &'static str {
        match self {
            PolicyTarget::Auto | PolicyTarget::Proxy => "LAND-PROXY",
            PolicyTarget::Media => "LAND-MEDIA",
            PolicyTarget::Ai => "LAND-AI",
            PolicyTarget::Direct => "DIRECT",
            PolicyTarget::Reject => "REJECT",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            PolicyTarget::Auto => "自动选择",
            PolicyTarget::Proxy => "代理",
            PolicyTarget::Media => "流媒体",
            PolicyTarget::Ai => "AI 服务",
            PolicyTarget::Direct => "直连",
            PolicyTarget::Reject => "拦截",
        }
    }
}

/// 出口来源。用户只需要给出一种。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Subscription {
    /// 订阅链接
    Provider {
        url: String,
        #[serde(default = "default_interval")]
        interval_hours: u32,
    },
    /// 单条或多条节点链接（ss / trojan / vless / hysteria2）
    Nodes { links: Vec<String> },
    /// 还没填
    None,
}

fn default_interval() -> u32 {
    12
}

impl Default for Subscription {
    fn default() -> Self {
        Subscription::None
    }
}

/// 使用场景。单选：场景决定「什么流量走代理」的骨架。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SceneId {
    /// 国内直连、国外代理
    #[default]
    Smart,
    /// 局域网外全部代理
    Global,
    /// 全部直连，只有显式规则走代理
    Direct,
    /// 智能分流 + 流媒体走专用出口
    Media,
    /// 智能分流 + AI 服务走专用出口
    Ai,
    /// 智能分流 + 游戏流量直连、降低绕路
    Gaming,
}

/// 规则集勾选（3.1）。`target` 为空表示使用该规则集预设的默认目标。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleSetChoice {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<PolicyTarget>,
}

/// 常见问题修复项（3.3）。勾选即生效，不需要用户理解规则。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FixId {
    /// OneDrive 无法同步
    OnedriveSync,
    /// iOS 无法更新 / App Store 转圈
    AppleUpdate,
    /// 微信、QQ 语音视频不通
    WechatCall,
    /// 局域网设备互访失败
    LanAccess,
    /// 游戏语音掉线
    GameVoice,
    /// ChatGPT 无法登录
    ChatgptLogin,
}

/// 自定义规则的匹配类型（3.4）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CustomRuleKind {
    Domain,
    DomainSuffix,
    DomainKeyword,
    IpCidr,
    Geosite,
    Geoip,
}

impl CustomRuleKind {
    pub fn rule_type(self) -> &'static str {
        match self {
            CustomRuleKind::Domain => "DOMAIN",
            CustomRuleKind::DomainSuffix => "DOMAIN-SUFFIX",
            CustomRuleKind::DomainKeyword => "DOMAIN-KEYWORD",
            CustomRuleKind::IpCidr => "IP-CIDR",
            CustomRuleKind::Geosite => "GEOSITE",
            CustomRuleKind::Geoip => "GEOIP",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            CustomRuleKind::Domain => "完整域名",
            CustomRuleKind::DomainSuffix => "域名后缀",
            CustomRuleKind::DomainKeyword => "域名关键字",
            CustomRuleKind::IpCidr => "IP 网段",
            CustomRuleKind::Geosite => "内置站点库",
            CustomRuleKind::Geoip => "内置 IP 库",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomRule {
    pub kind: CustomRuleKind,
    pub value: String,
    /// 不填表示跟随所属规则包的出口
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<PolicyTarget>,
    #[serde(default)]
    pub no_resolve: bool,
}

/// 一组用户自己命名的规则，勾选即启用（3.4）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomRuleSet {
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// 包级默认出口。包内规则没单独指定时用它；两者都没有才落到自动选择。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<PolicyTarget>,
    #[serde(default)]
    pub rules: Vec<CustomRule>,
}

fn default_true() -> bool {
    true
}

/// 用户上传的自有配置（3.2）。只保存原文，编译时抽取可用部分。
///
/// 一个应用可以存多份（配置文件库），`active_import` 指向当前生效的那份。
/// 老数据只有 `source_name` + `raw`，这里都给了默认值，读旧 `profile.json` 不会失败。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedConfig {
    /// 库内唯一键；老数据没有，读进来后由前端补一个
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub source_name: String,
    pub raw: String,
    /// 导入时间，unix 秒；0 表示老数据没记
    #[serde(default)]
    pub imported_at: i64,
    /// 来源：upload / paste / runtime；老数据为空
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// 覆写规则版本：0 表示还是原件（老数据），读进来时补一次覆写
    #[serde(default)]
    pub schema: u32,
    /// 导入时做掉的覆写条数，界面上直接显示「已覆写 N 项」
    #[serde(default)]
    pub overwrite_count: u32,
}

/// mihomo 应用配置。这份结构就是「用户的选择」，落到
/// `/root/.landscape-router/apps/mihomo/profile.json`，
/// 配置文件本身是它的编译产物，永远可以被重新生成。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MihomoProfile {
    #[serde(default)]
    pub subscription: Subscription,
    #[serde(default)]
    pub scene: SceneId,
    #[serde(default)]
    pub rule_sets: Vec<RuleSetChoice>,
    #[serde(default)]
    pub fixes: Vec<FixId>,
    #[serde(default)]
    pub custom_rule_sets: Vec<CustomRuleSet>,
    /// 配置文件库：用户可以放多份，随时切换
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imports: Vec<ImportedConfig>,
    /// 当前生效那份的 id；为空时回落到老的单份 `imported`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_import: Option<String>,
    /// 老字段：升级前只有一份配置的情况，新写入不再产生
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub imported: Option<ImportedConfig>,
    /// 控制器密钥。`external-controller` 只监听回环，但回环对**本机所有进程**开放，
    /// 没有密钥时任何一个本地进程都能 `PUT /proxies/...` 换掉出口。
    /// 首次保存配置时由 webserver 生成，面板读配置里的同一份去带鉴权头。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub controller_secret: String,
    /// 开一张 TUN 网卡给局域网用。默认关闭：mixed-port 只监听回环，同一网段的
    /// 设备默认根本走不到它，这不是「配置漏了」而是范围如此。
    /// 打开后由 Landscape 的流量规则把局域网流量接到这张网卡；这里刻意不写
    /// `auto-route`，避免 mihomo 自己接管整机路由、把远程管理连接一起劫走。
    #[serde(default)]
    pub tun_enabled: bool,
}

impl Default for MihomoProfile {
    fn default() -> Self {
        Self {
            subscription: Subscription::None,
            scene: SceneId::Smart,
            rule_sets: vec![],
            fixes: vec![],
            custom_rule_sets: vec![],
            imports: vec![],
            active_import: None,
            imported: None,
            controller_secret: String::new(),
            tun_enabled: false,
        }
    }
}

impl MihomoProfile {
    /// 当前生效的那份配置文件。优先级：`active_import` 指向的库内条目 →
    /// 库里第一条 → 老的单份 `imported`。三者都没有就是没导入。
    pub fn active_imported(&self) -> Option<&ImportedConfig> {
        if let Some(id) = self.active_import.as_deref() {
            if let Some(hit) = self.imports.iter().find(|c| c.id == id) {
                return Some(hit);
            }
        }
        if let Some(first) = self.imports.first() {
            return Some(first);
        }
        self.imported.as_ref()
    }
    /// 是否已经具备「能跑起来」的最小条件。
    ///
    /// 两条路都算：订阅里有地址/节点链接，或者配置文件库里有一份
    /// 能解析出节点的覆写件。只看订阅的话，用户明明导入了一份能跑的
    /// 配置，卡片会一直显示「未就绪」。
    pub fn is_ready(&self) -> bool {
        let from_subscription = match &self.subscription {
            Subscription::Provider { url, .. } => !url.trim().is_empty(),
            Subscription::Nodes { links } => links.iter().any(|l| !l.trim().is_empty()),
            Subscription::None => false,
        };
        from_subscription
            || self
                .imports
                .iter()
                .chain(self.imported.iter())
                .any(|i| !crate::compile::proxy_names(&i.raw).is_empty())
    }
}
