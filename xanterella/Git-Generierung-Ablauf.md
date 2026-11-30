# Xanterella · Vom Generate-Aufruf zum Git-Vorschlag

**Entwurf für die Implementierung.** Ein Lauf erhält eine SQLite-ID, startet auf dem zuletzt geholten Stand des konfigurierten Hauptbranches und darf genau seinen Vorschlagsbranch veröffentlichen. Die Diagramme verwenden drei Variablen: `MAIN` ist der konfigurierte Hauptbranch, `BASE` dessen Commit-ID nach dem Fetch und `BR` der Branchname `xanterella/generation-<id>`. In Rust bekommt jedes Git-Argument einen eigenen Eintrag in `Command::args`.

Die Abschnitte A bis D gehören zu einem Ablauf. In Obsidian zeigt die Leseansicht die Diagramme. In Neovim kannst du die Befehlsübersicht am Ende neben [generate.rs](server/src/generate.rs) öffnen.

## A · Anfrage, Nummer und Arbeitsrepo

```mermaid
flowchart TD
    A0([Generate angefordert]) --> A1{Exklusive Sperre für das Zielverzeichnis erhalten?}
    A1 -->|Nein| A2([409 · Lauf bereits aktiv])
    A1 -->|Ja| A3["SQLite: Lauf mit status=running anlegen, ID zurückgeben"]
    A3 -->|DB-Fehler| A4([Sperre freigeben · API-Fehler])
    A3 -->|OK| A5["Worker übernimmt Sperre · API antwortet 202 mit ID"]
    A5 --> A6{Zielverzeichnis?}
    A6 -->|Fehlt oder ist leer| A7["git clone REPO DIR"]
    A6 -->|Vorhandenes Arbeitsrepo| A8["Repo-Wurzel und origin prüfen"]
    A6 -->|Enthält fremde Dateien| AF["failed · Inhalt erhalten"]
    A7 -->|OK| A8
    A7 -->|Fehler| AF
    A8 -->|Falsches Repo oder falscher Pfad| AF
    A8 -->|OK| A9["git status --porcelain=v1 --untracked-files=all --ignored"]
    A9 -->|Exitcode ungleich 0| AF
    A9 -->|Ausgabe enthält Einträge| AF
    A9 -->|Exitcode 0 und Ausgabe leer| A10([Weiter zu B])
```

Die SQLite-ID ersetzt die feste `32`. Minimaler Start: `INSERT INTO generations (status) VALUES ('running') RETURNING id`, mit `id INTEGER PRIMARY KEY` und einem Standardwert für `created_at`. Behalte auch fehlgeschlagene und unveränderte Läufe als Historie. Für die Wiederaufnahme in D sind zusätzlich `base_sha`, `proposal_sha` und die zuletzt erreichte Phase hilfreich.

Die Sperre gilt für den **gesamten Worker** bis zur letzten DB-Aktualisierung. Bei einer Serverinstanz genügt eine gemeinsam genutzte Sperre im App-State. Teilen sich mehrere Prozesse denselben Checkout, brauchen sie dieselbe prozessübergreifende Sperre. Prüfe die Repo-Wurzel mit `git rev-parse --show-toplevel` und das Remote mit `git remote get-url origin`. Ein Unterordner eines anderen Repos darf den Test nicht bestehen.

## B · Basis festlegen und Dateien vorbereiten

```mermaid
flowchart TD
    B0([Arbeitsrepo sauber und gesperrt]) --> B1["git fetch --prune origin"]
    B1 -->|Netzwerk oder Authentifizierung fehlgeschlagen| BF["failed · Phase und Fehler speichern"]
    B1 -->|OK| B2["Commit von origin/MAIN auflösen und als BASE speichern"]
    B2 -->|Branch fehlt oder DB-Fehler| BF
    B2 -->|OK| B3["git switch --no-track -c BR BASE"]
    B3 -->|Lokaler Name existiert oder Checkout scheitert| BF
    B3 -->|OK| B4["Hosts, Profile, Module, Templates und Raw-Daten aus SQLite lesen"]
    B4 -->|DB-Fehler| BF
    B4 -->|OK| B5["Nix-Baum im Speicher erzeugen und alle Ausgabepfade prüfen"]
    B5 -->|Ungültige Daten, Pfad oder Kollision| BF
    B5 -->|OK| B6["Generierten Baum und Raw-Dateien in leeres temporäres Verzeichnis schreiben"]
    B6 -->|Schreibfehler| BF
    B6 -->|OK| B7["Sauberen Checkout erneut prüfen und vorbereiteten Inhalt übernehmen"]
    B7 -->|Lokale Änderungen oder Kopierfehler| BF
    B7 -->|OK| B8([Weiter zu C])
```

**Wann wird aufgeräumt?** Erst bei B7, wenn die Ausgabe vollständig vorbereitet ist. Ein fehlgeschlagener Statuscheck beendet den Lauf. Beim Ersetzen bleibt `.git` erhalten. Ausgabepfade müssen innerhalb des Zielbaums bleiben und dürfen weder Git-Metadaten noch ein Ziel über einen Symlink überschreiben. Ein Fehler mitten in B7 kann einen teilweise geschriebenen Checkout hinterlassen; D beschreibt den Wiederanlauf.

Dieser Entwurf behandelt den generierten Baum als vollständigen Sollzustand. Eine manuelle Änderung in `main`, die in SQLite fehlt, kann deshalb im Vorschlag als Rücknahme oder Löschung erscheinen. `BASE` macht nachvollziehbar, gegen welchen Stand dieser Vorschlag entstanden ist.

## C · Diff, Flake-Check, Commit und Veröffentlichung

```mermaid
flowchart TD
    C0([Dateien geschrieben]) --> C1["git add -A"]
    C1 -->|Fehler| CF["failed · Phase und Fehler speichern"]
    C1 -->|OK| C2{"git diff --cached --quiet"}
    C2 -->|Code 0| CU["unchanged · kein Commit oder Push"]
    C2 -->|Code 1| C3["git diff --cached anzeigen"]
    C2 -->|Anderer Code oder Signal| CF
    C3 -->|Fehler| CF
    C3 -->|OK| C4["nix flake check --impure --no-write-lock-file"]
    C4 -->|Fehler| CF
    C4 -->|OK| C5["git commit -m Nachricht"]
    C5 -->|Identität fehlt, Hook oder anderer Fehler| CF
    C5 -->|OK| C6["git rev-parse HEAD · proposal_sha und Phase pushing speichern"]
    C6 -->|Fehler| CF
    C6 -->|OK| C7["Vorschlagsbranch nach origin pushen"]
    C7 -->|Bestätigt| CP["pushed · Branch und Commit melden"]
    C7 -->|Abgelehnt oder Antwort verloren| CR([Remote prüfen · weiter zu D])
    CU --> CE([Status speichern, Event senden, Sperre freigeben])
    CF --> CE
    CP --> CE
```

Nach `pushed` kann der Nutzer einen Pull Request von `BR` nach `MAIN` öffnen. Ändert sich `main` nach dem Fetch, bleibt der Vorschlag auf seiner gespeicherten Basis. Für einen aktualisierten Vorschlag startet ein neuer Lauf mit neuer ID. Ob ein PR gemergt wird, entscheidet der Nutzer.

## D · Wiederholung, Absturz und ungewisser Push

```mermaid
flowchart TD
    D0([Worker abgebrochen oder Push-Ergebnis unklar]) --> D1{Sperre für dieses Repo frei und übernommen?}
    D1 -->|Nein| DW([Aktiven Worker weiterarbeiten lassen])
    D1 -->|Ja| D2{Phase pushing und proposal_sha gespeichert?}
    D2 -->|Nein| DI["interrupted · lokalen Zustand zur Diagnose erhalten"]
    D2 -->|Ja| D3["git ls-remote --exit-code --heads origin refs/heads/BR"]
    D3 -->|Code 0, SHA entspricht proposal_sha| DP["pushed · DB-Status nachtragen"]
    D3 -->|Code 0, andere SHA| DF["failed · Namenskollision oder fremder Commit"]
    D3 -->|Code 2, Branch fehlt| DR{Lokaler Commit noch verfügbar?}
    D3 -->|Netzwerkfehler| DX["push_unknown · später erneut abfragen"]
    DR -->|Ja| DT["Denselben gespeicherten Commit als neuen Remote-Branch pushen"]
    DR -->|Nein| DI
    DT -->|Bestätigt| DP
    DT -->|Unklar| DX
```

Ein Push kann auf dem Server erfolgreich sein, obwohl die Antwort verloren geht. Vergleiche deshalb die **Commit-ID**, bevor du erneut pushst. Auch wenn nach einem bestätigten Push das Speichern in SQLite scheitert, kann D den Zustand anhand des vorher gespeicherten `proposal_sha` rekonstruieren. Bei einem abgebrochenen Schreibvorgang zeigt `git status --short`, was im lokalen Arbeitsverzeichnis übrig ist. Einen neuen Lauf erst nach Klärung dieses Zustands beginnen.

## Befehlsübersicht für die Implementierung

Alle Git-Befehle außer `clone` laufen mit dem Checkout als Arbeitsverzeichnis. Die Shell-Variablen illustrieren hier die einzelnen Argumente.

| Phase | Befehl | Auswertung |
| --- | --- | --- |
| Einrichtung | `git clone "$REPO" "$DIR"` | Nur für ein neues oder leeres Ziel. |
| Commit-Autor | `git config --local user.name "Xanterella"` und `git config --local user.email "$EMAIL"` | Einmalig im Arbeitsrepo, falls der Dienst keinen Autor konfiguriert hat. |
| Arbeitsbaum | `git status --porcelain=v1 --untracked-files=all --ignored` | Exitcode 0 **und** leere Ausgabe. Auch ignorierte lokale Dateien werden beim Aufräumen berücksichtigt. |
| Remote | `git fetch --prune origin` | Bei Fehler vor dem Branchwechsel stoppen. |
| Basis | `git rev-parse --verify "refs/remotes/origin/$MAIN^{commit}"` | SHA aus stdout übernehmen. |
| Branch | `git switch --no-track -c "$BR" "$BASE"` | Erzeugt einen neuen Branch auf genau diesem Commit. |
| Staging | `git add -A` | Erfasst auch Löschungen. |
| Entscheidung | `git diff --cached --quiet` | 0 → fertig, 1 → prüfen, sonst → Fehler. |
| Vorschau | `git diff --cached` | Zeigt die vorgemerkten Änderungen gegenüber der Basis. |
| Prüfung | `nix flake check --impure --no-write-lock-file` | Im erzeugten Checkout ausführen. |
| Commit | `git commit -m "Xanterella: Generierung $ID"` | Nur nach bestandenem Check. |
| Identität des Vorschlags | `git rev-parse HEAD` | SHA vor dem Push als `PROPOSAL` speichern. |
| Push | `git push --force-with-lease="refs/heads/$BR:" origin "$PROPOSAL:refs/heads/$BR"` | Der leere Erwartungswert hinter dem Doppelpunkt verlangt, dass der Remote-Branch noch fehlt. Damit kann ein gleichnamiger vorhandener Branch auch bei einer möglichen Fast-Forward-Aktualisierung nicht überschrieben werden. |
| Push überprüfen | `git ls-remote --exit-code --heads origin "refs/heads/$BR"` | 0 → SHA vergleichen, 2 → kein Treffer, sonst → Abfrage fehlgeschlagen. |
