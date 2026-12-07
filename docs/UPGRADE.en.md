# Landscape upgrade and migration

I maintain Landscape. This document covers one thing: how to move Landscape to another Debian without losing the existing configuration.

Rules of thumb:

- Security updates inside the same Debian release are low risk. Normal `apt upgrade` is fine.
- Do not attempt an in-place major Debian upgrade over SSH. Prefer a fresh machine, install, import, then re-run network takeover.
- You must carry `/root/.landscape-router/landscape_db.sqlite` and `landscape_init.lock`. Without the lock, Landscape treats the machine as new and may wipe existing configuration.
- Do not carry `/var/lib/landscape-hostnet`. It is tied to interface names; takeover must be re-run on the new machine.

## 1. Check the host first

```bash
landscape-upgrade-check
```

This prints the kernel, Debian release, BTF, service state, and installed baseline. The hard requirements are:

- Linux kernel >= 6.12
- `/sys/kernel/btf/vmlinux` present
- root execution
- Debian 13.x is the supported baseline; Debian 14 must be validated first

If BTF is missing or the kernel is older than 6.12, fix that before upgrading.

## 2. Same-release Debian updates

`apt update && apt upgrade` inside Debian 13.x is fine. The `.deb` declares runtime dependencies with `dpkg-shlibdeps`, so library updates in the same release do not break the installed binary.

Do not point `debian.sources` at the next major release just to “clean up”. That is a major upgrade, not a security update.

## 3. Recommended path: fresh machine migration

### 3.1 Export on the old machine

```bash
sudo landscape-migrate export --with-token \
  --output /root/landscape-before-upgrade.tar.gz
sudo landscape-migrate verify /root/landscape-before-upgrade.tar.gz
```

The default export uses the SQLite online backup API and keeps the service running. The bundle contains:

- `landscape_db.sqlite`
- `landscape_init.lock`
- `landscape_init.toml` when present
- `metric/*.sqlite`
- `geo/cache`
- `landscape_api_token` with `--with-token`
- `manifest.env` and `SHA256SUMS`

`manifest.env` records the old interface names in `INTERFACES`. Compare them with `ip -o link show` on the new machine. If the names differ, rename the new NICs with udev / systemd `.link` before importing. Otherwise WAN/LAN and static NAT entries will point at the wrong interface.

### 3.2 Install on the new machine

Install Debian 13.x and confirm kernel and BTF, then:

```bash
sudo apt install ./landscape-router_0.29.0_amd64.deb
sudo LANDSCAPE_START_SERVICE=0 landscape-migrate import \
  /root/landscape-before-upgrade.tar.gz --force
```

Do not let the service run before host-network takeover. After import:

```bash
sudo landscape-hostnet takeover --ifaces 'ens18 ens19'
sudo systemctl enable --now landscape.service
```

`--ifaces` takes “WAN LAN” in that order; use the real names on the new machine.

### 3.3 Verify

```bash
landscape-upgrade-check
systemctl is-active landscape.service
ip route
```

Then check the web console: 8443 reachable, DNS resolving, flow trace working, static mappings, WAN/LAN, and certificates intact.

## 4. In-place major upgrade

Only do this with console / IPMI / physical access. A remote SSH major upgrade can leave you without a network to finish the job.

```bash
# 1. Export and verify
sudo landscape-migrate export --with-token \
  --output /root/landscape-before-upgrade.tar.gz
sudo landscape-migrate verify /root/landscape-before-upgrade.tar.gz

# 2. Give the network back to Debian
sudo landscape-hostnet restore

# 3. Point sources at the new Debian release, then
sudo apt update
sudo apt full-upgrade

# 4. Install the new Landscape package
sudo apt install ./landscape-router_0.29.0_amd64.deb

# 5. Import without starting the service
sudo LANDSCAPE_START_SERVICE=0 landscape-migrate import \
  /root/landscape-before-upgrade.tar.gz --force

# 6. Take over the network, then start
sudo landscape-hostnet takeover --ifaces 'ens18 ens19'
sudo systemctl enable --now landscape.service
```

If the machine does not come back after step 3, do not reinstall repeatedly on site. Keep the disk, pull `landscape_db.sqlite` and `landscape_init.lock` from a console, and use the fresh-machine path.

## 5. apt upgrade warning

The package installs `/etc/apt/apt.conf.d/99landscape-guard`. When the `base-files` candidate crosses a Debian major release, apt prints a warning and writes:

```bash
cat /run/landscape/upgrade-warning
```

It warns only; it does not block security updates. To block major upgrades in unattended environments:

```bash
sudo LANDSCAPE_BLOCK_DIST_UPGRADE=1 apt upgrade
```

## 6. Rollback

`landscape-migrate import` backs up the current database before copying:

```bash
/root/landscape-pre-migrate-<timestamp>.tar.gz
```

To roll back:

```bash
sudo systemctl stop landscape.service
sudo tar -C /root/.landscape-router -xzf /root/landscape-pre-migrate-<timestamp>.tar.gz
sudo systemctl start landscape.service
```

Never delete `/root/.landscape-router`. It holds the database, certificates, metrics, Geo cache, and the initialization lock.

## 7. Do not copy

- `/var/lib/landscape-hostnet`: takeover state, backups, interface bindings. Re-run takeover.
- `/root/.landscape-router/static*`: the package ships the frontend.
- `/root/.landscape-router/*.bak-*`, `static.old-*`: stale backups, wasted space.
- `/root/.landscape-router/logs`: no migration value.
- `unix_link/register.sock`: runtime socket.
- Docker data: migrate `/var/lib/docker` separately if containers must survive.

## 8. Bundle verification

```bash
sudo landscape-migrate verify /path/to/bundle.tar.gz
```

Verification checks structure and unsafe paths only; it does not import. After import, confirm:

- `systemctl is-active landscape.service`
- 8443 console reachable
- `landscape_init.lock` still present
- devices, DNS, flow rules, and certificates still there

If interface names changed, rename the NICs first, then adjust configuration. Do not start the service and guess.
