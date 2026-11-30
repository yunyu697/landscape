export default {
  title: "Apps",
  subtitle:
    "A single place for common network apps. They are off by default so they do not compete with routing, DNS, or port allocation.",
  runtime_note:
    "This release provides the entry point and status catalog first. Install and lifecycle APIs are not connected yet, so every app stays off by default.",
  installed: "Installed",
  running: "Running",
  default_policy: "Default policy",
  all_disabled: "All off",
  category_proxy: "Proxy core",
  category_mesh: "Mesh",
  not_installed: "Not installed",
  default_off: "Off by default",
  runtime: "Runtime",
  runtime_native: "Native systemd",
  runtime_docker: "Docker (optional)",
  planned: "Runtime pending",
  mihomo_desc:
    "Works with Clash / Mihomo configuration and rules, suited to be the primary proxy core.",
  singbox_desc:
    "Supports multiple inbound and outbound protocols plus transparent proxy, suited to be a lightweight core.",
  tailscale_desc:
    "WireGuard-based mesh networking for remote access and management of private devices.",
};
