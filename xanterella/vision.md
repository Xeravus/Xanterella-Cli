# Xanterella – Entwicklungsroadmap

## Vor dem Release von v2.0

- [ ] **Generationen zuverlässig zurückmelden**
  - [ ] Bei `GET /generations` die ID aus `add_generation()` für Antwort und Events verwenden.
  - [ ] Beim Statuswechsel die Anzahl aktualisierter Zeilen prüfen. Für eine unbekannte ID 404 und für einen abgeschlossenen Lauf 409 zurückgeben.
- [x] **Editor und Dashboard prüfen**
  - [x] Für Paket-Follows beim Speichern ein Nix-Attributset verlangen und ungültige Eingaben mit 422 ablehnen.
  - [x] Im Ereignisstrom auch `Action` anzeigen.
  - [x] Den Ping-Button aus den Hostdetails entfernen.
- [ ] **Release vorbereiten**
  - [ ] Die doppelte Statusformatierung in `GenerationStatus` über `Display` und `to_str()` vereinheitlichen.
  - [ ] Die Fehlermeldung bei einer bereits laufenden Generierung korrigieren.
  - [ ] Die Versionsnummern von Core, Server und CLI für das Release abgleichen.
  - [x] Alle 118 Tests bestehen und die CI-Untergrenze von 60 % erreichen. Tarpaulin meldete am 24. Dezember 2026 65,76 % Zeilenabdeckung. Zielbereich 60–80 %.

## Phase 1: Backend Foundation & API (Server) - *Größtenteils Abgeschlossen*

- [x] **Datenbank-Design (SQLite)**
  - [x] Tabelle `hosts` (inkl. system, remote_deploy, imports, config, etc.)
  - [x] Tabelle `profiles`
  - [x] Tabelle `modules`
  - [x] Tabelle `templates`
  - [x] Tabellen `packages` und `generation`
  - [x] Tabelle `raw` (BLOB für Binärdaten, readable Flag)
- [x] **Axum REST-API (CRUD-Endpunkte)**
  - [x] `/hosts` (GET, POST, DELETE)
  - [x] `/profiles` (GET, POST, DELETE)
  - [x] `/modules` (GET, POST, DELETE)
  - [x] `/templates` (GET, POST, DELETE)
  - [x] Pakete über `/packages` verwalten.
  - [x] Beim Import neue, geänderte und unveränderte Einträge über ihren Hash unterscheiden.
  - [x] `/raw` (GET, POST, DELETE) - *inklusive sicherem Binär-Upload*
- [x] **VFS & Extraction (Nixtractor)**
  - [x] Nix-AST Parsing aus dem Dateisystem.
  - [x] Relatives Pfad-Handling (`strip_prefix`, Hash-Fallback für kaputtes UTF-8).
- [x] **Live-Event System**
  - [x] Server-Sent Events (SSE) für Status-Updates an das Frontend.

- [ ] **CLI und Einstellungen**
  - [x] Serveradresse und Importverzeichnis aus der Config übernehmen und Shell-Completions erzeugen.
  - [x] Git-Anbieter über `settings show git-provider` anzeigen und in TOML konfigurieren.
  - [x] **Flake-Check zur Laufzeit steuern.** Mit `settings change flake-check pause 2` überspringe ich die nächsten zwei anstehenden Checks. Den Ablauf aus Pausieren, Abfragen mit `settings show flake-check` und erneutem Aktivieren mit `settings change flake-check enable` habe ich am laufenden Server geprüft. Die API weist eine Pause von null Läufen zurück und erhält die vorherige Einstellung. [Settings-Handler](server/src/settings.rs) · [Router-Tests](server/tests/support/router.rs)
  - [x] **Fehler der Settings- und Info-Requests an Skripte weitergeben.** Der Dispatcher reicht Fehler bis an `main` weiter. Integrationstests prüfen den Exitcode des CLI. [Exitcode-Tests](cli/tests/exit_status.rs) · [Info-Tests](cli/tests/info.rs)
  - [ ] **Einzelne Hosts mit `info hosts <hostname>` anzeigen.** Ohne Namen bleibt die Listenansicht. Für die Detailansicht gibt es bereits `GET /hosts/<hostname>`. [Serverrouten](server/src/app.rs)
  - [ ] **Vor der Freigabe im LAN den Zugriff regeln.** Für den eigenen Test einen separaten Checkout verwenden. Den Zugriff auf verändernde Endpunkte wie `/wipe` vor dem Netzwerkbetrieb absichern.

- [ ] **Generationen im CLI verfolgen**
  - [x] **Status im Backend abfragen.** `GET /generations/<ID>` liefert den Lauf aus SQLite und bei unbekannter ID HTTP 404. [Handler](server/src/creation/generation.rs)
  - [x] Generationen mit `generations show` auflisten.
  - [ ] **Beim Start die ID anzeigen.** `generate` liest die ID aus der 202-Antwort und meldet etwa „Generation 42 gestartet“. [CLI-Request](cli/src/server/requests.rs)
  - [ ] **`generations status <ID>` ergänzen.** Das CLI zeigt den Status eines einzelnen Laufs. Eine unbekannte ID ergibt eine Meldung auf stderr und Exitcode 1.
  - [ ] **`generations wait <ID>` für Skripte anbieten.** Solange der Lauf `Started` ist, fragt das CLI erneut ab. Bei `Finished` oder `Unchanged` endet es erfolgreich, bei `Failed` mit einem Fehlercode.
  - [ ] **Den fehlgeschlagenen Schritt speichern.** Auch nach einem Serverneustart soll `generations status` anzeigen können, ob beispielsweise der Flake-Check oder das Öffnen des PR fehlgeschlagen ist.

## Phase 2: Web - Config Modifikation Interface

- [x] **Frontend und Navigation**
  - [x] Preact-Konsole in den Axum-Server einbetten.
  - [x] Tab-Navigation (Dashboard, Hosts, Profiles, Modules, Templates).
  - [x] Pakete und Rohdateien über eigene Inventarseiten öffnen.
- [ ] **Host Management UI**
  - [x] Tabelle zur Anzeige aller Hosts.
  - [x] "Add Host" Modal/Formular (Eingabefelder für Hostname, IP, Systemarchitektur).
  - [x] Toggle für `remote_deploy` (Local vs Remote).
  - [ ] Multi-Select Dropdowns, um Profiles und Modules mit einem Host zu verknüpfen (API: `host_add_profile`, `host_add_option`).
- [x] **Profile, Module & Template Management UI**
  - [x] Formulare zum Erstellen von Profilen (Name, Pfad).
  - [x] Hosts, Module, Profile, Templates und Paket-Follows in CodeMirror mit Nix-Highlighting und Vim-Modus bearbeiten.
  - [x] Entwürfe und Undo-Verlauf je Feld behalten, mit `:w` oder Strg+S speichern und Hash-Konflikte anzeigen.
- [ ] **Raw Files Management UI**
  - [ ] Drag & Drop Feld für Datei-Uploads (z.B. `.age` Secrets).
  - [x] Dateien als Byte-Array per JSON hochladen.

## Phase 3: Config Ansicht Interface (Read-Only)

- [ ] **Nix File Viewer**
  - [ ] Baumstruktur (Tree View) der generierten Dateien anzeigen (ähnlich einem IDE-Explorer).
  - [ ] Syntax-Highlighting für Nix im Browser.
  - [ ] Anzeige von Raw-Textdateien (Python-Skripte etc.), Ausblenden von Binärdaten (Hex-Dump oder Warnung "Binary File").
- [ ] **Diff View**
  - [ ] Visualisierung der Änderungen (Was wird hinzugefügt/gelöscht), bevor der Build gestartet wird.

## Phase 4: Config Rebuild Ansicht & Git Automatisierung

- [x] **Der "Generate Config" Workflow**
  - [x] `generate_config` Endpunkt im Backend (schreibt VFS auf Festplatte).
  - [x] Schreiben der Raw-Files (Binärdaten 1:1 auf die Disk dumpen).
  - [x] Generierung im Dashboard starten und die Generation-ID anzeigen.
- [x] **Git & Versionskontrolle**
  - [x] Den PR-Ablauf auf GitHub praktisch prüfen und die [API-Tests für Forgejo und GitLab](core/tests/git_providers.rs) ausführen.
  - [x] Pro Generation vom aktuellen Remote-Hauptbranch abzweigen, die generierten Dateien übernehmen und Änderungen stagen.
  - [x] Bei leerem Diff den Status `Unchanged` speichern. Bei Änderungen nach dem optionalen Flake-Check committen, den Generation-Branch pushen und einen Pull- oder Merge-Request öffnen.
- [ ] **Nix Flake Check & Rollback**
  - [x] Bei aktiviertem Check die generierte Flake vor dem Commit prüfen. Bei einem Fehler den Lauf als `Failed` speichern.
  - [x] Nach einem fehlgeschlagenen Check den Checkout aus HEAD wiederherstellen und [den nächsten Lauf testen](core/tests/git_workflow.rs).
  - [ ] Die Ursache des fehlgeschlagenen Checks über SSE sichtbar machen.

- [ ] **Vorlagen und Paketquellen**
  - [x] Die Gerüste für `colmena-hosts.nix` und `hosts.nix` aus Vorlagen laden. [Generierung](core/src/generate.rs)
  - [ ] Die einzelnen Host-Einträge aus den Rust-Strings in Vorlagen verschieben. Namen, System, Modulimporte und Deployment-Einstellungen für bestehende lokale und entfernte Hosts testen.
  - [x] Flake-Inputs mit URL, Flake-Flag und Follows in SQLite speichern und in `flake.nix` einsetzen.
  - [ ] **Paketquellen in SQLite beschreiben.** Bei einem Paketimport möchte ich den Namen im Flake, etwa `pkgs-unstable`, den zugehörigen Input und Optionen wie `allowUnfree` hinterlegen. Die Vorlagen sollen daraus die Paketimporte und `specialArgs` erzeugen. Die bestehenden `hosts.imports` beschreiben weiterhin die Nix-Module des einzelnen Hosts.
  - [ ] **Ausnahmen für unsichere Pakete pro Paketquelle speichern.** Die heute im Rust-Code fest eingetragenen Paketnamen samt Version sollen aus der Datenbank in `permittedInsecurePackages` gelangen. Als Test bekommt eine von zwei Paketquellen eine Ausnahme. Im generierten Nix darf sie ausschließlich bei dieser Quelle stehen.

- [ ] **Git und Fehlerdiagnose**
  - [ ] **Forgejo und GitLab praktisch erproben.** Pro Anbieter aus einer Generation einen Vorschlag im Testrepo öffnen und Zielbranch sowie Diff prüfen.
  - [ ] **Fehler und Logging an einem Ablauf vereinheitlichen.** Beim Erstellen eines PR anfangen: Der Core gibt den konkreten Anbieterfehler zurück, der Hintergrundjob protokolliert einmal die Ursache mit Generation-ID und speichert den Status. Danach das Muster auf weitere Schritte übertragen. [Fehlertypen](core/src/result.rs)
  - [ ] Manuelle Änderungen aus dem Hauptbranch in die Datenbank übernehmen. Bis dahin den PR-Diff vor dem Merge prüfen.

## Phase 5: Remote Deployment Status & Installation

- [ ] **Deployment Backend**
  - [x] Colmena-Integration / `nixos-rebuild` Remote Ausführung.
  - [ ] Streaming der Build-Logs (stdout/stderr) über das bestehende SSE (`event_stream`) in die Console-Komponente des Web-Dashboards.
- [ ] **Rebuild Status UI**
  - [ ] Live-Fortschrittsbalken pro Host während des Deployments.
  - [ ] Matrix-Multiplikation-Screensaver / "Xanterella" Hacker-Text-Animation (während lange Builds laufen).
  - [ ] Erfolgs-/Fehler-Indikatoren (Grüner Haken / Rotes Kreuz) pro Node am Ende des Deployments.

## Phase 6: Caching & Attic Nix Binary Cache

- [ ] **Attic Integration**
  - [ ] Automatischer Push der gebauten Derivations in deinen Attic-Server nach erfolgreichem Build.
  - [ ] Generierung der `nix.settings.substituters` und `nix.settings.trusted-public-keys` für alle Hosts in der `hosts.nix`, um den Attic Cache zu nutzen.
- [ ] **Caching UI**
  - [ ] Anzeige der Cache-Hit-Rate im Dashboard.
  - [ ] Button zum manuellen Clearen/Verwalten des Binary Caches.

## Phase 7: Homelabbing Services & Uptime Monitor

- [ ] **Uptime Monitor / Heartbeat**
  - [ ] Ping-Handler für den späteren Uptime-Monitor einbinden.
  - [ ] SSH-Erreichbarkeit pro Host prüfen.
  - [ ] CRON-Job / Hintergrund-Task im Backend, der alle x Minuten alle Hosts aus der Datenbank anpingt.
  - [ ] Dashboard-Integration: Status-Ampel (Grün/Gelb/Rot) für jeden Host basierend auf der letzten Heartbeat-Antwort.
- [ ] **Direkte Config Integration**
  - [ ] Auslesen spezifischer Services (z.B. läuft ein Webserver, Docker, etc.) aus der generierten Config und Anzeige im Dashboard als "Active Services".

## Phase 8: Daemon & Auto-Init (Sidequests / Future)

- [ ] **Init Setup**
  - [ ] Automatisches Befüllen der `xanterella.db` bei initialem Start aus einer leeren Umgebung.
  - [ ] Injektion der Base-Configs (WLAN, Tailscale) via API.
- [ ] **USB Daemon**
  - [ ] Hintergrundprozess, der einen eingesteckten USB-Stick erkennt.
  - [ ] Automatisches Flashen einer NixOS-ISO mit vorab injiziertem Tailscale-Key zur Remote-Installation (Zero-Click Provisioning).
- [ ] **CI/CD Testing**
  - [ ] Ephemeral Integration Testing (Starten der generierten Config in einer temporären QEMU-VM über GitHub Actions, bevor es aufs Homelab deployed wird).

## Persönliche Lernziele

- [ ] Traits, Generics und Ownership anhand der [Rust-Lernroadmap](Roadmap.md) vertiefen.
- [ ] React lernen und am Dashboard ausprobieren.
