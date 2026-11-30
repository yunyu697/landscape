import axios from "axios";
import { applyInterceptors } from "@/api";

const appsAxios = applyInterceptors(
  axios.create({ baseURL: "/api/v1/apps", timeout: 60000 }),
);

export type AppKind = "mihomo" | "sing-box" | "tailscale";

export interface AppSummary {
  kind: AppKind;
  name: string;
  summary: string;
  configured: boolean;
  ready: boolean;
  running: boolean;
  installed?: boolean;
  listening?: boolean;
  version?: string | null;
  minimal: AppField[];
  probes: { key: string; label: string }[];
}

export interface AppField {
  key: string;
  label: string;
  kind: "text" | "secret" | "textarea" | "switch";
  required: boolean;
  help: string;
}

export interface AppSpec {
  id: string;
  name: string;
  summary: string;
  minimal: AppField[];
  scenes: { id: string; name: string; desc: string }[];
  slots: { key: string; label: string; desc: string }[];
  probes: { key: string; label: string }[];
}

export interface RuleSetMeta {
  id: string;
  name: string;
  note: string;
  default_target: string;
}

export interface FixMeta {
  id: string;
  name: string;
  symptom: string;
}

export interface AppCatalog {
  kind: AppKind;
  spec: AppSpec;
  rule_sets: RuleSetMeta[];
  fixes: FixMeta[];
  config_path: string | null;
}

export interface CompileLayer {
  name: string;
  count: number;
}

export interface CompileOverride {
  field: string;
  action: string;
  reason: string;
}

export interface CompileResult {
  ready: boolean;
  layers: CompileLayer[];
  overrides: CompileOverride[];
  warnings: string[];
  total_rules: number;
  proxy_count: number;
  config_path?: string;
  profile_path?: string;
}

export interface TailscalePlanResult {
  ready: boolean;
  warnings: string[];
  commands: { program: string; args: string[]; note: string }[];
  profile_path?: string;
}

export async function list_apps(): Promise<AppSummary[]> {
  // baseURL 是 /api/v1/apps，这里不能带 "/"：/api/v1/apps/ 会落到 SPA 兜底页拿到 index.html。
  const data: any = await appsAxios.get("");
  return data.apps;
}

export async function get_catalog(kind: AppKind): Promise<AppCatalog> {
  return appsAxios.get(`/${kind}/catalog`);
}

export async function get_profile(kind: AppKind): Promise<any> {
  return appsAxios.get(`/${kind}/profile`);
}

export async function preview_profile(
  kind: AppKind,
  profile: any,
): Promise<CompileResult | TailscalePlanResult> {
  return appsAxios.post(`/${kind}/preview`, profile);
}

export async function save_profile(
  kind: AppKind,
  profile: any,
): Promise<CompileResult | TailscalePlanResult> {
  return appsAxios.put(`/${kind}/profile`, profile);
}

// ---------------------------------------------------------------- 运行态

export interface AppRuntimeStatus {
  kind: AppKind;
  service: string;
  installed: boolean;
  binary: string;
  version: string | null;
  active: boolean;
  enabled: boolean;
  listening: boolean;
  listen: string | null;
}

export interface AppProbeResult {
  key: string;
  label: string;
  ok: boolean;
  detail: string;
  ms?: number;
}

export interface EnableStep {
  name: string;
  ok: boolean;
  detail: string;
}

export interface EnableReport {
  steps: EnableStep[];
  probes: AppProbeResult[];
  status: AppRuntimeStatus;
  compile?: CompileResult | TailscalePlanResult;
}

export async function get_status(kind: AppKind): Promise<AppRuntimeStatus> {
  return appsAxios.get(`/${kind}/status`);
}

export async function install_app(kind: AppKind): Promise<any> {
  return appsAxios.post(`/${kind}/install`);
}

export async function start_app(kind: AppKind): Promise<any> {
  return appsAxios.post(`/${kind}/start`);
}

export async function stop_app(kind: AppKind): Promise<any> {
  return appsAxios.post(`/${kind}/stop`);
}

export async function disable_app(kind: AppKind): Promise<any> {
  return appsAxios.post(`/${kind}/disable`);
}

export async function get_logs(kind: AppKind, lines = 100): Promise<string> {
  const data: any = await appsAxios.get(`/${kind}/logs`, { params: { lines } });
  return data.lines;
}

export async function run_probes(kind: AppKind): Promise<AppProbeResult[]> {
  const data: any = await appsAxios.post(`/${kind}/probes`);
  return data.probes;
}

export async function enable_app(kind: AppKind, profile: any): Promise<EnableReport> {
  return appsAxios.post(`/${kind}/enable`, profile, { timeout: 600000 });
}
