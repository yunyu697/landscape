export default {
  service_edit: {
    title: "Firewall Service Config",
  },
  blacklist_edit: {
    title: "Firewall Blacklist Editor",
    remark: "Remark",
    source: "Blacklist Source",
    add_source: "Add source",
    block_all_tip: "This will block access from all IP addresses",
    geo_key_required: "Source #{index}: GeoIP key is required",
    ip_required: "Source #{index}: IP address is required",
  },
  blacklist_card: {
    no_source_rules: "No source rules. No effect.",
  },
  card: {
    title: "Firewall",
    ip_blacklist_desc:
      "Currently configured as IP blacklist. Matched IPs will be blocked. ICMP is not allowed by default.",
  },
  fw_page_title: "Firewall blacklist",
  fw_page_lede:
    "Matched IPs or MACs are blocked; ICMP is not allowed by default. A rule can carry several sources.",
  fw_section: "Rules",
  fw_count_note: "{n} total",
  fw_stat_rules: "Blacklist rules",
  fw_stat_rules_note: "Rules configured",
  fw_stat_enabled: "Enabled",
  fw_stat_enabled_note: "Blocking right now",
  fw_stat_sources: "Sources",
  fw_stat_sources_note: "Sources across all rules",
  static_mapping_v4_empty:
    "No IPv4 static mappings yet. Add one to forward an external port to a port on a specific internal device.",
  static_mapping_v6_empty:
    "No IPv6 static mappings yet. Add one to forward an external port to a port on a specific internal device.",
  nat_v4_page_title: "NAT & Mapping",
  nat_view_v4: "IPv4 mapping",
  nat_view_v6: "IPv6 mapping",
  nat_v4_page_lede:
    "Pin an external port to an internal device, optionally bounded to one WAN link.",
  nat_v6_page_title: "NAT & Mapping",
  nat_v6_page_lede:
    "Pin an external port to an internal IPv6 device where no NAT is involved.",
  nat_section: "Mappings",
  nat_count_note: "{n} total",
  nat_stat_total: "Mapping rules",
  nat_stat_total_note: "Mappings configured",
  nat_stat_enabled: "Enabled",
  nat_stat_enabled_note: "Forwarding right now",
  nat_stat_bound: "WAN bound",
  nat_stat_bound_note: "Limited to one ingress",
  nat_stat_target: "With target",
  nat_stat_target_note: "Internal device set",
};
