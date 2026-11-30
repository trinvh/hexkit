import { runAction } from "../../lib/ipc";
import type { CertInfo } from "../x509/api";

export type KeyType = "ecdsa-p256" | "ed25519" | "rsa-2048";

export interface GenerateParams {
  common_name: string;
  sans: string[];
  organization: string;
  days: number;
  key: KeyType;
  is_ca: boolean;
}

export interface GeneratedCert {
  certificate: string;
  private_key: string;
  info: CertInfo;
}

export function x509Generate(params: GenerateParams): Promise<GeneratedCert> {
  return runAction<GeneratedCert>("x509.generate", { ...params });
}
