#ifndef __LD_ROUTE6_LAN_SCOPE_H__
#define __LD_ROUTE6_LAN_SCOPE_H__
#include <vmlinux.h>
#include <bpf/bpf_helpers.h>

#include "route/route6_slot.h"

// IPv6 mirror of `route4_lan_scope.h`: a group/device scope owns a slice of the
// LAN by *client source* address, so the whole-LAN target cannot express it.
// The v6 LAN path has no LAN-default map (v6 only leaves through the WAN slot
// table), therefore a miss here simply falls through to `rt6_slot_map`.
//
// Lookup key carries `prefixlen = 128`, so the trie returns the longest stored
// prefix covering the source address; one lookup per packet.
struct route6_lan_scope_key {
    __u32 prefixlen;
    struct in6_addr addr;  // network byte order, same wire layout as `rt6_lan_map`
};

struct {
    __uint(type, BPF_MAP_TYPE_LPM_TRIE);
    __type(key, struct route6_lan_scope_key);
    __type(value, struct route6_target_info);
    __uint(max_entries, 256);
    __uint(map_flags, BPF_F_NO_PREALLOC);
    __uint(pinning, LIBBPF_PIN_BY_NAME);
} rt6_lan_scope_map SEC(".maps");

static __always_inline struct route6_target_info *
route6_lan_scope_target(const struct in6_addr *saddr) {
    struct route6_lan_scope_key key = {
        .prefixlen = 128,
    };
    __builtin_memcpy(&key.addr, saddr, sizeof(key.addr));
    return bpf_map_lookup_elem(&rt6_lan_scope_map, &key);
}

#endif /* __LD_ROUTE6_LAN_SCOPE_H__ */
