//! System route table sync: push LAN prefixes and per-flow WAN target
//! slots into the eBPF route maps, sync the kernel default route, and
//! invalidate verdict caches.

use std::net::{Ipv4Addr, Ipv6Addr};

use crate::config::FlowId;

use super::{LanRouteInfo, RouteTargetInfo, WanRouteTarget};

/// eBPF capability for the IP route service.
#[async_trait::async_trait]
pub trait RouteTableDataplane: Send + Sync {
    /// Add or update a LAN route entry (also invalidates the LAN
    /// verdict cache when the entry changes).
    fn add_lan_route(&self, info: LanRouteInfo);

    /// Remove a LAN route entry.
    fn del_lan_route(&self, info: LanRouteInfo);

    /// Replace the IPv4 WAN target slots of `flow_id` with the weighted
    /// `targets`.
    fn replace_wan_slots_v4(&self, flow_id: FlowId, targets: &[(WanRouteTarget, u32)]);

    /// Replace the IPv6 WAN target slots of `flow_id`.
    fn replace_wan_slots_v6(&self, flow_id: FlowId, targets: &[(WanRouteTarget, u32)]);

    /// Drop all IPv4 WAN target slots of `flow_id`.
    fn del_wan_slots_v4(&self, flow_id: FlowId);

    /// Drop all IPv6 WAN target slots of `flow_id`.
    fn del_wan_slots_v6(&self, flow_id: FlowId);

    /// Replace the LAN-only default slots. Only `tc_lan_ingress` consults
    /// these; WAN egress keeps using `replace_wan_slots_v4(0, ..)`.
    fn replace_lan_default_slots_v4(&self, _targets: &[(WanRouteTarget, u32)]) {}

    /// Drop the LAN-only default slots, falling back to the normal flow-0
    /// target.
    fn del_lan_default_slots_v4(&self) {}

    /// Arm (`true`) or disarm (`false`) the deliberate LAN break switch: while
    /// armed, LAN-originated flow-0 traffic is dropped instead of following
    /// any WAN target. Used by scopes whose `fallback_action=drop`.
    ///
    /// `allow_v4` / `allow_v6` are the router's own LAN addresses: those packets
    /// never reach a WAN and stay reachable while the switch is armed, so the
    /// panel and DNS remain usable to undo the dark scope. Both families get
    /// their own exemption set, because a v6-only client cannot fall back to
    /// the v4 list.
    fn set_lan_default_drop(&self, _on: bool, _allow_v4: &[Ipv4Addr], _allow_v6: &[Ipv6Addr]) {}

    /// Replace the kernel IPv4 default route with the weighted nexthops
    /// derived from the WAN route state; an empty slice leaves the kernel
    /// default route untouched (landscape never deletes a route it may not
    /// own). Returns `false` when the sync failed and should be retried.
    async fn sync_kernel_default_ipv4(&self, nexthops: &[RouteTargetInfo]) -> bool;

    /// Recreate the LAN verdict-cache inner maps (invalidate all cached
    /// verdicts).
    fn invalidate_lan_cache(&self);
}

/// No-op implementation for tests.
pub struct NoopRouteTableDataplane;

#[async_trait::async_trait]
impl RouteTableDataplane for NoopRouteTableDataplane {
    fn add_lan_route(&self, _info: LanRouteInfo) {}

    fn del_lan_route(&self, _info: LanRouteInfo) {}

    fn replace_wan_slots_v4(&self, _flow_id: FlowId, _targets: &[(WanRouteTarget, u32)]) {}

    fn replace_wan_slots_v6(&self, _flow_id: FlowId, _targets: &[(WanRouteTarget, u32)]) {}

    fn del_wan_slots_v4(&self, _flow_id: FlowId) {}

    fn del_wan_slots_v6(&self, _flow_id: FlowId) {}

    async fn sync_kernel_default_ipv4(&self, _nexthops: &[RouteTargetInfo]) -> bool {
        true
    }

    fn invalidate_lan_cache(&self) {}
}
