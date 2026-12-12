export default {
  service_edit: {
    title: "防火墙服务配置",
  },
  blacklist_edit: {
    title: "防火墙黑名单编辑",
    remark: "备注",
    source: "黑名单来源",
    add_source: "增加一条来源",
    block_all_tip: "将会阻止所有 IP 的访问",
    geo_key_required: "第 {index} 条来源: GeoIP Key 不能为空",
    ip_required: "第 {index} 条来源: IP 地址不能为空",
  },
  blacklist_card: {
    no_source_rules: "无来源规则, 没有任何作用",
  },
  card: {
    title: "防火墙",
    ip_blacklist_desc:
      "当前配置为 IP 黑名单, 命中规则的 IP 将被阻止访问. ICMP 默认不放行.",
  },
  fw_page_title: "防火墙黑名单",
  fw_page_lede:
    "命中黑名单的 IP 或 MAC 会被拦截，ICMP 默认不放行；规则可包含多条来源。",
  fw_section: "规则",
  fw_count_note: "共 {n} 条",
  fw_stat_rules: "黑名单规则",
  fw_stat_rules_note: "已配置的规则",
  fw_stat_enabled: "已启用",
  fw_stat_enabled_note: "正在拦截的规则",
  fw_stat_sources: "来源条目",
  fw_stat_sources_note: "规则下挂的来源合计",
  static_mapping_v4_empty:
    "还没有 IPv4 静态映射。添加一条后，从外部访问某个端口会被转发到内网指定设备的端口。",
  static_mapping_v6_empty:
    "还没有 IPv6 静态映射。添加一条后，从外部访问某个端口会被转发到内网指定设备的端口。",
  nat_v4_page_title: "NAT 与映射",
  nat_view_v4: "IPv4 映射",
  nat_view_v6: "IPv6 映射",
  nat_v4_page_lede:
    "把外部访问的某个端口固定转发到内网设备，可选绑定哪个 WAN 入口。",
  nat_v6_page_title: "NAT 与映射",
  nat_v6_page_lede:
    "把外部访问的某个端口固定转发到内网 IPv6 设备，用于没有 NAT 的直连场景。",
  nat_section: "映射",
  nat_count_note: "共 {n} 条",
  nat_stat_total: "映射规则",
  nat_stat_total_note: "已配置的映射",
  nat_stat_enabled: "已启用",
  nat_stat_enabled_note: "正在转发的规则",
  nat_stat_bound: "绑定 WAN",
  nat_stat_bound_note: "限定入口的规则",
  nat_stat_target: "已设目标",
  nat_stat_target_note: "指定了内网设备",
};
