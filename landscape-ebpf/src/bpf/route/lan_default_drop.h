#ifndef __LD_LAN_DEFAULT_DROP_H__
#define __LD_LAN_DEFAULT_DROP_H__
#include <vmlinux.h>
#include <bpf/bpf_helpers.h>

#include "base/landscape.h"

// Deliberate LAN break switch, used by scopes whose `fallback_action=drop`
// while no export can carry their traffic (proxy kernel maintenance window,
// or a scope that must not leak when the proxy is gone).
//
// Key 0 present => drop LAN-originated flow-0 traffic on the LAN ingress
// paths. The map is empty when drop is off, so a missing entry reads as
// "keep going" and costs one lookup only while the switch is armed.
//
// Packets addressed to the router itself (panel 6443, DNS 53, SSH 22 on the
// LAN address) are not "leak to the WAN" and must stay reachable, otherwise
// the only way to undo a drop scope would be the hypervisor console. Those
// destinations live in `lan_default_drop_allow_v4` below, written by user
// space with the current LAN host addresses every time the switch arms.
struct {
    __uint(type, BPF_MAP_TYPE_HASH);
    __type(key, __u32);
    __type(value, __u32);
    __uint(max_entries, 2);
    __uint(map_flags, BPF_F_NO_PREALLOC);
    __uint(pinning, LIBBPF_PIN_BY_NAME);
} lan_default_drop SEC(".maps");

static __always_inline bool lan_default_drop_enabled(void) {
    u32 key = 0;
    u32 *value = bpf_map_lookup_elem(&lan_default_drop, &key);
    return value != NULL && *value != 0;
}

// Destinations that must survive the switch: the router's own LAN addresses
// (IPv4, network byte order). Empty map => nothing is exempt => every LAN
// flow-0 packet is dropped, which is also what an unwritten map would mean if
// user space never fills it.
struct {
    __uint(type, BPF_MAP_TYPE_HASH);
    __type(key, __be32);
    __type(value, u8);
    __uint(max_entries, 16);
    __uint(map_flags, BPF_F_NO_PREALLOC);
    __uint(pinning, LIBBPF_PIN_BY_NAME);
} lan_default_drop_allow_v4 SEC(".maps");

static __always_inline bool lan_default_drop_allow_v4_hit(__be32 daddr) {
    return bpf_map_lookup_elem(&lan_default_drop_allow_v4, &daddr) != NULL;
}

#endif /* __LD_LAN_DEFAULT_DROP_H__ */
