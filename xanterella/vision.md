# Xanterella Ecosystem - Entwicklungs-Roadmap

## Wo ich stehe · 13. Dezember 2026

Ich kann meine Nix-Konfiguration importieren, aus SQLite neu generieren und die Änderungen als PR gegen meinen Hauptbranch prüfen. Auf GitHub habe ich den Ablauf selbst benutzt. Für Forgejo und GitLab sind die API-Anbindungen implementiert. Lokale Integrationstests prüfen die Requests und die Reaktion auf abgelehnte Anfragen. [Git-Anbindungen](core/src/git.rs) · [Anbietertests](core/tests/git_providers.rs)

Das CLI liest Serveradresse und Importverzeichnis aus der Config und erzeugt Shell-Completions. Mit `settings show git-provider` sehe ich den aktiven Anbieter. Ändern kann ich ihn über die TOML. [CLI](cli/src/commands.rs)

- [x] **Flake-Check zur Laufzeit steuern.** Mit `settings change flake-check pause 2` überspringe ich die nächsten zwei anstehenden Checks. Den Ablauf aus Pausieren, Abfragen mit `settings show flake-check` und erneutem Aktivieren mit `settings change flake-check enable` habe ich am laufenden Server geprüft. Die API weist eine Pause von null Läufen zurück und erhält die vorherige Einstellung. [Settings-Handler](server/src/settings.rs) · [Router-Tests](server/tests/support/router.rs)
- [x] **Nach einem fehlgeschlagenen Flake-Check erneut generieren.** Xanterella stellt Index und Arbeitsverzeichnis des Generation-Checkouts aus `HEAD` wieder her. Ein Regressionstest prüft, dass danach der nächste Lauf im selben Checkout starten kann. [Git-Workflow-Tests](core/tests/git_workflow.rs)

Beim Testlauf vom **11. Dezember** bestanden **98 Tests**. Tarpaulin meldete **69,62 % Zeilenabdeckung**, bei einem Zielbereich von 60–80 % und einer CI-Untergrenze von 60 %. Die offenen Compilerwarnungen für das Update habe ich bereinigt.

## Meine nächsten Backend-Schritte

- [ ] **Als Nächstes eine Generation im CLI verfolgen.** Der Server liefert beim Start bereits die Generation-ID. Das CLI soll sie ausgeben. Für `generation status <ID>` braucht es einen GET-Endpunkt, der die vorhandene Datenbankabfrage `get_generation(id)` nutzt. Eine unbekannte ID soll HTTP 404 liefern. [Generierung](server/src/generate.rs) · [Datenbankabfrage](core/src/database/generation.rs)
- [ ] **Fehler und Logging an einem Ablauf vereinheitlichen.** Beim Erstellen eines PR anfangen: Der Core gibt den konkreten Anbieterfehler zurück, der Hintergrundjob protokolliert einmal die Ursache mit Generation-ID und speichert den Status. Danach das Muster auf weitere Schritte übertragen. [Fehlertypen](core/src/result.rs)
- [ ] **Forgejo und GitLab praktisch erproben.** Pro Anbieter aus einer Generation einen Vorschlag im Testrepo öffnen und Zielbranch sowie Diff prüfen.
- [ ] **CLI-Fehler an Skripte weitergeben.** Die Settings-Requests prüfen den HTTP-Status bereits. Wenn ein Request scheitert, soll der Dispatcher den Fehler bis an `main` weiterreichen, damit der Prozess mit einem Fehlercode endet. [Settings-Requests](cli/src/server/settings.rs) · [Dispatcher](cli/src/commands.rs)
- [ ] **Vor der Freigabe im LAN den Zugriff regeln.** Für den eigenen Test einen separaten Checkout verwenden. Den Zugriff auf verändernde Endpunkte wie `/wipe` vor dem Netzwerkbetrieb absichern.

**Für später:** Manuelle Änderungen aus dem Hauptbranch zurück in die Datenbank übernehmen. Bis dahin prüfe ich den PR-Diff vor dem Merge. Das Web-Dashboard greife ich wieder auf, wenn ich React lerne. Für Übungen zu Traits, Generics und Ownership habe ich meine [Rust-Lernroadmap](Roadmap.md).

## Phase 1: Backend Foundation & API (Server) - *Größtenteils Abgeschlossen*
Der Kern der Datenhaltung und die Schnittstelle zum Dateisystem (Prolyxena).

- [x] **Datenbank-Design (SQLite)**
  - [x] Tabelle `hosts` (inkl. system, remote_deploy, imports, config, etc.)
  - [x] Tabelle `profiles`
  - [x] Tabelle `modules`
  - [x] Tabelle `templates`
  - [x] Tabelle `raw` (BLOB für Binärdaten, readable Flag)
- [x] **Axum REST-API (CRUD-Endpunkte)**
  - [x] `/hosts` (GET, POST, DELETE)
  - [x] `/profiles` (GET, POST, DELETE)
  - [x] `/modules` (GET, POST, DELETE)
  - [x] `/templates` (GET, POST, DELETE)
  - [x] `/raw` (GET, POST, DELETE) - *inklusive sicherem Binär-Upload*
- [x] **VFS & Extraction (Nixtractor)**
  - [x] Nix-AST Parsing aus dem Dateisystem.
  - [x] Relatives Pfad-Handling (`strip_prefix`, Hash-Fallback für kaputtes UTF-8).
- [x] **Live-Event System**
  - [x] Server-Sent Events (SSE) für Status-Updates an das Frontend.

## Phase 2: Web - Config Modifikation Interface 
Das interaktive Dashboard (Arcane UI), um die Datenbank zu verwalten.

- [ ] **Frontend Grundgerüst & Routing**
  - [x] Basis HTML/CSS/JS (Dark/Arcane Theme).
  - [x] Tab-Navigation (Dashboard, Hosts, Profiles, Modules, Templates).
  - [x] Tab-Navigation für "Raw Files" ergänzen.
- [ ] **Host Management UI**
  - [x] Tabelle zur Anzeige aller Hosts.
  - [ ] "Add Host" Modal/Formular (Eingabefelder für Hostname, IP, Systemarchitektur).
  - [ ] Toggle für `remote_deploy` (Local vs Remote).
  - [ ] Multi-Select Dropdowns, um Profiles und Modules mit einem Host zu verknüpfen (API: `host_add_profile`, `host_add_option`).
- [ ] **Profile, Module & Template Management UI**
  - [ ] Formulare zum Erstellen von Profilen (Name, Pfad).
  - [ ] Code-Editor-Komponente (z.B. Monaco Editor oder CodeMirror) zum Bearbeiten der rohen `.nix` Inhalte für Module und Templates im Browser.
- [ ] **Raw Files Management UI**
  - [ ] Drag & Drop Feld für Datei-Uploads (z.B. `.age` Secrets).
  - [ ] Binär-Upload-Logik in JavaScript (`fetch` mit rohen Bytes).

## Phase 3: Config Ansicht Interface (Read-Only)
Die Möglichkeit, die geplante oder generierte Config im Browser zu überprüfen.

- [ ] **Nix File Viewer**
  - [ ] Baumstruktur (Tree View) der generierten Dateien anzeigen (ähnlich einem IDE-Explorer).
  - [ ] Syntax-Highlighting für Nix im Browser.
  - [ ] Anzeige von Raw-Textdateien (Python-Skripte etc.), Ausblenden von Binärdaten (Hex-Dump oder Warnung "Binary File").
- [ ] **Diff View**
  - [ ] Visualisierung der Änderungen (Was wird hinzugefügt/gelöscht), bevor der Build gestartet wird.

## Phase 4: Config Rebuild Ansicht & Git Automatisierung
Der Übergang von der Datenbank in das Dateisystem und die Versionskontrolle.

- [ ] **Der "Generate Config" Workflow**
  - [x] `generate_config` Endpunkt im Backend (schreibt VFS auf Festplatte).
  - [x] Schreiben der Raw-Files (Binärdaten 1:1 auf die Disk dumpen).
  - [ ] Frontend: "Apply Changes" Button, der den Endpunkt triggert.
- [x] **Git & Versionskontrolle**
  - [x] Pro Generation vom aktuellen Remote-Hauptbranch abzweigen, die generierten Dateien übernehmen und Änderungen stagen.
  - [x] Bei leerem Diff den Status `Unchanged` speichern. Bei Änderungen nach dem optionalen Flake-Check committen, den Generation-Branch pushen und einen Pull- oder Merge-Request öffnen.
- [ ] **Nix Flake Check & Rollback**
  - [x] Bei aktiviertem Check die generierte Flake vor dem Commit prüfen. Bei einem Fehler den Lauf als `Failed` speichern.
  - [x] Nach einem fehlgeschlagenen Check den Generation-Checkout für den nächsten Lauf wiederherstellen.
  - [ ] Die Ursache des fehlgeschlagenen Checks über SSE sichtbar machen.

## Phase 5: Remote Deployment Status & Installation
Das tatsächliche Ausrollen der Config auf die Server.

- [ ] **Deployment Backend**
  - [x] Colmena-Integration / `nixos-rebuild` Remote Ausführung.
  - [ ] Streaming der Build-Logs (stdout/stderr) über das bestehende SSE (`event_stream`) in die Console-Komponente des Web-Dashboards.
- [ ] **Rebuild Status UI**
  - [ ] Live-Fortschrittsbalken pro Host während des Deployments.
  - [ ] Matrix-Multiplikation-Screensaver / "Xanterella" Hacker-Text-Animation (während lange Builds laufen).
  - [ ] Erfolgs-/Fehler-Indikatoren (Grüner Haken / Rotes Kreuz) pro Node am Ende des Deployments.

## Phase 6: Caching & Attic Nix Binary Cache
Optimierung der Build-Zeiten für dein Homelab.

- [ ] **Attic Integration**
  - [ ] Automatischer Push der gebauten Derivations in deinen Attic-Server nach erfolgreichem Build.
  - [ ] Generierung der `nix.settings.substituters` und `nix.settings.trusted-public-keys` für alle Hosts in der `hosts.nix`, um den Attic Cache zu nutzen.
- [ ] **Caching UI**
  - [ ] Anzeige der Cache-Hit-Rate im Dashboard.
  - [ ] Button zum manuellen Clearen/Verwalten des Binary Caches.

## Phase 7: Homelabbing Services & Uptime Monitor
Direkte System-Integration und Überwachung.

- [ ] **Uptime Monitor / Heartbeat**
  - [x] Ping & SSH-Ping Endpunkte (`/ping/:ip`).
  - [ ] CRON-Job / Hintergrund-Task im Backend, der alle x Minuten alle Hosts aus der Datenbank anpingt.
  - [ ] Dashboard-Integration: Status-Ampel (Grün/Gelb/Rot) für jeden Host basierend auf der letzten Heartbeat-Antwort.
- [ ] **Direkte Config Integration**
  - [ ] Auslesen spezifischer Services (z.B. läuft ein Webserver, Docker, etc.) aus der generierten Config und Anzeige im Dashboard als "Active Services".

## Phase 8: Daemon & Auto-Init (Sidequests / Future)
USB-Automatisierung und Initial-Setup für neue Bare-Metal Server.

- [ ] **Init Setup**
  - [ ] Automatisches Befüllen der `xanterella.db` bei initialem Start aus einer leeren Umgebung.
  - [ ] Injektion der Base-Configs (WLAN, Tailscale) via API.
- [ ] **USB Daemon**
  - [ ] Hintergrundprozess, der einen eingesteckten USB-Stick erkennt.
  - [ ] Automatisches Flashen einer NixOS-ISO mit vorab injiziertem Tailscale-Key zur Remote-Installation (Zero-Click Provisioning).
- [ ] **CI/CD Testing**
  - [ ] Ephemeral Integration Testing (Starten der generierten Config in einer temporären QEMU-VM über GitHub Actions, bevor es aufs Homelab deployed wird).
