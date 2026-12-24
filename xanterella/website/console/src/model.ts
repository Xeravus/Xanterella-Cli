export const inventory = {
  hosts: {
    label: "Hosts",
    single: "Host",
    symbol: "Hs",
    icon: "server",
    fields: [
      "hostname",
      "ip",
      "system",
      "remote_deploy",
      "profiles",
      "hardware",
      "options",
      "config",
      "imports",
    ],
  },
  profiles: {
    label: "Profile",
    single: "Profil",
    symbol: "Pr",
    icon: "layers",
    fields: ["name", "dir", "options"],
  },
  modules: {
    label: "Module",
    single: "Modul",
    symbol: "Md",
    icon: "cube",
    fields: ["name", "desc", "category", "options", "config"],
  },
  templates: {
    label: "Templates",
    single: "Template",
    symbol: "Te",
    icon: "layout",
    fields: ["name", "path", "config"],
  },
  packages: {
    label: "Pakete", single: "Paket", symbol: "Pk", icon: "cube",
    fields: ["name", "url", "flake", "follows"],
  },
  raw: {
    label: "Rohdateien",
    single: "Rohdatei",
    symbol: "Rf",
    icon: "file",
    fields: ["name", "path", "readable", "content"],
  },
} as const;
export type Kind = keyof typeof inventory;
export const kinds = Object.keys(inventory) as Kind[];
export type Page = Kind | "overview" | "workflows" | "events";
export type Row = {
  id: number;
  hostname?: string;
  name?: string;
  ip?: string;
  system?: string;
  remote_deploy?: boolean;
  [key: string]: unknown;
};
export const rowName = (row: Row) => row.hostname ?? row.name ?? "";
export const labels: Record<string, string> = {
  url: "URL",
  follows: "Follows",
  flake: "Flake",
  hostname: "Hostname",
  name: "Name",
  ip: "IP-Adresse",
  system: "Architektur",
  remote_deploy: "Remote-Deployment",
  profiles: "Profile",
  hardware: "Hardware",
  options: "Optionen",
  config: "Konfiguration",
  imports: "Imports",
  dir: "Verzeichnis",
  desc: "Beschreibung",
  category: "Kategorie",
  path: "Pfad",
  content: "Dateiinhalt",
  readable: "Als Text lesbar",
};
export class ApiError extends Error {
  constructor(readonly status: number, message: string) { super(message); }
}

export async function api<T>(
  path: string,
  method = "GET",
  payload?: unknown,
): Promise<T> {
  const response = await fetch("/" + path, {
    method,
    cache: "no-store",
    signal:
      method === "GET" &&
      /^(health|hosts|profiles|modules|templates|packages|raw)(\/|$)/.test(path)
        ? AbortSignal.timeout(15000)
        : undefined,
    headers:
      payload === undefined ? {} : { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
  const text = await response.text();
  if (!response.ok) {
    let reason = text;
    try {
      reason = JSON.parse(text).error ?? text;
    } catch {
      /* Axum also returns plain text. */
    }
    throw new ApiError(response.status, `${response.status} · ${reason || response.statusText}`);
  }
  return JSON.parse(text);
}
