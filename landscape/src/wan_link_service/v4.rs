use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::Arc;

use arc_swap::ArcSwap;
use landscape_common::LANDSCAPE_DEFAULE_DHCP_V4_CLIENT_PORT;
use landscape_common::args::LAND_HOSTNAME;
use landscape_common::dev::LandscapeInterface;
use landscape_common::service::{ServiceHandle, ServiceStatus};
use landscape_common::sys_service::route_service::{
    LanIPv6RouteKey, LanRouteInfo, LanRouteMode, RouteTargetInfo, WanRouteTarget,
};
use landscape_common::wan_link::{
    LinkStateHandle, RuntimeWanLinkConfig, RuntimeWanLinkKind, SessionIface, V4Runtime,
    WanLinkV4Model, WanV4Lease, swap_if_changed,
};
use landscape_common::wan_service::pppd::PPPDConfig;
use landscape_ebpf::chain::wan_link::WanLinkDataplane;

use crate::sys_service::route::IpRouteService;

/// v4 acquisition section. A PPP session is established while the link is
/// active (v4 or PD enabled); the default route is taken only when v4 is
/// enabled. Ethernet without acquisition intent publishes a lease-less anchor
/// only when PD needs one.
#[allow(clippy::too_many_arguments)]
pub(super) async fn run(
    iface: LandscapeInterface,
    runtime: RuntimeWanLinkConfig,
    service_status: ServiceHandle,
    route_service: IpRouteService,
    chain_dataplane: Arc<WanLinkDataplane>,
    session: Option<LinkStateHandle>,
    v4_runtime: Arc<ArcSwap<V4Runtime>>,
) {
    let attach_iface_name = runtime.attach_iface_name.clone();
    let link_id = runtime.id;
    let chain_id = runtime.link_chain_id;
    let v4_enable = runtime.v4.enable;
    let v4_model = runtime.v4.model.clone();
    let pd_enable = runtime.pd.enable;

    match runtime.kind {
        RuntimeWanLinkKind::Ethernet => {
            if !v4_enable {
                // No v4 acquisition: anchor the net iface for PD if needed.
                run_idle_until_stopped(iface, service_status, session, pd_enable, v4_runtime).await;
                return;
            }
            match v4_model {
                WanLinkV4Model::Nothing | WanLinkV4Model::Ipcp { .. } => {
                    run_idle_until_stopped(iface, service_status, session, pd_enable, v4_runtime)
                        .await;
                }
                WanLinkV4Model::Static {
                    ipv4,
                    ipv4_mask,
                    ipv6,
                    ipv6_prefix_len,
                    ipv6_default_router,
                    ipv6_default_router_ip,
                    default_router,
                    default_router_ip,
                } => {
                    run_static_v4(
                        iface,
                        link_id,
                        chain_id,
                        StaticV4Addrs { ipv4, ipv4_mask, default_router, default_router_ip },
                        static_v6_plan(
                            ipv6,
                            ipv6_prefix_len,
                            ipv6_default_router,
                            ipv6_default_router_ip,
                        ),
                        service_status,
                        route_service,
                        chain_dataplane,
                        session,
                        v4_runtime,
                    )
                    .await;
                }
                WanLinkV4Model::DhcpClient { hostname, default_router, custome_opts: _ } => {
                    run_dhcp_v4(
                        iface,
                        link_id,
                        chain_id,
                        hostname,
                        default_router,
                        service_status,
                        route_service,
                        chain_dataplane,
                        session,
                        v4_runtime,
                    )
                    .await;
                }
            }
        }
        RuntimeWanLinkKind::Pppd { ppp_iface_name, peer_id, password, ac, plugin } => {
            swap_if_changed(&v4_runtime, V4Runtime::Idle);
            let default_router =
                v4_enable && matches!(v4_model, WanLinkV4Model::Ipcp { default_router: true });
            let pppd_config = PPPDConfig {
                default_route: default_router,
                peer_id,
                password,
                ac,
                plugin,
            };
            crate::wan_service::pppd_service::run_pppd_for_link(
                attach_iface_name,
                ppp_iface_name,
                pppd_config,
                service_status,
                route_service,
                chain_dataplane,
                link_id,
                chain_id,
                session,
                v4_runtime,
            )
            .await;
        }
        RuntimeWanLinkKind::PppoeNative {
            username,
            password,
            requested_mru,
            ac_name,
            lcp_echo_interval,
            redial_backoff_base_secs,
        } => {
            swap_if_changed(&v4_runtime, V4Runtime::Idle);
            let default_router =
                v4_enable && matches!(v4_model, WanLinkV4Model::Ipcp { default_router: true });
            run_pppoe_native(
                iface,
                link_id,
                chain_id,
                username,
                password,
                requested_mru,
                ac_name,
                lcp_echo_interval,
                redial_backoff_base_secs,
                default_router,
                service_status,
                route_service,
                chain_dataplane,
                session,
                v4_runtime,
            )
            .await;
        }
    }
}

/// Idle run: the net iface is the session anchor. `publish_session` publishes a
/// lease-less anchor (for PD); otherwise the session stays down and no section
/// starts.
async fn run_idle_until_stopped(
    iface: LandscapeInterface,
    service_status: ServiceHandle,
    session: Option<LinkStateHandle>,
    publish_session: bool,
    v4_runtime: Arc<ArcSwap<V4Runtime>>,
) {
    if publish_session && let Some(session) = session.as_ref() {
        session.session_up(SessionIface::new(iface.index, iface.name.clone(), iface.mac), None);
        swap_if_changed(&v4_runtime, V4Runtime::IdleAnchor);
    } else {
        swap_if_changed(&v4_runtime, V4Runtime::Idle);
    }
    service_status.just_change_status(ServiceStatus::Running);
    service_status.stop_token().cancelled().await;
    if publish_session && let Some(session) = session.as_ref() {
        session.session_down();
    }
    swap_if_changed(&v4_runtime, V4Runtime::Stopped);
    service_status.just_change_status(ServiceStatus::Stop);
}

/// Validated static v4 addressing of a link.
struct StaticV4Addrs {
    ipv4: Option<Ipv4Addr>,
    ipv4_mask: Option<u8>,
    default_router: bool,
    default_router_ip: Option<Ipv4Addr>,
}

/// A statically configured IPv6 side of a WAN link, after validation.
///
/// Three publications are mandatory the moment the address exists, because
/// the eBPF chain drops every v6 packet the control plane has not vouched
/// for: the WAN dispatch-trie root (inbound), the host `/128` LAN row
/// (inbound to the router itself), and — only when a gateway is given —
/// the default-route target that fills `rt6_slot_map` flow 0 (outbound).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StaticV6Plan {
    addr: Ipv6Addr,
    prefix_len: u8,
    gateway: Option<Ipv6Addr>,
    /// Kernel default route is only taken when a gateway exists as well.
    default_router: bool,
}

/// `None` when the link has no usable static IPv6 address. Link-local and
/// loopback addresses are refused: they are not what the field is for, and
/// publishing a `fe80::/64` root would make the dispatch trie claim the
/// whole link-local space.
fn static_v6_plan(
    ipv6: Option<Ipv6Addr>,
    prefix_len: Option<u8>,
    default_router: bool,
    gateway: Option<Ipv6Addr>,
) -> Option<StaticV6Plan> {
    let addr = ipv6?;
    if addr.is_unspecified()
        || addr.is_loopback()
        || addr.is_multicast()
        || addr.is_unicast_link_local()
    {
        tracing::warn!(%addr, "static ipv6 address is not a global unicast address, skipped");
        return None;
    }

    let prefix_len = match prefix_len {
        None | Some(0) => 64,
        Some(len) if len <= 128 => len,
        Some(len) => {
            tracing::warn!(len, "static ipv6 prefix length out of range, falling back to /64");
            64
        }
    };

    let gateway = gateway.filter(|gw| {
        let unicast = !gw.is_unspecified() && !gw.is_loopback() && !gw.is_multicast();
        if !unicast {
            tracing::warn!(%gw, "static ipv6 gateway is not a unicast address, ignored");
        }
        unicast
    });

    Some(StaticV6Plan {
        addr,
        prefix_len,
        gateway,
        default_router: default_router && gateway.is_some(),
    })
}

#[allow(clippy::too_many_arguments)]
async fn run_static_v4(
    iface: LandscapeInterface,
    link_id: uuid::Uuid,
    chain_id: u16,
    addrs: StaticV4Addrs,
    v6: Option<StaticV6Plan>,
    service_status: ServiceHandle,
    route_service: IpRouteService,
    chain_dataplane: Arc<WanLinkDataplane>,
    session: Option<LinkStateHandle>,
    v4_runtime: Arc<ArcSwap<V4Runtime>>,
) {
    let StaticV4Addrs { ipv4, ipv4_mask, default_router, default_router_ip } = addrs;
    let (Some(ipv4), Some(ipv4_mask)) = (ipv4, ipv4_mask) else {
        tracing::warn!("static v4 model without ipv4/ipv4_mask, running idle");
        run_idle_until_stopped(iface, service_status, session, false, v4_runtime).await;
        return;
    };

    let iface_name = iface.name.clone();
    tracing::info!("set ipv4 is: {}", ipv4);
    let addr_cidr = format!("{}/{}", ipv4, ipv4_mask);
    let installed = tokio::process::Command::new("ip")
        .args(["addr", "replace", &addr_cidr, "dev", &iface_name])
        .output()
        .await
        .map(|output| {
            if !output.status.success() {
                tracing::error!(
                    "ip addr replace {} dev {} failed: {:?}",
                    addr_cidr,
                    iface_name,
                    String::from_utf8_lossy(&output.stderr)
                );
            }
            output.status.success()
        })
        .unwrap_or_else(|e| {
            tracing::error!("spawn ip addr replace failed: {:?}", e);
            false
        });
    if !installed {
        swap_if_changed(&v4_runtime, V4Runtime::Stopped);
        service_status.just_change_status(ServiceStatus::Failed);
        return;
    }

    chain_dataplane.bind_wan_ipv4(iface.index, ipv4, default_router_ip, ipv4_mask, iface.mac);

    let lan_info = LanRouteInfo {
        ifindex: iface.index,
        iface_name: iface_name.clone(),
        iface_ip: IpAddr::V4(ipv4),
        mac: iface.mac,
        prefix: ipv4_mask,
        mode: LanRouteMode::WanReachable,
    };
    route_service.insert_ipv4_lan_route(&iface_name, lan_info).await;

    if let Some(default_router_ip) = default_router_ip
        && !default_router_ip.is_broadcast()
        && !default_router_ip.is_unspecified()
        && !default_router_ip.is_loopback()
    {
        if default_router {
            tracing::info!("setting default route: {:?}", default_router_ip);
        }

        route_service
            .insert_ipv4_link_route(
                link_id,
                WanRouteTarget::link(
                    chain_id,
                    RouteTargetInfo::new_gateway_v4(
                        iface.index,
                        &iface_name,
                        iface.mac,
                        ipv4,
                        default_router_ip,
                        default_router,
                    ),
                ),
            )
            .await;
    }

    let v6_installed = match v6 {
        Some(plan) => {
            install_static_v6(&iface, link_id, chain_id, plan, &route_service, &chain_dataplane)
                .await
        }
        None => false,
    };

    if let Some(session) = session.as_ref() {
        session.session_up(
            SessionIface::new(iface.index, iface_name.clone(), iface.mac),
            Some(WanV4Lease::new(iface.index, ipv4)),
        );
    }

    swap_if_changed(&v4_runtime, V4Runtime::Static { ip: ipv4 });
    service_status.just_change_status(ServiceStatus::Running);
    service_status.stop_token().cancelled().await;

    if let Some(session) = session.as_ref() {
        session.session_down();
    }

    let _ = std::process::Command::new("ip")
        .args(["addr", "del", &format!("{}/{}", ipv4, ipv4_mask), "dev", &iface_name])
        .output();

    if v6_installed && let Some(plan) = v6 {
        uninstall_static_v6(&iface_name, link_id, plan, &route_service, &chain_dataplane).await;
    }

    route_service.remove_ipv4_link_route(link_id).await;
    route_service.remove_ipv4_lan_route(&iface_name).await;
    chain_dataplane.unbind_wan_ipv4();
    swap_if_changed(&v4_runtime, V4Runtime::Stopped);
    service_status.just_change_status(ServiceStatus::Stop);
}

async fn run_ip(cmd: &[&str]) -> bool {
    tokio::process::Command::new("ip")
        .args(cmd)
        .output()
        .await
        .map(|output| {
            if !output.status.success() {
                tracing::error!(
                    "ip {:?} failed: {:?}",
                    cmd,
                    String::from_utf8_lossy(&output.stderr)
                );
            }
            output.status.success()
        })
        .unwrap_or_else(|e| {
            tracing::error!("spawn ip {:?} failed: {:?}", cmd, e);
            false
        })
}

/// Give a statically addressed IPv6 WAN a working data plane: address, chain
/// binding (dispatch-trie root), host `/128` LAN row, and — with a gateway —
/// the kernel default route plus the flow-0 slot target that stops
/// `tc_route6_pick_wan_in_wan_egress` from dropping every v6 packet.
///
/// Returns whether anything was installed, so teardown can skip a link that
/// never had v6. Address install failing is not fatal for v4: the link stays
/// up with v4 only and the failure is logged.
async fn install_static_v6(
    iface: &LandscapeInterface,
    link_id: uuid::Uuid,
    chain_id: u16,
    plan: StaticV6Plan,
    route_service: &IpRouteService,
    chain_dataplane: &Arc<WanLinkDataplane>,
) -> bool {
    let iface_name = iface.name.clone();
    let cidr = format!("{}/{}", plan.addr, plan.prefix_len);
    if !run_ip(&["-6", "addr", "replace", &cidr, "dev", &iface_name]).await {
        return false;
    }
    tracing::info!(iface = iface_name, %cidr, "static ipv6 address installed");

    // Inbound: the dispatch trie must resolve this prefix to this chain,
    // otherwise `tc_wan_ingress_intro` silently SHOTs every reply.
    chain_dataplane.bind_wan_ipv6(iface.index, plan.addr, plan.gateway, plan.prefix_len, iface.mac);

    // Inbound to the router itself: the host `/128` row, same shape the
    // DHCPv6 PD client publishes for its derived WAN address.
    route_service
        .insert_ipv6_lan_route(
            LanIPv6RouteKey {
                iface_name: iface_name.clone(),
                subnet: plan.addr,
                prefix_len: 128,
            },
            LanRouteInfo {
                ifindex: iface.index,
                iface_name: iface_name.clone(),
                iface_ip: IpAddr::V6(plan.addr),
                mac: iface.mac,
                prefix: 128,
                mode: LanRouteMode::WanReachable,
            },
        )
        .await;

    let Some(gateway) = plan.gateway.filter(|_| plan.default_router) else {
        tracing::info!(
            iface = iface_name,
            "static ipv6 installed without a default route (no gateway)"
        );
        return true;
    };

    if !run_ip(&[
        "-6",
        "route",
        "replace",
        "default",
        "via",
        &gateway.to_string(),
        "dev",
        &iface_name,
    ])
    .await
    {
        tracing::warn!(iface = iface_name, %gateway, "default ipv6 route not installed");
        return true;
    }

    // Outbound: `rt6_slot_map` flow 0 must carry a v6 target, otherwise the
    // egress chain answers every locally originated v6 packet with
    // `DROP default flow v6, no target`.
    route_service
        .insert_ipv6_link_route(
            link_id,
            WanRouteTarget::link(
                chain_id,
                RouteTargetInfo::new_gateway_v6(
                    iface.index,
                    &iface_name,
                    iface.mac,
                    plan.addr,
                    gateway,
                    true,
                ),
            ),
        )
        .await;
    tracing::info!(iface = iface_name, %gateway, "static ipv6 default route published");
    true
}

async fn uninstall_static_v6(
    iface_name: &str,
    link_id: uuid::Uuid,
    plan: StaticV6Plan,
    route_service: &IpRouteService,
    chain_dataplane: &Arc<WanLinkDataplane>,
) {
    if plan.default_router
        && let Some(gateway) = plan.gateway
    {
        run_ip(&["-6", "route", "del", "default", "via", &gateway.to_string(), "dev", iface_name])
            .await;
        route_service.remove_ipv6_link_route(link_id).await;
    }
    route_service
        .remove_ipv6_lan_route_by_key(&LanIPv6RouteKey {
            iface_name: iface_name.to_owned(),
            subnet: plan.addr,
            prefix_len: 128,
        })
        .await;
    run_ip(&[
        "-6",
        "addr",
        "del",
        &format!("{}/{}", plan.addr, plan.prefix_len),
        "dev",
        iface_name,
    ])
    .await;
    chain_dataplane.unbind_wan_ipv6();
}

#[allow(clippy::too_many_arguments)]
async fn run_dhcp_v4(
    iface: LandscapeInterface,
    link_id: uuid::Uuid,
    chain_id: u16,
    hostname: Option<String>,
    default_router: bool,
    service_status: ServiceHandle,
    route_service: IpRouteService,
    chain_dataplane: Arc<WanLinkDataplane>,
    session: Option<LinkStateHandle>,
    v4_runtime: Arc<ArcSwap<V4Runtime>>,
) {
    if let Some(mac_addr) = iface.mac {
        let hostname = hostname.filter(|h| !h.is_empty()).unwrap_or_else(|| LAND_HOSTNAME.clone());
        let config = crate::wan_service::dhcpv4_client::DhcpV4ClientServiceRuntimeConfig {
            link_id,
            chain_id,
            ifindex: iface.index,
            iface_name: iface.name,
            mac_addr,
            client_port: LANDSCAPE_DEFAULE_DHCP_V4_CLIENT_PORT,
            hostname,
            default_router,
        };
        let services = crate::wan_service::dhcpv4_client::DhcpV4ClientServices {
            route_service,
            chain_dataplane,
            session,
            runtime: v4_runtime,
        };
        crate::wan_service::dhcpv4_client::run(config, services, service_status).await;
    } else {
        swap_if_changed(&v4_runtime, V4Runtime::Stopped);
        service_status.just_change_status(ServiceStatus::Failed);
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_pppoe_native(
    iface: LandscapeInterface,
    link_id: uuid::Uuid,
    chain_id: u16,
    username: String,
    password: String,
    requested_mru: u16,
    ac_name: Option<String>,
    lcp_echo_interval: Option<u32>,
    redial_backoff_base_secs: Option<u64>,
    default_router: bool,
    service_status: ServiceHandle,
    route_service: IpRouteService,
    chain_dataplane: Arc<WanLinkDataplane>,
    session: Option<LinkStateHandle>,
    v4_runtime: Arc<ArcSwap<V4Runtime>>,
) {
    if let Some(mac_addr) = iface.mac {
        let mut config = crate::wan_service::pppoe_client::PPPoEClientConfig::new(
            link_id,
            iface.index,
            iface.name,
            mac_addr,
            username,
            password,
            default_router,
            requested_mru,
            ac_name,
        );
        config.chain_id = chain_id;
        config.lcp_echo_interval = lcp_echo_interval.map(u64::from);
        config.redial_backoff_base_secs = redial_backoff_base_secs;
        crate::wan_service::pppoe_client::run(
            config,
            service_status,
            route_service,
            chain_dataplane,
            session,
            v4_runtime,
        )
        .await;
    } else {
        swap_if_changed(&v4_runtime, V4Runtime::Stopped);
        service_status.just_change_status(ServiceStatus::Failed);
    }
}

#[cfg(test)]
mod static_v6_tests {
    use super::*;

    fn addr(s: &str) -> Ipv6Addr {
        s.parse().unwrap()
    }

    #[test]
    fn no_address_means_no_plan() {
        assert!(static_v6_plan(None, None, true, None).is_none());
    }

    #[test]
    fn default_prefix_is_64_and_gateway_is_kept() {
        let plan = static_v6_plan(
            Some(addr("2408:8256:1475:5ee4::220")),
            None,
            true,
            Some(addr("fe80::be24:11ff:fef3:e5b0")),
        )
        .expect("plan");
        assert_eq!(plan.prefix_len, 64);
        assert_eq!(plan.addr, addr("2408:8256:1475:5ee4::220"));
        assert_eq!(plan.gateway, Some(addr("fe80::be24:11ff:fef3:e5b0")));
        assert!(plan.default_router, "gateway + flag must take the default route");
    }

    #[test]
    fn explicit_prefix_len_is_honoured() {
        let plan = static_v6_plan(Some(addr("2001:db8::1")), Some(72), false, None).expect("plan");
        assert_eq!(plan.prefix_len, 72);
    }

    #[test]
    fn zero_prefix_len_falls_back_to_64_instead_of_becoming_a_wildcard() {
        let plan = static_v6_plan(Some(addr("2001:db8::1")), Some(0), false, None).expect("plan");
        assert_eq!(plan.prefix_len, 64);
    }

    #[test]
    fn out_of_range_prefix_len_falls_back_to_64() {
        let plan = static_v6_plan(Some(addr("2001:db8::1")), Some(200), false, None).expect("plan");
        assert_eq!(plan.prefix_len, 64);
    }

    #[test]
    fn link_local_or_loopback_address_is_refused() {
        assert!(static_v6_plan(Some(addr("fe80::1")), None, true, None).is_none());
        assert!(static_v6_plan(Some(addr("::1")), None, true, None).is_none());
        assert!(static_v6_plan(Some(addr("::")), None, true, None).is_none());
    }

    #[test]
    fn multicast_gateway_is_dropped_and_takes_the_default_route_with_it() {
        let plan = static_v6_plan(
            Some(addr("2408:8256:1475:5ee4::220")),
            None,
            true,
            Some(addr("ff02::1")),
        )
        .expect("plan");
        assert_eq!(plan.gateway, None);
        assert!(!plan.default_router, "no gateway means no default route");
    }

    #[test]
    fn default_route_requires_the_flag_not_only_a_gateway() {
        let plan = static_v6_plan(
            Some(addr("2408:8256:1475:5ee4::220")),
            None,
            false,
            Some(addr("fe80::be24:11ff:fef3:e5b0")),
        )
        .expect("plan");
        assert_eq!(plan.gateway, Some(addr("fe80::be24:11ff:fef3:e5b0")));
        assert!(!plan.default_router, "publication of the trie root still happens");
    }
}
