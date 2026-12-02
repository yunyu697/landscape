export default {
  tab_wan: "WAN Routes",
  tab_lan: "LAN Routes",
  ipv4_wan: "IPv4 WAN Routes",
  ipv6_wan: "IPv6 WAN Routes",
  ipv4_lan: "IPv4 LAN Routes",
  ipv6_lan: "IPv6 LAN Routes",
  owner: "Owner",
  iface: "Interface",
  iface_ip: "Interface IP",
  gateway_ip: "Gateway",
  weight: "Weight",
  health: "Health",
  health_healthy: "Healthy",
  health_unknown: "Unknown",
  health_unhealthy: "Unhealthy",
  default_route: "Default",
  source: "Source",
  docker: "Docker",
  subnet: "Subnet",
  mode: "Mode",
  mode_reachable: "Directly Reachable",
  mode_wan_reachable: "WAN Reachable",
  mode_next_hop: "Next Hop {ip}",
  empty_ipv4_wan:
    "No IPv4 upstream routes. They appear once a WAN interface gets an address and installs a default route.",
  empty_ipv6_wan:
    "No IPv6 upstream routes. They appear once the upstream hands out an IPv6 prefix.",
  empty_ipv4_lan:
    "No IPv4 LAN routes. They appear once a subnet is assigned to the local network.",
  empty_ipv6_lan:
    "No IPv6 LAN routes. They appear once a PD prefix is assigned to the LAN.",
};
