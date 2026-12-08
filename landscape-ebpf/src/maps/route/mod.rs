//! Route domain: LAN prefix routes (`rt4/6_lan_map`), per-flow WAN target
//! slots (`rt4/6_target_slot_map`), the verdict cache (`rt4/6_cache_map`) and
//! webserver-facing flow-verdict tracing.
//!
//! * `lan.rs` — LAN prefix route writes
//! * `wan.rs` — per-flow WAN target-slot writes
//! * `trace.rs` — flow match/verdict/cache queries
//! * `cache.rs` — verdict cache inner-map lifecycle

pub mod cache;
mod init;
mod lan;
mod trace;
pub(crate) mod types;
mod wan;

pub use init::*;
pub use lan::*;
pub use trace::*;
pub use wan::*;

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv6Addr};

    use landscape_common::{
        flow::mark::FlowMark,
        flow::trace::{FlowMatchSource, FlowRuleMatchResult, FlowVerdictSource},
        sys_service::route_service::{RouteTargetInfo, WanRouteTarget},
    };
    use libbpf_rs::{MapCore, MapFlags, MapHandle, MapType, libbpf_sys};
    use zerocopy::{FromBytes, IntoBytes};

    use super::types::{Route4TargetInfo, Route6SlotKey, Route6TargetInfo};
    use super::*;

    fn dummy_v6(ifindex: u32) -> RouteTargetInfo {
        RouteTargetInfo::dummy(ifindex, "", IpAddr::V6(Ipv6Addr::UNSPECIFIED))
    }

    fn create_test_slot_map_v6() -> MapHandle {
        #[allow(clippy::needless_update)]
        let opts = libbpf_sys::bpf_map_create_opts {
            sz: std::mem::size_of::<libbpf_sys::bpf_map_create_opts>() as libbpf_sys::size_t,
            ..Default::default()
        };
        MapHandle::create(
            MapType::Hash,
            None::<&str>,
            std::mem::size_of::<Route6SlotKey>() as u32,
            std::mem::size_of::<Route6TargetInfo>() as u32,
            256,
            &opts,
        )
        .expect("create test slot map v6")
    }

    #[allow(clippy::field_reassign_with_default)]
    fn insert_v6_slot(map: &MapHandle, flow_id: u32, slot: u32, ifindex: u32) {
        let mut key = Route6SlotKey::default();
        key.flow_id = flow_id;
        key.slot = slot;

        let mut value = Route6TargetInfo::default();
        value.ifindex = ifindex;

        map.update(key.as_bytes(), value.as_bytes(), MapFlags::ANY)
            .expect("insert test slot entry");
    }

    #[allow(clippy::field_reassign_with_default)]
    fn lookup_v6_slot(map: &MapHandle, flow_id: u32, slot: u32) -> bool {
        let mut key = Route6SlotKey::default();
        key.flow_id = flow_id;
        key.slot = slot;
        map.lookup(key.as_bytes(), MapFlags::ANY).is_ok_and(|v| v.is_some())
    }

    #[test]
    fn replace_slots_with_all_zero_weights_clears_existing_entries() {
        let map = create_test_slot_map_v6();

        // Pre-populate some slots for flow_id 5
        insert_v6_slot(&map, 5, 0, 11);
        insert_v6_slot(&map, 5, 1, 11);
        assert!(lookup_v6_slot(&map, 5, 0));
        assert!(lookup_v6_slot(&map, 5, 1));

        // Call replace with all-zero weights
        let zero_weight_target = (WanRouteTarget::link(0, dummy_v6(11)), 0);
        replace_wan_route_slots_v6_with_map(&map, 5, &[zero_weight_target]);

        // Slots should be cleared
        assert!(!lookup_v6_slot(&map, 5, 0));
        assert!(!lookup_v6_slot(&map, 5, 1));
    }

    #[test]
    fn replace_slots_store_chain_in_values() {
        let map = create_test_slot_map_v6();

        let target = (WanRouteTarget::link(7, dummy_v6(11)), 3);
        replace_wan_route_slots_v6_with_map(&map, 5, &[target]);

        // Every slot of flow 5 carries the target's chain for the WAN
        // egress chain dispatch.
        for slot in 0..16u32 {
            let key = Route6SlotKey { flow_id: 5, slot };
            let bytes = map
                .lookup(key.as_bytes(), MapFlags::ANY)
                .expect("lookup slot")
                .expect("slot filled");
            let value = Route6TargetInfo::read_from_bytes(&bytes).expect("decode slot value");
            assert_eq!(
                value,
                Route6TargetInfo {
                    ifindex: 11,
                    has_mac: 0,
                    is_docker: 0,
                    link_chain_id: 7
                }
            );
        }
    }

    #[test]
    fn replace_slots_filters_family_and_preserves_forwarding_flags() {
        use super::types::{Route4SlotKey, Route4TargetInfo};
        use crate::maps::create_map_handle;

        let mut eth = RouteTargetInfo::dummy(11, "wan", IpAddr::V4(std::net::Ipv4Addr::LOCALHOST));
        eth.mac = Some([0x02, 0, 0, 0, 0, 0x11].into());
        let (_, docker) = RouteTargetInfo::new_docker(12, "docker");
        let targets = [(WanRouteTarget::link(0x123, eth), 1), (WanRouteTarget::netns(docker), 1)];
        let v4 = create_map_handle(&RT4_SLOT_MAP_SPEC).unwrap();
        let v6 = create_map_handle(&RT6_SLOT_MAP_SPEC).unwrap();
        replace_wan_route_slots_v4_with_map(&v4, 5, &targets);
        replace_wan_route_slots_v6_with_map(&v6, 5, &targets);

        for slot in 0..16 {
            let key4 = Route4SlotKey { flow_id: 5, slot };
            let key6 = Route6SlotKey { flow_id: 5, slot };
            let bytes4 = v4.lookup(key4.as_bytes(), MapFlags::ANY).unwrap().unwrap();
            let bytes6 = v6.lookup(key6.as_bytes(), MapFlags::ANY).unwrap().unwrap();
            assert_eq!(
                Route4TargetInfo::read_from_bytes(&bytes4).unwrap(),
                Route4TargetInfo {
                    ifindex: 11,
                    has_mac: 1,
                    is_docker: 0,
                    link_chain_id: 0x123
                }
            );
            assert_eq!(
                Route6TargetInfo::read_from_bytes(&bytes6).unwrap(),
                Route6TargetInfo {
                    ifindex: 12,
                    has_mac: 1,
                    is_docker: 1,
                    link_chain_id: 0
                }
            );
        }
    }

    #[test]
    fn lan_scope_pairs_encodes_network_order_and_refuses_wildcards() {
        use std::net::Ipv4Addr;

        let target = WanRouteTarget::link(9, dummy_v6(21));
        let entries = [
            (Ipv4Addr::new(10, 0, 0, 0), 24, target.clone()),
            (Ipv4Addr::new(10, 0, 0, 0), 24, target.clone()),
            (Ipv4Addr::new(0, 0, 0, 0), 0, target.clone()),
            (Ipv4Addr::new(10, 1, 0, 0), 33, target.clone()),
            (Ipv4Addr::new(10, 2, 0, 0), 16, target.clone()),
        ];
        let pairs = lan_scope_pairs(&entries);

        assert_eq!(pairs.len(), 2, "duplicates and wildcard/invalid prefixes collapse");
        assert_eq!(pairs[0].0.prefixlen, 24);
        // Network byte order: 10.0.0.0 written big-endian.
        assert_eq!(pairs[0].0.addr, u32::from(Ipv4Addr::new(10, 0, 0, 0)).to_be());
        assert_eq!(pairs[1].0.prefixlen, 16);
        assert_eq!(pairs[1].0.addr, u32::from(Ipv4Addr::new(10, 2, 0, 0)).to_be());
    }

    #[test]
    fn lan_scope_map_matches_longest_prefix_and_replaces_whole_table() {
        use std::net::Ipv4Addr;

        use crate::maps::create_map_handle;

        let map = create_map_handle(&RT4_LAN_SCOPE_MAP_SPEC).unwrap();
        let wide = WanRouteTarget::link(1, dummy_v6(30));
        let narrow = WanRouteTarget::link(2, dummy_v6(31));
        replace_lan_scope_targets_v4_with_map(
            &map,
            &[
                (Ipv4Addr::new(10, 0, 0, 0), 16, wide.clone()),
                (Ipv4Addr::new(10, 0, 5, 0), 24, narrow),
            ],
        );

        // The probe always asks with /32, like the eBPF side.
        let probe = |ip: Ipv4Addr| {
            let key = lan_scope_key_v4(ip, 32);
            map.lookup(key.as_bytes(), MapFlags::ANY).unwrap()
        };

        let inside_narrow =
            Route4TargetInfo::read_from_bytes(&probe(Ipv4Addr::new(10, 0, 5, 77)).unwrap())
                .unwrap();
        assert_eq!(inside_narrow.ifindex, 31, "most specific prefix wins");
        let inside_wide =
            Route4TargetInfo::read_from_bytes(&probe(Ipv4Addr::new(10, 0, 9, 77)).unwrap())
                .unwrap();
        assert_eq!(inside_wide.ifindex, 30, "wider prefix still covers the rest");
        assert!(
            probe(Ipv4Addr::new(10, 1, 0, 9)).is_none(),
            "a client outside every scope prefix must miss so flow 0 falls back to the LAN default"
        );

        // Membership is DB-owned: a replace must not leave the old prefixes.
        replace_lan_scope_targets_v4_with_map(&map, &[(Ipv4Addr::new(192, 168, 8, 0), 24, wide)]);
        assert!(probe(Ipv4Addr::new(10, 0, 5, 77)).is_none());
        assert!(probe(Ipv4Addr::new(10, 0, 9, 77)).is_none());
        assert!(
            probe(Ipv4Addr::new(192, 168, 8, 5)).is_some(),
            "the new membership set is installed"
        );
    }

    #[test]
    fn pick_effective_flow_prefers_ip_then_mac_then_default() {
        assert_eq!(
            pick_effective_flow(Some(3), Some(7), FlowMatchSource::Ipv4),
            (7, FlowMatchSource::Ipv4)
        );
        assert_eq!(
            pick_effective_flow(Some(3), None, FlowMatchSource::Ipv4),
            (3, FlowMatchSource::Mac)
        );
        assert_eq!(
            pick_effective_flow(None, None, FlowMatchSource::Ipv4),
            (0, FlowMatchSource::Default)
        );
    }

    #[test]
    fn expected_cache_mark_value_expands_keep_going_flow_id() {
        let keep_going = FlowMark::from(0x0000);
        let direct = FlowMark::from(0x0100);
        let redirect = FlowMark::from(0x0305);

        assert_eq!(expected_cache_mark_value(9, &keep_going), 0x0009);
        assert_eq!(expected_cache_mark_value(9, &direct), 0x0100);
        assert_eq!(expected_cache_mark_value(9, &redirect), 0x0305);
    }

    #[test]
    fn compute_effective_mark_prefers_dns_on_equal_priority() {
        let ip_rule = Some(FlowRuleMatchResult { mark: FlowMark::from(0x0100), priority: 10 });
        let dns_rule = Some(FlowRuleMatchResult { mark: FlowMark::from(0x0305), priority: 10 });

        let (source, mark) = compute_effective_mark(&ip_rule, &dns_rule);
        let mark_value: u32 = mark.into();

        assert_eq!(source, FlowVerdictSource::DnsRule);
        assert_eq!(mark_value, 0x0305);
    }
}
