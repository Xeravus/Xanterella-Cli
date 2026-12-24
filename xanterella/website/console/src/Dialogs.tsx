import { useEffect, useRef, useState } from "preact/hooks";
import { api, inventory, labels, rowName, type Kind, type Row } from "./model";
import { Icon } from "./Art";
export const operations = {
  "config/check": [
    "Konfiguration prüfen",
    "Die Flake-Konfiguration auf dem Server prüfen.",
  ],
  extract: [
    "Konfiguration einlesen",
    "Hosts, Profile, Module und Templates aus dem Konfigurationsverzeichnis in die Datenbank einlesen.",
  ],
  generate: [
    "Konfiguration generieren",
    "Eine neue Konfiguration aus dem aktuellen Inventar generieren.",
  ],
  deploy: [
    "Deployment starten",
    "Die Konfiguration auf den ausgewählten Hosts anwenden.",
  ],
  clear: [
    "Datenbank leeren",
    "Alle Inventareinträge aus der Serverdatenbank löschen.",
  ],
  wipe: [
    "Konfigurationsverzeichnis löschen",
    "Das gesamte konfigurierte Verzeichnis auf dem Server samt Inhalt löschen.",
  ],
} as const;
export type Operation = keyof typeof operations;
export type DialogState =
  | { kind: Kind; type: "new" }
  | { kind: Kind; type: "detail"; row: Row }
  | { type: "operation"; op: Operation };
const arrays = ["profiles", "hardware", "options", "imports", "config", "follows"];
export function Dialog({
  state,
  hosts,
  close,
  changed,
  notice,
}: {
  state: DialogState;
  hosts: Row[];
  close: () => void;
  changed: () => void;
  notice: (msg: string) => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [detail, setDetail] = useState<Row | null>(null),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false),
    [remove, setRemove] = useState(false);
  const [allHosts, setAllHosts] = useState(false);
  const [field, setField] = useState("option"),
    [value, setValue] = useState("");
  const path =
    state.type === "detail"
      ? state.kind + "/" + encodeURIComponent(rowName(state.row))
      : "";
  useEffect(() => {
    const el = dialog.current!;
    el.showModal();
    return () => el.close();
  }, []);
  useEffect(() => {
    let active = true;
    if (path)
      api<Row>(path)
        .then((data) => active && setDetail(data))
        .catch((e) => active && setError(e.message));
    return () => {
      active = false;
    };
  }, [path]);
  async function run(task: () => Promise<void>) {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      await task();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }
  const submit = (form: HTMLFormElement) =>
    run(async () => {
      const data = new FormData(form);
      if (state.type === "new") {
        const payload: Record<string, unknown> = {};
        for (const key of inventory[state.kind].fields) {
          const raw = String(data.get(key) ?? "");
          if (arrays.includes(key)) {
            const parsed = JSON.parse(raw || "[]");
            if (!Array.isArray(parsed))
              throw Error(labels[key] + " muss ein JSON-Array sein.");
            payload[key] = parsed;
          } else if (key === "remote_deploy" || key === "readable" || key === "flake")
            payload[key] = data.has(key);
          else if (key === "content") {
            const file = data.get("upload") as File;
            payload.content = Array.from(
              file?.name
                ? new Uint8Array(await file.arrayBuffer())
                : new TextEncoder().encode(raw),
            );
          } else payload[key] = raw.trim();
        }
        await api(state.kind + "/create", "POST", payload);
        notice(inventory[state.kind].single + " angelegt.");
      } else if (state.type === "operation") {
        const selected = data.getAll("host");
        if (state.op === "deploy" && !allHosts && !selected.length)
          throw Error("Wähle mindestens einen Host aus.");
        const selectedDeployment = state.op === "deploy" && !allHosts;
        const result = await api<{ generation?: number }>(
          state.op,
          selectedDeployment ? "POST" : "GET",
          selectedDeployment ? { hosts: selected } : undefined,
        );
        notice(
          state.op === "generate"
            ? `Generierung #${result.generation} gestartet.`
            : state.op === "deploy"
              ? "Deployment gestartet. Fortschritt im Ereignisstrom."
              : "Aktion abgeschlossen.",
        );
      }
      changed();
      close();
    });
  const title =
    state.type === "operation"
      ? operations[state.op][0]
      : state.type === "new"
        ? inventory[state.kind].single + " anlegen"
        : rowName(state.row);
  return (
    <dialog
      ref={dialog}
      onCancel={(e) => {
        e.preventDefault();
        if (!busy) close();
      }}
      aria-labelledby="modal-title"
    >
      <header>
        <h2 id="modal-title">{title}</h2>
        <button
          class="iconBtn"
          aria-label="Schließen"
          disabled={busy}
          onClick={close}
        >
          <Icon name="close" />
        </button>
      </header>
      {error && (
        <p class="error" role="alert">
          {error}
        </p>
      )}
      {state.type === "detail" ? (
        <>
          {detail ? (
            <dl>
              {Object.entries(detail).map(([k, v]) => (
                <div key={k}>
                  <dt>{labels[k] ?? k}</dt>
                  <dd>
                    <code>
                      {typeof v === "object"
                        ? JSON.stringify(v, null, 2)
                        : String(v)}
                    </code>
                  </dd>
                </div>
              ))}
            </dl>
          ) : (
            !error && <p role="status">Details laden …</p>
          )}
          {detail && ["hosts", "profiles"].includes(state.kind) && (
            <details>
              <summary>Zuordnungen bearbeiten</summary>
              <select
                aria-label="Zuordnung"
                value={field}
                onChange={(e) => setField(e.currentTarget.value)}
              >
                <option value="option">Option</option>
                {state.kind === "hosts" && (
                  <option value="profiles">Profil</option>
                )}
              </select>
              <label>
                Wert als JSON
                <textarea
                  value={value}
                  onInput={(e) => setValue(e.currentTarget.value)}
                />
              </label>
              <div class="actions">
                {["POST", "DELETE"].map((method) => (
                  <button
                    disabled={busy}
                    onClick={() =>
                      run(async () => {
                        await api(
                          path + "/" + field,
                          method,
                          JSON.parse(value),
                        );
                        changed();
                        setDetail(await api<Row>(path));
                        notice("Zuordnung aktualisiert.");
                      })
                    }
                  >
                    {method === "POST" ? "Hinzufügen" : "Entfernen"}
                  </button>
                ))}
              </div>
            </details>
          )}
          <footer>
            {state.kind === "hosts" && (
              <button
                disabled={busy}
                onClick={() =>
                  run(async () => {
                    await api(
                      "ping/" + encodeURIComponent(String(state.row.ip)),
                    );
                    notice("Host erreichbar.");
                  })
                }
              >
                Ping prüfen
              </button>
            )}
            <button
              class="danger"
              disabled={busy}
              onClick={() => {
                if (!remove) {
                  setRemove(true);
                  return;
                }
                void run(async () => {
                  await api(path, "DELETE");
                  notice("Eintrag gelöscht.");
                  changed();
                  close();
                });
              }}
            >
              {remove ? "Endgültig löschen" : "Eintrag löschen"}
            </button>
          </footer>
        </>
      ) : (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void submit(e.currentTarget);
          }}
        >
          {state.type === "operation" ? (
            <>
              <p>{operations[state.op][1]}</p>
              {state.op === "deploy" && (
                <fieldset>
                  <legend>Zielhosts</legend>
                  <label class="check">
                    <input
                      type="checkbox"
                      checked={allHosts}
                      onChange={(e) => setAllHosts(e.currentTarget.checked)}
                    />
                    Alle Hosts der Flake deployen
                  </label>
                  {allHosts
                    ? null
                    : hosts.length === 0
                      ? "Keine Hosts vorhanden."
                      : hosts.map((h) => (
                          <label class="check">
                            <input
                              type="checkbox"
                              name="host"
                              value={rowName(h)}
                            />
                            {rowName(h)}
                          </label>
                        ))}
                </fieldset>
              )}
            </>
          ) : (
            <>
              {inventory[state.kind].fields
                .filter((k) => !arrays.includes(k))
                .map((k) =>
                  k === "readable" || k === "remote_deploy" || k === "flake" ? (
                    <label class="check">
                      <input
                        name={k}
                        type="checkbox"
                        defaultChecked={k !== "remote_deploy"}
                      />
                      {labels[k]}
                    </label>
                  ) : (
                    <label>
                      {labels[k]}
                      {k === "content" ? (
                        <textarea name={k} />
                      ) : (
                        <input
                          name={k}
                          required={k !== "desc"}
                          defaultValue={k === "system" ? "x86_64-linux" : ""}
                        />
                      )}
                    </label>
                  ),
                )}
              {state.kind === "raw" ? (
                <label>
                  Datei hochladen (ersetzt den Textinhalt)
                  <input type="file" name="upload" />
                </label>
              ) : (
                <details>
                  <summary>Nix-Werte (JSON-Arrays)</summary>
                  {inventory[state.kind].fields
                    .filter((k) => arrays.includes(k))
                    .map((k) => (
                      <label>
                        {labels[k]}
                        <textarea name={k} defaultValue="[]" />
                      </label>
                    ))}
                </details>
              )}
            </>
          )}
          <footer>
            <button type="button" disabled={busy} onClick={close}>
              Abbrechen
            </button>
            <button class="primary" disabled={busy}>
              {busy ? "Wird ausgeführt …" : title}
            </button>
          </footer>
        </form>
      )}
    </dialog>
  );
}
