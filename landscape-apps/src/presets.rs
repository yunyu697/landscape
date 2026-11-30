//! 内置预设：场景、规则集、常见问题修复项。
//!
//! 这三份目录就是用户在界面上能看到的全部「选择」。新增能力只需往目录里
//! 加条目，不需要用户学习规则语法，也不需要改界面逻辑。

use crate::model::{FixId, PolicyTarget, SceneId};

/// 一条最终写入 rules 的规则。使用构造期展开，避免运行时拼接出错。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleLine(pub String);

impl RuleLine {
    pub fn new(s: impl Into<String>) -> Self {
        RuleLine(s.into())
    }
}

#[derive(Debug, Clone)]
pub struct SceneDef {
    pub id: SceneId,
    pub name_zh: &'static str,
    pub desc_zh: &'static str,
    /// 该场景在规则链最前面插入的判定
    pub rules: Vec<&'static str>,
    /// 未命中任何规则的兜底
    pub fallback: PolicyTarget,
}

pub fn scenes() -> Vec<SceneDef> {
    vec![
        SceneDef {
            id: SceneId::Smart,
            name_zh: "智能分流",
            desc_zh: "国内网站和 App 直连，境外走代理。绝大多数家庭的推荐选择。",
            rules: vec![
                "GEOSITE,cn,DIRECT",
                "GEOIP,CN,DIRECT",
            ],
            fallback: PolicyTarget::Auto,
        },
        SceneDef {
            id: SceneId::Global,
            name_zh: "全局代理",
            desc_zh: "局域网以外的所有流量都走代理，只有内网和本机地址直连。",
            rules: vec![],
            fallback: PolicyTarget::Auto,
        },
        SceneDef {
            id: SceneId::Direct,
            name_zh: "全部直连",
            desc_zh: "默认不走代理，只有你额外勾选的规则集或自定义规则会走代理。",
            rules: vec![],
            fallback: PolicyTarget::Direct,
        },
        SceneDef {
            id: SceneId::Media,
            name_zh: "流媒体优先",
            desc_zh: "在智能分流基础上，Netflix、Disney+、YouTube 等走流媒体专用出口。",
            rules: vec![
                "GEOSITE,cn,DIRECT",
                "GEOIP,CN,DIRECT",
            ],
            fallback: PolicyTarget::Auto,
        },
        SceneDef {
            id: SceneId::Ai,
            name_zh: "AI 服务优先",
            desc_zh: "在智能分流基础上，OpenAI、Claude、Gemini 等固定走 AI 专用出口。",
            rules: vec![
                "GEOSITE,cn,DIRECT",
                "GEOIP,CN,DIRECT",
            ],
            fallback: PolicyTarget::Auto,
        },
        SceneDef {
            id: SceneId::Gaming,
            name_zh: "游戏低延迟",
            desc_zh: "在智能分流基础上，游戏平台与语音流量直连，减少中转绕路。",
            rules: vec![
                "GEOSITE,cn,DIRECT",
                "GEOIP,CN,DIRECT",
                "GEOSITE,category-games,DIRECT",
            ],
            fallback: PolicyTarget::Auto,
        },
    ]
}

pub fn scene_def(id: SceneId) -> SceneDef {
    scenes()
        .into_iter()
        .find(|s| s.id == id)
        .expect("every SceneId has a definition")
}

#[derive(Debug, Clone)]
pub struct RuleSetDef {
    pub id: &'static str,
    pub name_zh: &'static str,
    pub note_zh: &'static str,
    /// 展开后的规则模板，`{}` 会被替换成目标策略组名
    pub rules: Vec<&'static str>,
    pub default_target: PolicyTarget,
}

pub fn rule_sets() -> Vec<RuleSetDef> {
    vec![
        RuleSetDef {
            id: "ads",
            name_zh: "广告与追踪拦截",
            note_zh: "屏蔽常见广告、统计与追踪域名，可能在少数 App 里造成图片加载异常。",
            rules: vec!["GEOSITE,category-ads-all,{}"],
            default_target: PolicyTarget::Reject,
        },
        RuleSetDef {
            id: "google",
            name_zh: "Google 全家桶",
            note_zh: "搜索、Gmail、Drive、地图统一走代理。",
            rules: vec!["GEOSITE,google,{}"],
            default_target: PolicyTarget::Proxy,
        },
        RuleSetDef {
            id: "telegram",
            name_zh: "Telegram",
            note_zh: "消息与媒体流量走代理。",
            rules: vec!["GEOSITE,telegram,{}"],
            default_target: PolicyTarget::Proxy,
        },
        RuleSetDef {
            id: "github",
            name_zh: "GitHub",
            note_zh: "代码托管、Release 下载与 raw 内容走代理。",
            rules: vec!["GEOSITE,github,{}"],
            default_target: PolicyTarget::Proxy,
        },
        RuleSetDef {
            id: "netflix",
            name_zh: "Netflix",
            note_zh: "单独指定出口，避免和普通流量抢同一条线路。",
            rules: vec!["GEOSITE,netflix,{}"],
            default_target: PolicyTarget::Media,
        },
        RuleSetDef {
            id: "disney",
            name_zh: "Disney+",
            note_zh: "单独指定出口，配合地区节点使用。",
            rules: vec!["GEOSITE,disney,{}"],
            default_target: PolicyTarget::Media,
        },
        RuleSetDef {
            id: "youtube",
            name_zh: "YouTube",
            note_zh: "视频流量走流媒体出口。",
            rules: vec!["GEOSITE,youtube,{}"],
            default_target: PolicyTarget::Media,
        },
        RuleSetDef {
            id: "spotify",
            name_zh: "Spotify",
            note_zh: "音乐流媒体走媒体出口。",
            rules: vec!["GEOSITE,spotify,{}"],
            default_target: PolicyTarget::Media,
        },
        RuleSetDef {
            id: "openai",
            name_zh: "OpenAI / ChatGPT",
            note_zh: "固定走 AI 出口，避免中途换 IP 导致掉登录。",
            rules: vec!["GEOSITE,openai,{}"],
            default_target: PolicyTarget::Ai,
        },
        RuleSetDef {
            id: "claude",
            name_zh: "Claude",
            note_zh: "固定走 AI 出口。",
            rules: vec!["GEOSITE,anthropic,{}"],
            default_target: PolicyTarget::Ai,
        },
        RuleSetDef {
            id: "apple",
            name_zh: "Apple 服务直连",
            note_zh: "App Store、iCloud、系统更新走直连，速度更快也更稳。",
            rules: vec!["GEOSITE,apple,{}"],
            default_target: PolicyTarget::Direct,
        },
        RuleSetDef {
            id: "microsoft",
            name_zh: "微软服务直连",
            note_zh: "Office、Windows 更新走直连。",
            rules: vec!["GEOSITE,microsoft,{}"],
            default_target: PolicyTarget::Direct,
        },
        RuleSetDef {
            id: "games",
            name_zh: "游戏平台直连",
            note_zh: "Steam、Epic、主机商店走直连，减少中转延迟。",
            rules: vec!["GEOSITE,category-games,{}"],
            default_target: PolicyTarget::Direct,
        },
    ]
}

pub fn rule_set_def(id: &str) -> Option<RuleSetDef> {
    rule_sets().into_iter().find(|d| d.id == id)
}

#[derive(Debug, Clone)]
pub struct FixDef {
    pub id: FixId,
    pub name_zh: &'static str,
    pub symptom_zh: &'static str,
    pub rules: Vec<&'static str>,
}

pub fn fixes() -> Vec<FixDef> {
    vec![
        FixDef {
            id: FixId::OnedriveSync,
            name_zh: "OneDrive 无法同步",
            symptom_zh: "一直显示正在同步、文件状态卡在云朵图标。",
            rules: vec![
                "DOMAIN-SUFFIX,live.com,DIRECT",
                "DOMAIN-SUFFIX,onedrive.live.com,DIRECT",
                "DOMAIN-SUFFIX,storage.live.com,DIRECT",
                "DOMAIN-SUFFIX,sharepoint.com,DIRECT",
                "DOMAIN-SUFFIX,livefilestore.com,DIRECT",
                "DOMAIN-SUFFIX,1drv.ms,DIRECT",
            ],
        },
        FixDef {
            id: FixId::AppleUpdate,
            name_zh: "iOS 无法更新 / App Store 转圈",
            symptom_zh: "系统更新卡在准备阶段，商店一直转圈。",
            rules: vec![
                "DOMAIN-SUFFIX,apple.com,DIRECT",
                "DOMAIN-SUFFIX,mzstatic.com,DIRECT",
                "DOMAIN-SUFFIX,cdn-apple.com,DIRECT",
                "DOMAIN-SUFFIX,icloud.com,DIRECT",
                "DOMAIN-SUFFIX,icloud-content.com,DIRECT",
            ],
        },
        FixDef {
            id: FixId::WechatCall,
            name_zh: "微信 / QQ 语音视频不通",
            symptom_zh: "能发消息，但语音、视频通话连不上或没声音。",
            rules: vec![
                "DOMAIN-SUFFIX,weixin.qq.com,DIRECT",
                "DOMAIN-SUFFIX,wechat.com,DIRECT",
                "DOMAIN-SUFFIX,qq.com,DIRECT",
                "DOMAIN-SUFFIX,gtimg.cn,DIRECT",
                "IP-CIDR,203.205.192.0/18,DIRECT,no-resolve",
            ],
        },
        FixDef {
            id: FixId::LanAccess,
            name_zh: "局域网设备互访失败",
            symptom_zh: "家里 NAS、打印机、摄像头在开了代理后访问不到。",
            rules: vec![
                "IP-CIDR,10.0.0.0/8,DIRECT,no-resolve",
                "IP-CIDR,172.16.0.0/12,DIRECT,no-resolve",
                "IP-CIDR,192.168.0.0/16,DIRECT,no-resolve",
                "DOMAIN-SUFFIX,local,DIRECT",
                "DOMAIN-SUFFIX,lan,DIRECT",
            ],
        },
        FixDef {
            id: FixId::GameVoice,
            name_zh: "游戏语音掉线",
            symptom_zh: "游戏能进，但语音频道断断续续或听不到人。",
            rules: vec![
                "DOMAIN-SUFFIX,discord.com,DIRECT",
                "DOMAIN-SUFFIX,discordapp.com,DIRECT",
                "IP-CIDR,66.22.192.0/18,DIRECT,no-resolve",
            ],
        },
        FixDef {
            id: FixId::ChatgptLogin,
            name_zh: "ChatGPT 无法登录 / 一直验证",
            symptom_zh: "登录页反复人机验证，或提示所在地区不可用。",
            rules: vec![
                "DOMAIN-SUFFIX,openai.com,{ai}",
                "DOMAIN-SUFFIX,chatgpt.com,{ai}",
                "DOMAIN-SUFFIX,oaistatic.com,{ai}",
                "DOMAIN-SUFFIX,oaiusercontent.com,{ai}",
                "DOMAIN-SUFFIX,auth0.com,{ai}",
            ],
        },
    ]
}

pub fn fix_def(id: FixId) -> Option<FixDef> {
    fixes().into_iter().find(|d| d.id == id)
}
