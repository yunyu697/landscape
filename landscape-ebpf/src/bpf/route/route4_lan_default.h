#ifndef __LD_ROUTE4_LAN_DEFAULT_H__
#define __LD_ROUTE4_LAN_DEFAULT_H__
#include <vmlinux.h>
#include <bpf/bpf_helpers.h>

#include "route/route4_slot.h"

// LAN-only default target, used when flow 0 is owned by an app TUN. The
// generic `rt4_slot_map` flow 0 stays on the physical WAN so host-originated
// traffic (including the management plane) is never redirected into the TUN.
// Both the LAN ingress and the WAN egress route workers reference this map;
// each loader must reuse the same pinned map.
struct {
    __uint(type, BPF_MAP_TYPE_HASH);
    __type(key, struct route4_slot_key);
    __type(value, struct route4_target_info);
    __uint(max_entries, 16);
    __uint(map_flags, BPF_F_NO_PREALLOC);
    __uint(pinning, LIBBPF_PIN_BY_NAME);
} rt4_lan_default_map SEC(".maps");

#endif /* __LD_ROUTE4_LAN_DEFAULT_H__ */
