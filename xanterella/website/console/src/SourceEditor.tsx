import { useEffect, useRef, useState } from "preact/hooks";
import { api, ApiError, labels, rowName, type Kind, type Row } from "./model";
import { Icon } from "./Art";

import { NixEditor } from "./NixEditor";

type Source = { source: string; hash: string | null };

export type EditorTarget = { kind: Exclude<Kind, "raw">; row: Row };

const fields: Record<EditorTarget["kind"], string[]> = {
  hosts: ["config", "hardware", "profiles", "options", "imports"],
  modules: ["config", "options"],
  profiles: ["options"],
  packages: ["follows"],
  templates: ["config"],
};

export function SourceEditor({ kind, row, close, changed }: EditorTarget & {
  close: () => void;
  changed: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [field, setField] = useState(fields[kind][0]);
  const resource = kind + "/" + encodeURIComponent(rowName(row)) + "/source";
  const sourcePath = (key: string) =>
    kind === "templates" || kind === "packages" ? resource : resource + "/" + key;
  type Buffer = Source & { draft: string; version: number; conflict: boolean };
  const [buffers, setBuffers] = useState<Record<string, Buffer>>({});
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState("");
  const [saved, setSaved] = useState(false);
  const buffer = buffers[field];
  const dirty = buffer && buffer.draft !== buffer.source;
  const anyDirty = Object.values(buffers).some(b => b.draft !== b.source);

  async function load(key: string) {
    setBusy(true);
    setError("");
    try {
      const current = await api<Source>(sourcePath(key));
      setBuffers(prev => ({ ...prev, [key]: {
        ...current, draft: current.source, version: (prev[key]?.version ?? 0) + 1, conflict: false,
      } }));
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }

  useEffect(() => {
    const el = dialog.current!;
    el.showModal();
    void load(field);
    return () => el.close();
  }, []);

  useEffect(() => {
    if (!anyDirty) return;
    const warn = (event: BeforeUnloadEvent) => event.preventDefault();
    window.addEventListener("beforeunload", warn);
    return () => window.removeEventListener("beforeunload", warn);
  }, [anyDirty]);

  function select(key: string) {
    if (busy || key === field) return;
    setField(key);
    setSaved(false);
    setError("");
    if (!buffers[key]) void load(key);
  }

  async function save() {
    if (!buffer || busy || buffer.conflict || !dirty) return;
    const { hash: baseHash, draft } = buffer;
    setBusy(true);
    setError("");
    try {
      const { hash } = await api<{ hash: string }>(sourcePath(field), "PUT", { source: draft, hash: baseHash });
      setBuffers(prev => {
        const next = { ...prev };
        // Our PUT changed only this field. Siblings based on the same row revision
        // can advance safely. A sibling opened at an older revision must keep it.
        for (const [key, other] of Object.entries(prev)) {
          if (other.hash === baseHash) next[key] = { ...other, hash };
        }
        next[field] = { ...next[field], source: draft };
        return next;
      });
      setSaved(true);
      changed();
    } catch (e) {
      if (e instanceof ApiError && e.status === 409) {
        setBuffers(prev => ({ ...prev, [field]: { ...prev[field], conflict: true } }));
      } else {
        setError(e instanceof Error ? e.message : String(e));
      }
    } finally {
      setBusy(false);
    }
  }

  function dismiss() {
    if (!busy && (!anyDirty || window.confirm("Ungespeicherte Änderungen in allen Feldern verwerfen?"))) close();
  }

  return (
    <dialog ref={dialog} class="templateEditor" aria-labelledby="editor-title"
      onCancel={event => {
        event.preventDefault();
        if (!dialog.current?.querySelector(".nixEditor :focus")) dismiss();
      }}
      onKeyDownCapture={event => {
        if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") {
          event.preventDefault();
          event.stopPropagation();
          void save();
        }
      }}>
      <header>
        <div><h2 id="editor-title">{rowName(row)}</h2>{typeof row.path === "string" && <code>{row.path}</code>}</div>
        <button class="iconBtn" aria-label="Schließen" disabled={busy} onClick={dismiss}><Icon name="close" /></button>
      </header>
      {fields[kind].length > 1 && <div class="editorTabs" role="group" aria-label="Offene Felder">
        {fields[kind].map(key => {
          const tab = buffers[key];
          return <button key={key} aria-pressed={field === key} disabled={busy}
            onClick={() => select(key)}>{labels[key]}{tab && tab.draft !== tab.source &&
              <span aria-label="ungespeichert"> •</span>}</button>;
        })}
      </div>}
      {kind === "packages" && (
        <p class="followsHint">
          Follows als Nix-Attributset eingeben, z. B. <code>{'{ nixpkgs.follows = "nixpkgs"; }'}</code>.
          Für ein leeres Set <code>{"{}"}</code> verwenden.
        </p>
      )}
      {Object.entries(buffers).map(([key, tab]) => (
        <section key={key} hidden={field !== key} aria-label={labels[key]}>
          <NixEditor key={tab.version} initial={tab.source} label={labels[key] + " · Nix-Quelltext"}
            active={field === key} onSave={() => void save()} onEdit={draft => {
              setBuffers(prev => ({ ...prev, [key]: { ...prev[key], draft } }));
              setSaved(false);
            }} />
        </section>
      ))}
      {buffer?.conflict && <p class="error" role="alert">Der Serverstand hat sich geändert. Kopiere bei Bedarf deinen Entwurf, bevor du den Serverstand lädst.</p>}
      {error && <p class="error" role="alert">{error}</p>}
      <footer>
        <span role="status">{busy ? "Anfrage läuft …" : dirty ? "Ungespeicherte Änderungen" : saved ? "Gespeichert" : ""}</span>
        {(buffer?.conflict || (!busy && !buffer)) && <button disabled={busy} onClick={() => {
          if (!dirty || window.confirm("Änderungen in diesem Feld verwerfen?")) void load(field);
        }}>Serverstand laden</button>}
        <button class="primary" disabled={busy || !dirty || buffer?.conflict} onClick={() => void save()}>Speichern</button>
      </footer>
    </dialog>
  );
}
