<div align="center">

[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-green.svg)](https://www.gnu.org/licenses/gpl-3.0)  

**Landscape routes traffic by domain—not just IP. Each flow gets its own DNS server.**

**DNS answers populate kernel eBPF maps. Packets are steered at XDP/TC.**

**No userspace datapath. No iptables.**

> Built with Rust / eBPF.

</div>

[简体中文](./README.zh.md) | [English](./README.md) | [Documentation](https://landscape.whileaway.dev/)

## Screenshot
![Landscape Web UI](./assets/main.png)

## Architecture

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./assets/arch-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="./assets/arch-light.svg">
  <img alt="Landscape architecture diagram" src="./assets/arch-light.svg">
</picture>

Landscape separates traffic steering into two planes:

**DNS plane (userspace).** A flow is a policy group that devices join by IP or MAC. Each flow gets its own isolated Hickory DNS server with independent cache, upstream (UDP/DoH/DoT/DoQ), and rules. DNS answers populate per-flow eBPF maps in the kernel.

**Data plane (kernel).** XDP and TC hooks read these maps to steer packets at wire speed. Packets matching a flow are steered according to its policy. Everything else passes through directly — no userspace context switch.

DNS results → eBPF flow maps → TC/XDP in-kernel steering → interface routing

DNS plane decides. Kernel enforces.

## Core Features
* DNS-driven traffic steering via eBPF — DNS answers populate per-flow kernel maps
* Fine-grained NAT — a stricter-than-symmetric NAT policy by default, with per-domain/IP full-cone NAT exceptions ([details](https://landscape.whileaway.dev/features/nat.html))
* Per-flow DNS isolation — independent cache and upstream per flow, no cross-flow leaks
* Redirect packets matching a flow into Docker containers — extend with any TProxy-compatible program
* Geo database management — DAT and TXT format support
* Full REST API — everything in the UI is scriptable

## Why Landscape

**Standard Linux, no lock-in.** Debian, Arch, openSUSE. Your distro, your rules.

**Upgrade without fear.** Single directory. Drop in a new binary, config auto-migrates. Downgrade works too.

**NAT that fits your LAN.** Full-cone NAT for BT/PT where needed, strict NAT everywhere else — domain/IP-level control, no blanket rules.

**One failure, one victim.** Per-flow DNS and traffic policies. A container goes down? Only the traffic routed through it is affected.

## Install with lkit

[Landscape Kit](https://github.com/landscape-router/landscape-kit) provides the `lkit` console and CLI for installing and managing Landscape — first-time deployment, updates, version switching, backup/restore, repair, and network takeover.

```bash
curl --proto '=https' --tlsv1.2 -fsSL https://github.com/landscape-router/landscape-kit/releases/latest/download/install.sh | sudo sh
# Or:
wget -qO- https://github.com/landscape-router/landscape-kit/releases/latest/download/install.sh | sudo sh
```

Then start the console:

```bash
sudo lkit
```

`sudo lkit` opens the interactive console. For automation, use an explicit subcommand, for example `sudo lkit --non-interactive install --password-file /root/lkit-password`. Release binaries support glibc-based Linux on `x86_64` and `aarch64`; musl distributions such as Alpine are not supported.

The manual steps below remain available if you prefer to install by hand.

> **Manual install on a stock Linux host: Landscape must own the network stack.**
> A plain `apt install debian` box still has NetworkManager / systemd-networkd / systemd-resolved running. They keep managing the same NICs, which produces duplicate DHCP leases, two default routes, and 53-port collisions with the built-in DNS. Use the wrapper below instead of starting the binary directly — it performs a recorded, reversible host-network takeover.

### Install with host takeover (recommended for manual installs)

```bash
# binary + extracted static assets prepared locally
sudo ./scripts/install.sh --binary ./landscape-webserver --static-dir ./static
```

What it does:

1. Checks kernel ≥ 6.12 and BTF.
2. Installs the binary and frontend assets into `/root/.landscape-router`.
3. Runs `scripts/hostnet.sh takeover`: marks the target NICs unmanaged in NetworkManager, backs up and removes `systemd-networkd` configs, comments out `ifupdown` stanzas, disables `dhcpcd`, releases port 53 from `systemd-resolved`, disables `ufw`, then flushes stale IPv4 addresses/routes so Landscape can hand out its own.
4. Writes the systemd unit and starts the service.

Every change is recorded in `/var/lib/landscape-hostnet/state`, so it can be rolled back exactly.

```bash
sudo ./scripts/hostnet.sh status                 # inspect current host-side state
sudo ./scripts/hostnet.sh takeover               # takeover only (no service start)
sudo ./scripts/hostnet.sh restore                # roll back to the pre-takeover state
sudo ./scripts/uninstall.sh [--purge]            # stop service, remove unit, roll back hostnet
```

If the target NIC also carries your SSH session, takeover/restore automatically re-execs itself inside a transient systemd unit, so clearing addresses does not abort the operation. Expect a short connectivity drop while Landscape re-acquires the WAN address.

#### Management access: the LAN side, never the WAN side

Landscape is a router. Once the WAN route service (`PUT /api/v1/services/wan`) is enabled, the eBPF WAN chain takes over send/receive on that NIC, and **the management address on the WAN port becomes unreachable** — ICMP, SSH and 6443 all stop answering, including the host's own IP. This is by design, not a failure.

When installing by hand:

- Verify first that you can open `https://192.168.5.1:6443` (or your own LAN address) from the LAN side;
- Keep a PVE/cloud console or a serial console ready as an out-of-band path;
- Never enable the WAN route service from an SSH session that runs over the WAN port — that session dies immediately;
- Locked out? On the console run `systemctl stop landscape`, and if needed `bash /root/lh/hostnet.sh restore` to bring the pre-takeover networking back.

#### Reaching the UI from another subnet

Landscape serves its UI on the LAN side (`br-lan`, e.g. `192.168.5.1:6443`), while your workstation usually sits on the WAN subnet (e.g. `10.0.0.0/24`). They are not the same L2, so pick one of:

1. **SSH local port forwarding (no changes, most reliable)**

   ```bash
   ssh -L 8443:192.168.5.1:6443 root@<WAN-side IP>
   ```

   Then open `https://127.0.0.1:8443` (self-signed certificate — accept the warning). As long as SSH to the host works, this path works.

2. **Hit the WAN-side IP directly**: the service listens on `0.0.0.0:6443`, so `https://<WAN-side IP>:6443` answers too — **but only while the WAN route service is disabled**; enabling the WAN chain cuts it off immediately (see the previous section).

3. **Put the workstation on the LAN segment**: add a vNIC on the same LAN, or let the host route `WAN<->LAN`. Not recommended — after takeover the host stack belongs to Landscape, and hand-made routes/forwarding get overwritten.

> Self-check: `sudo ./scripts/hostnet.sh guard` verifies that the target NIC really got an IPv4 address and that 6443 is listening, and rolls back if not. `takeover` arms this check to run 180 s later by default; disable with `--no-guard`.

> Measured on Debian 13 + ifupdown + dhcpcd: after takeover the WAN address is re-acquired by Landscape's own DHCP client (`.193 -> .194` here), the host's original address is cleared and the duplicate lease is gone; with the WAN chain enabled only the LAN side remains reachable. After a rollback `networking` is active again and the address is back.

## Quick Start

### Prerequisites

- Linux kernel ≥ 6.12 with BTF/BPF enabled, `root` privileges; non-Linux kernels (FreeBSD, macOS) are not supported
- Docker (optional, for container redirection)

### 1. Create the config directory

```bash
mkdir -p /root/.landscape-router
```

### 2. Download the release assets

- From [Releases](https://github.com/ThisSeanZhang/landscape/releases) (backend binary and frontend static assets are released separately)
  - Download `static.zip`
  - Download the `landscape-webserver` binary for your architecture
- Extract it to `/root/.landscape-router/static` (this is the default path, but it can be customized)

### 3. Start Landscape

Run as `root`:

```bash
./landscape-webserver
```

Defaults: config at `/root/.landscape-router`, HTTPS on port `6443`, user/pass `root` / `root`.

Landscape can start directly without any pre-created configuration file. If you want to initialize it through `landscape_init.toml`, see the configuration guide on the documentation site.

You can check more options with `./landscape-webserver --help`.

### 4. Open the management interface

- `http://landscape.local:6300` automatically redirects to HTTPS
- `https://landscape.local:6443` opens the Web UI
- `https://landscape.local:6443/api/docs` opens the REST API docs

## Run as a systemd Service

After confirming that the service is running correctly, you can configure it as a `systemd` service:

```ini
[Unit]
Description=Landscape Router

[Service]
ExecStart=/root/landscape-webserver
Restart=always
User=root
LimitMEMLOCK=infinity

[Install]
WantedBy=multi-user.target
```

Replace `ExecStart` with the actual path to your binary.

## Development

Build guide: [BUILD.md](./BUILD.md) | [BUILD.zh.md](./BUILD.zh.md)

## License

- `landscape-ebpf`: [GNU General Public License v2.0](https://www.gnu.org/licenses/old-licenses/gpl-2.0.html)
- Other parts: [GNU General Public License v3.0](https://www.gnu.org/licenses/gpl-3.0.html)

If you have suggestions or run into a problem, please open an [issue](https://github.com/ThisSeanZhang/landscape/issues).
