import { render } from "preact";
import { useEffect, useRef, useState } from "preact/hooks";
import { Atom, Icon, Mark } from "./Art";
import {
  Dialog,
  operations,
  type DialogState,
  type Operation,
} from "./Dialogs";
import {
  api,
  inventory,
  kinds,
  rowName,
  type Kind,
  type Page,
  type Row,
} from "./model";
import { SourceEditor, type EditorTarget } from "./SourceEditor";
import "./style.css";

const pages = {
  overview: "Übersicht",
  workflows: "Workflows",
  events: "Ereignisse",
  ...Object.fromEntries(kinds.map((k) => [k, inventory[k].label])),
} as Record<Page, string>;
function currentPage(): Page {
  const key = location.hash.slice(1);
  return Object.hasOwn(pages, key) ? (key as Page) : "overview";
}
type Log = {
  state: "Run" | "Finish" | "Failed" | "Action";
  step: string;
  time: string;
  id: number;
};
const stamp = () =>
  new Date().toLocaleTimeString("de-DE", {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
function App() {
  const [page, setPage] = useState(currentPage),
    [menu, setMenu] = useState(false),
    [search, setSearch] = useState("");
  const [data, setData] = useState<Partial<Record<Kind, Row[]>>>({}),
    [errors, setErrors] = useState<Partial<Record<Kind, string>>>({});
  const [online, setOnline] = useState<boolean | null>(null),
    [live, setLive] = useState(false),
    [logs, setLogs] = useState<Log[]>([]);
  const [loading, setLoading] = useState(true),
    [updated, setUpdated] = useState(""),
    [dialog, setDialog] = useState<DialogState | null>(null),
    [message, setMessage] = useState("");
  const [editor, setEditor] = useState<EditorTarget | null>(null);
  const version = useRef(0);
  async function refresh() {
    const token = ++version.current;
    setLoading(true);
    const health = api<{ status: string }>("health")
      .then((r) => r.status === "ok")
      .catch(() => false);
    const results = await Promise.allSettled(
      kinds.map(async (k) => {
        const list = await api<Record<Kind, Row[]>>(k);
        if (!Array.isArray(list[k]))
          throw Error("Unerwartete Antwort des Servers.");
        return list[k];
      }),
    );
    const connected = await health;
    if (token !== version.current) return;
    const next: typeof data = {},
      failures: typeof errors = {};
    results.forEach((r, i) => {
      if (r.status === "fulfilled") next[kinds[i]] = r.value;
      else failures[kinds[i]] = String(r.reason);
    });
    setOnline(connected);
    setData(next);
    setErrors(failures);
    setUpdated(stamp());
    setLoading(false);
  }
  useEffect(() => {
    void refresh();
    const navigate = () => {
      setPage(currentPage());
      setMenu(false);
      setSearch("");
    };
    window.addEventListener("hashchange", navigate);
    const stream = new EventSource("/stream");
    stream.onopen = () => setLive(true);
    stream.onerror = () => setLive(false);
    let timer: ReturnType<typeof setTimeout>,
      seq = 0;
    stream.onmessage = (e) => {
      try {
        const event = JSON.parse(e.data);
        if (
          !["Run", "Finish", "Failed", "Action"].includes(event.state) ||
          typeof event.step !== "string"
        )
          return;
        setLogs((prev) =>
          [{ ...event, time: stamp(), id: ++seq }, ...prev].slice(0, 200),
        );
        if (event.state === "Finish") {
          clearTimeout(timer);
          timer = setTimeout(refresh, 350);
        }
      } catch {
        /* Ignore malformed stream messages. */
      }
    };
    return () => {
      clearTimeout(timer);
      stream.close();
      window.removeEventListener("hashchange", navigate);
    };
  }, []);
  useEffect(() => {
    if (!message) return;
    const t = setTimeout(() => setMessage(""), 6000);
    return () => clearTimeout(t);
  }, [message]);
  function nav(key: Page, icon: string) {
    return (
      <a
        href={"#" + key}
        class={page === key ? "active" : ""}
        aria-current={page === key ? "page" : undefined}
        onClick={() => setMenu(false)}
      >
        <Icon name={icon} />
        {pages[key]}
      </a>
    );
  }
  function table(kind: Kind, compact = false) {
    const rows = (data[kind] ?? []).filter((r) =>
      rowName(r)
        .toLowerCase()
        .includes(compact ? "" : search.toLowerCase()),
    );
    const visible = compact ? rows.slice(0, 5) : rows;
    const attr =
      kind === "hosts"
        ? "ip"
        : kind === "profiles"
          ? "dir"
          : kind === "modules"
            ? "category"
            : kind === "packages" ? "url" : "path";
    return (
      <section class="panel">
        <div class="panelHead">
          <h2>
            <Icon name={inventory[kind].icon} />
            {compact ? "Host-Inventar" : inventory[kind].label}
          </h2>
          {compact ? (
            <a class="textLink" href="#hosts">
              Alle Hosts
            </a>
          ) : (
            <button
              class="primary"
              onClick={() => setDialog({ type: "new", kind })}
            >
              <Icon name="plus" />
              {inventory[kind].single} anlegen
            </button>
          )}
        </div>
        {!compact && (
          <label class="search">
            <Icon name="search" />
            <input
              aria-label="Nach Namen suchen"
              placeholder="Nach Namen suchen …"
              value={search}
              onInput={(e) => setSearch(e.currentTarget.value)}
            />
          </label>
        )}
        <div class="scroll">
          <table>
            <thead>
              <tr>
                <th>{kind === "hosts" ? "Hostname" : "Name"}</th>
                <th>
                  {
                    {
                      ip: "IP-Adresse",
                      dir: "Verzeichnis",
                      category: "Kategorie",
                      path: "Pfad",
                      url: "URL",
                    }[attr]
                  }
                </th>
                {kind === "hosts" && <th>Architektur</th>}
                {kind !== "raw" && <th>Quelltext</th>}
              </tr>
            </thead>
            <tbody>
              {visible.map((row) => (
                <tr key={row.id}>
                  <td>
                    <button
                      class="rowButton"
                      onClick={() => setDialog({ type: "detail", kind, row })}
                    >
                      {rowName(row)}
                    </button>
                  </td>
                  <td>{String(row[attr])}</td>
                  {kind === "hosts" && (
                    <td>
                      <span class="tag">{row.system}</span>
                    </td>
                  )}
                  {kind !== "raw" && <td><button onClick={() => setEditor({kind, row})}>Bearbeiten</button></td>}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        {!visible.length && (
          <div class="empty">
            <Icon name={inventory[kind].icon} size={24} />
            <strong>
              {errors[kind]
                ? "Inventar nicht verfügbar"
                : loading
                  ? "Inventar wird geladen …"
                  : search && !compact
                    ? "Keine Treffer"
                    : "Keine " + inventory[kind].label + " vorhanden"}
            </strong>
            {errors[kind] ? (
              <button onClick={refresh}>Erneut versuchen</button>
            ) : (
              !loading &&
              !search && (
                <button onClick={() => setDialog({ type: "new", kind })}>
                  {inventory[kind].single} anlegen
                </button>
              )
            )}
          </div>
        )}
      </section>
    );
  }
  function events(compact = false) {
    return (
      <section class="panel">
        <div class="panelHead">
          <h2>
            <Icon name="events" />
            Ereignisstrom
          </h2>
          <span class={"status " + (live ? "on" : "")}>
            <i />
            {live ? "Live" : "Getrennt"}
          </span>
        </div>
        {logs.length ? (
          <ol class="logs">
            {logs.slice(0, compact ? 4 : 200).map((l) => (
              <li key={l.id}>
                <i class={l.state} />
                <div>
                  <strong>{l.step}</strong>
                  <small>
                    {l.time} ·{" "}
                    {
                      {
                        Run: "Gestartet",
                        Action: "Aktion",
                        Finish: "Abgeschlossen",
                        Failed: "Fehlgeschlagen",
                      }[l.state]
                    }
                  </small>
                </div>
              </li>
            ))}
          </ol>
        ) : (
          <div class="empty">
            <Icon name="events" size={25} />
            <strong>Noch keine Ereignisse</strong>
            <small>Serveraktionen erscheinen hier live.</small>
          </div>
        )}
      </section>
    );
  }
  const category =
    page === "overview"
      ? "Dashboard"
      : kinds.includes(page as Kind)
        ? "Inventar"
        : "Betrieb";
  return (
    <div class="shell">
      {menu && (
        <button
          class="scrim"
          onClick={() => setMenu(false)}
          aria-label="Menü schließen"
        />
      )}
      <aside class={menu ? "open" : ""}>
        <div class="brand">
          <Mark />
          <div>
            Xanterella<small>NixOS Management</small>
          </div>
        </div>
        <nav>
          <small>ARBEITSBEREICH</small>
          {nav("overview", "overview")}
          <small>INVENTAR</small>
          {kinds.map((k) => nav(k, inventory[k].icon))}
          <small>BETRIEB</small>
          {nav("workflows", "workflows")}
          {nav("events", "events")}
        </nav>
        <div class="sideFoot">
          <span class="serverIcon">
            <Icon name="terminal" />
          </span>
          <div>
            Rust-Server
            <small>
              <i class={online ? "greenDot" : "greyDot"} />
              {online === null
                ? "Verbindung prüfen"
                : online
                  ? "Verbunden"
                  : "Nicht erreichbar"}
            </small>
          </div>
        </div>
      </aside>
      <main>
        <header class="topbar">
          <button
            class="mobile iconBtn"
            aria-label="Navigation öffnen"
            onClick={() => setMenu(true)}
          >
            <Icon name="menu" />
          </button>
          <Icon name="layout" />
          <span>Workspace</span>
          <em>/</em>
          <b>{pages[page]}</b>
          <span class={"status right " + (online ? "on" : "")}>
            <i />
            {online === null
              ? "Verbinde …"
              : online
                ? "API online"
                : "API offline"}
          </span>
        </header>
        <div class="workspace">
          <div class="pageHeading">
            <div>
              <div class="kicker">
                <span />
                {category}
              </div>
              <h1>{page === "overview" ? "Systemübersicht" : pages[page]}</h1>
            </div>
            <button onClick={refresh} disabled={loading}>
              <Icon name="refresh" size={16} />
              Aktualisieren
            </button>
          </div>
          {page === "overview" ? (
            <>
              <section class="hero">
                <div class="heroCopy">
                  <span class="heroLabel">
                    <Icon name="flask" size={15} /> KONFIGURATIONSLABOR
                  </span>
                  <h2>NixOS Labor</h2>
                  <p>Hosts, Konfigurationen und Deployments verwalten.</p>
                  <a class="limeBtn" href="#workflows">
                    <Icon name="workflows" size={16} />
                    Workflows öffnen
                  </a>
                </div>
                <Atom />
              </section>
              <div class="sectionTitle">
                <h2>Ressourcen</h2>
                <span>Inventarübersicht</span>
              </div>
              <div class="stats">
                {kinds.slice(0, 4).map((k) => (
                  <a href={"#" + k} class={"metric " + k}>
                    <div class="metricTop">
                      <strong>{inventory[k].label}</strong>
                      <Icon name={inventory[k].icon} size={17} />
                    </div>
                    <div class="metricBottom">
                      <b>{data[k]?.length ?? "–"}</b>
                      <span class="element">{inventory[k].symbol}</span>
                    </div>
                  </a>
                ))}
              </div>
              <div class="panels">
                {table("hosts", true)}
                {events(true)}
              </div>
            </>
          ) : page === "events" ? (
            events()
          ) : page === "workflows" ? (
            <section class="panel">
              {(Object.keys(operations) as Operation[]).map((op) => (
                <div class="workflow">
                  <div>
                    <h3>{operations[op][0]}</h3>
                    <p>{operations[op][1]}</p>
                  </div>
                  <button onClick={() => setDialog({ type: "operation", op })}>
                    Öffnen
                  </button>
                </div>
              ))}
            </section>
          ) : (
            table(page)
          )}
          <div class="footnote">
            <Icon name="clock" size={14} />
            {updated
              ? "Zuletzt abgefragt um " + updated
              : "Daten werden geladen …"}
          </div>
        </div>
      </main>
      {loading && !updated && (
        <div class="loader" role="status">
          <div class="loaderAtom">
            <span>Xe</span>
            <i />
          </div>
          Inventar wird geladen …
        </div>
      )}
      {editor && <SourceEditor {...editor} close={() => setEditor(null)} changed={refresh} />}
      {dialog && (
        <Dialog
          state={dialog}
          hosts={data.hosts ?? []}
          close={() => setDialog(null)}
          changed={refresh}
          notice={setMessage}
        />
      )}
      {message && (
        <div class="toast" role="status">
          {message}
          <button aria-label="Meldung schließen" onClick={() => setMessage("")}>
            <Icon name="close" />
          </button>
        </div>
      )}
    </div>
  );
}
render(<App />, document.getElementById("app")!);
