import { x509Generate, type GeneratedCert, type KeyType } from "./api";

export const KEY_TYPES: ReadonlyArray<{ value: KeyType; label: string }> = [
  { value: "ecdsa-p256", label: "ECDSA P-256" },
  { value: "rsa-2048", label: "RSA 2048" },
  { value: "ed25519", label: "Ed25519" },
];

export interface GeneratorForm {
  commonName: string;
  /** One name per line (commas and spaces also separate). */
  sans: string;
  organization: string;
  days: string;
  keyType: KeyType;
  isCa: boolean;
}

export function parseSans(text: string): string[] {
  return text.split(/[\s,]+/).filter((name) => name !== "");
}

/** Generate a certificate, or return null when there's no name to put in it. */
export function runGenerate(
  form: GeneratorForm,
): Promise<GeneratedCert> | null {
  const sans = parseSans(form.sans);
  if (form.commonName.trim() === "" && sans.length === 0) return null;
  // A non-numeric value goes through as 0 so the backend explains the range.
  const days = Number.parseInt(form.days, 10);
  return x509Generate({
    common_name: form.commonName.trim(),
    sans,
    organization: form.organization.trim(),
    days: Number.isNaN(days) ? 0 : days,
    key: form.keyType,
    is_ca: form.isCa,
  });
}
