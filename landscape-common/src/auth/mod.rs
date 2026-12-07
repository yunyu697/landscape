use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct LoginInfo {
    pub username: String,
    pub password: String,
    /// 两步验证的 6 位动态码或一次性恢复码。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// 第二步登录时用第一步返回的短期凭证，避免把密码再传一次。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub challenge: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct LoginResult {
    pub success: bool,
    pub token: String,
    /// 密码已通过、但还需要一步验证码。此时 token 为空。
    #[serde(default)]
    pub need_totp: bool,
    /// 第二步要带回的短期凭证（5 分钟有效）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub challenge: Option<String>,
}
