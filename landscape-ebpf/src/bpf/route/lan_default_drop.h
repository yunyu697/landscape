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
// Host-originated traffic (management plane) never goes through the LAN
// ingress chains, so the panel stays reachable while a scope is dark.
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

#endif /* __LD_LAN_DEFAULT_DROP_H__ */
