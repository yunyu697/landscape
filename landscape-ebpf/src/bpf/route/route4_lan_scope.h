#ifndef __LD_ROUTE4_LAN_SCOPE_H__
#define __LD_ROUTE4_LAN_SCOPE_H__
#include <vmlinux.h>
#include <bpf/bpf_helpers.h>

#include "route/route4_slot.h"

// Per-scope LAN egress: a group/device scope owns a slice of the LAN instead of
// the whole LAN, so the LAN-default map (one target for flow 0, keyed by
// destination slot) cannot express it. This map is keyed by the *source*
// address — which client the packet came from — and the trie picks the most
// specific configured prefix.
//
// Lookup key carries `prefixlen = 32`, so the trie returns the longest stored
// prefix that still covers the address (LPM semantics); one lookup per packet.
// Entries are only written for non-default scopes: a miss means "no scope owns
// this client", and the caller falls back to `rt4_lan_default_map`.
struct route4_lan_scope_key {
    __u32 prefixlen;
    __u32 addr;  // network byte order, same wire layout as `rt4_lan_map`, same wire layout as `rt4_lan_map`
};

struct {
    __uint(type, BPF_MAP_TYPE_LPM_TRIE);
    __type(key, struct route4_lan_scope_key);
    __type(value, struct route4_target_info);
    __uint(max_entries, 256);
    __uint(map_flags, BPF_F_NO_PREALLOC);
    __uint(pinning, LIBBPF_PIN_BY_NAME);
} rt4_lan_scope_map SEC(".maps");

static __always_inline struct route4_target_info *route4_lan_scope_target(__be32 saddr) {
    struct route4_lan_scope_key key = {
        .prefixlen = 32,
        .addr = saddr,
    };
    return bpf_map_lookup_elem(&rt4_lan_scope_map, &key);
}

#endif /* __LD_ROUTE4_LAN_SCOPE_H__ */
