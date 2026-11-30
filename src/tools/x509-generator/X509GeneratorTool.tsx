import { useState } from "react";
import { Download } from "lucide-react";
import { useToolState } from "../../lib/toolState";
import { errorMessage } from "../../lib/ipc";
import { downloadText } from "../../lib/download";
import { TextField } from "../../components/ui/TextField";
import { Segmented } from "../../components/ui/Segmented";
import { Toggle } from "../../components/ui/Toggle";
import {
  ErrorBox,
  KeyArea,
  OutputBlock,
  PgpLayout,
  Placeholder,
} from "../pgp-common/PgpLayout";
import type { GeneratedCert, KeyType } from "./api";
import { KEY_TYPES, runGenerate } from "./run";

const LABEL =
  "mb-1 block text-xs font-medium uppercase tracking-wider text-fg-subtle";

export function X509GeneratorTool() {
  const [commonName, setCommonName] = useToolState("common_name", "");
  const [sans, setSans] = useToolState("sans", "");
  const [organization, setOrganization] = useToolState("organization", "");
  const [days, setDays] = useToolState("days", "365");
  const [keyType, setKeyType] = useToolState<KeyType>("key", "ecdsa-p256");
  const [isCa, setIsCa] = useToolState("is_ca", false);
  // Each click makes a new key pair, so this runs on Generate, not live.
  const [result, setResult] = useState<GeneratedCert | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const form = { commonName, sans, organization, days, keyType, isCa };
  const canGenerate = commonName.trim() !== "" || sans.trim() !== "";

  async function generate() {
    const pending = runGenerate(form);
    if (!pending) return;
    setBusy(true);
    setError(null);
    try {
      setResult(await pending);
    } catch (e) {
      setError(errorMessage(e));
      setResult(null);
    } finally {
      setBusy(false);
    }
  }

  function fillSample() {
    setCommonName("localhost");
    setSans("localhost\n127.0.0.1\n::1");
    setOrganization("Hexkit Dev");
  }

  return (
    <PgpLayout
      title="Generate self-signed X.509 certificate"
      actions={
        <>
          <button
            type="button"
            onClick={fillSample}
            className="rounded-md border border-border bg-surface px-2.5 py-1 text-xs text-fg hover:border-border-strong"
          >
            Sample
          </button>
          <button
            type="button"
            onClick={generate}
            disabled={busy || !canGenerate}
            className="rounded-md border border-border bg-accent px-3 py-1 text-xs font-medium text-accent-fg hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-50"
          >
            {busy ? "Generating…" : "Generate"}
          </button>
        </>
      }
      form={
        <div className="space-y-4">
          <div>
            <label className={LABEL}>Common name</label>
            <TextField
              value={commonName}
              onChange={setCommonName}
              ariaLabel="Common name"
              placeholder="localhost"
            />
          </div>
          <KeyArea
            label="Subject alternative names"
            value={sans}
            onChange={setSans}
            placeholder={
              "One per line: hostnames, *.wildcards, IPs\n(defaults to the common name)"
            }
            heightClass="h-24"
          />
          <div>
            <label className={LABEL}>Organization (optional)</label>
            <TextField
              value={organization}
              onChange={setOrganization}
              ariaLabel="Organization"
              placeholder="Acme Dev"
            />
          </div>
          <div className="flex flex-wrap items-end gap-4">
            <div className="w-28">
              <label className={LABEL}>Valid (days)</label>
              <TextField
                value={days}
                onChange={setDays}
                ariaLabel="Validity in days"
              />
            </div>
            <div>
              <span className={LABEL}>Key</span>
              <Segmented
                options={KEY_TYPES}
                value={keyType}
                onChange={setKeyType}
                ariaLabel="Key type"
              />
            </div>
            <Toggle active={isCa} onClick={() => setIsCa(!isCa)}>
              CA certificate
            </Toggle>
          </div>
          <p className="text-xs text-fg-subtle">
            For local development and tests only: browsers will warn until you
            trust it. ECDSA P-256 and RSA work everywhere; browsers don't accept
            Ed25519 for TLS yet. The private key never leaves this device.
          </p>
        </div>
      }
      output={
        error ? (
          <ErrorBox message={error} />
        ) : result ? (
          <GeneratedOutput result={result} />
        ) : (
          <Placeholder>
            Enter a hostname (or click Sample) and click Generate. You get a PEM
            certificate and its PKCS#8 private key.
          </Placeholder>
        )
      }
    />
  );
}

function GeneratedOutput({ result }: { result: GeneratedCert }) {
  const { info } = result;
  return (
    <div className="space-y-3">
      <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1.5 rounded-xl border border-border bg-surface px-3 py-2.5 text-xs">
        {[
          ["Subject", info.subject],
          ["Valid from", info.not_before],
          ["Valid until", info.not_after],
          ["Serial", info.serial],
        ].map(([label, value]) => (
          <div key={label} className="contents">
            <dt className="uppercase tracking-wider text-fg-subtle">{label}</dt>
            <dd className="break-all font-mono text-fg">{value}</dd>
          </div>
        ))}
      </dl>
      <div className="flex flex-wrap gap-2">
        <DownloadButton filename="cert.pem" content={result.certificate} />
        <DownloadButton filename="key.pem" content={result.private_key} />
      </div>
      <OutputBlock label="Certificate" value={result.certificate} />
      <OutputBlock label="Private key" value={result.private_key} />
    </div>
  );
}

function DownloadButton({
  filename,
  content,
}: {
  filename: string;
  content: string;
}) {
  return (
    <button
      type="button"
      onClick={() =>
        void downloadText(filename, content, "application/x-pem-file")
      }
      className="inline-flex items-center gap-1.5 rounded-md border border-border bg-surface px-2.5 py-1 text-xs text-fg hover:border-border-strong"
    >
      <Download className="size-3.5" />
      {filename}
    </button>
  );
}
