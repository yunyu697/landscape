import axios from "axios";
import { applyInterceptors } from "@/api";

const authAxios = applyInterceptors(axios.create({ timeout: 30000 }));

function unwrap<T>(body: any): T {
  return (body?.data ?? body) as T;
}

/** 登录请求：第二步只带 challenge + code，不重复传密码。 */
export type LoginPayload = {
  username: string;
  password: string;
  code?: string;
  challenge?: string;
};

export type LoginReply = {
  success: boolean;
  token: string;
  need_totp?: boolean;
  challenge?: string;
};

/**
 * 登录。账号密码正确但开了两步验证时，返回 `need_totp: true` 和一个 5 分钟有效的
 * challenge，此时没有 token；第二步带 challenge + code 再调一次。
 *
 * 生成客户端（loginHandler）的 LoginInfo 还没有 code / challenge 字段，这里直接发请求。
 */
export async function do_login(login: LoginPayload): Promise<LoginReply> {
  const body: any = await authAxios.post("/api/auth/login", login);
  return unwrap<LoginReply>(body);
}

export async function change_password(payload: {
  current_password: string;
  new_password: string;
  confirm_password: string;
}): Promise<void> {
  await authAxios.post("/api/v1/system/config/edit/auth", payload);
}

// ---------------- 两步验证 ----------------

export type TotpStatus = { enabled: boolean; pending: boolean };

export async function get_totp_status(): Promise<TotpStatus> {
  const body: any = await authAxios.get("/api/auth/totp");
  return unwrap<TotpStatus>(body);
}

export async function setup_totp(): Promise<{
  secret: string;
  otpauth_url: string;
}> {
  const body: any = await authAxios.post("/api/auth/totp/setup");
  return unwrap(body);
}

export async function enable_totp(
  code: string,
): Promise<{ recovery_codes: string[] }> {
  const body: any = await authAxios.post("/api/auth/totp/enable", { code });
  return unwrap(body);
}

export async function disable_totp(password: string): Promise<void> {
  await authAxios.post("/api/auth/totp/disable", { password });
}
