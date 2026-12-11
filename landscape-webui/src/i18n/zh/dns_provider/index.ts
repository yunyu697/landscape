export default {
  provider_profiles: "DNS 服务商配置",
  profile_name: "配置名称",
  profile_name_required: "配置名称不能为空",
  provider: "服务商",
  ddns_default_ttl: "DDNS TTL",
  ddns_default_ttl_hint:
    "DDNS 默认 TTL 在服务商配置上统一设置。不同 DNS 服务商可能有不同的 TTL 范围限制。",
  provider_profile: "服务商配置",
  provider_profile_required: "请选择 DNS 服务商配置",
  provider_validation_failed: "DNS 服务商凭据校验失败",
  profile_empty:
    "还没有 DNS 服务商配置。添加一个（Cloudflare、阿里云、DNSPod 等）并填好凭据后，签发证书和 DDNS 才能自动写入 TXT / A 记录。",
  page_lede:
    "统一管理各 DNS 服务商的 API 凭据，签发证书、DDNS 解析都从这里取用。",
  section_providers: "服务商",
  count_note: "共 {n} 个",
  search_ph: "搜索名称或备注",
  stat_total: "服务商配置",
  stat_total_note: "已录入的配置总数",
  stat_cred: "带 API 凭据",
  stat_cred_note: "可自动写入解析记录",
  stat_manual: "手动配置",
  stat_manual_note: "仅人工维护记录",
  stat_remark: "已填备注",
  stat_remark_note: "便于区分同名服务商",
};
