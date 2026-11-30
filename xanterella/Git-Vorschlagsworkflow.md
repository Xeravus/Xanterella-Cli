# Git-Ablauf für Xanterella-Vorschläge

## Einmal pro Arbeitsverzeichnis

Der Dienstbenutzer führt diese Befehle aus. Die E-Mail-Adresse ist ein Beispiel.

| Nr. | Befehl | Zweck |
| --- | --- | --- |
| 1 | `git clone <repo-url> <arbeitsverzeichnis>` | Eigenes Arbeitsrepo mit Remote `origin` anlegen. |
| 2 | `cd <arbeitsverzeichnis>` | In Rust für Git und Nix jeweils `Command::current_dir` setzen. |
| 3 | `git config --local user.name "Xanterella"` | Commit-Autor für dieses Repo setzen. |
| 4 | `git config --local user.email "xanterella@example.org"` | E-Mail des Commit-Autors setzen. |

## Pro Vorschlag

Alle Schritte laufen im Arbeitsrepo. Ersetze `42` durch eine neue Vorschlagsnummer und `main` durch den konfigurierten Hauptbranch.

| Nr. | Befehl oder Aktion | Weiter, wenn … |
| --- | --- | --- |
| 1 | `git status --porcelain` | Befehl erfolgreich und Ausgabe leer. Bei lokalen Änderungen stoppen. |
| 2 | `git fetch origin` | Der aktuelle Stand des Remotes wurde geholt. |
| 3 | `git switch -c xanterella/vorschlag-42 origin/main` | Der neue Branch wurde auf dem Stand von `origin/main` erstellt. |
| 4 | Xanterella generiert die Dateien aus SQLite. | Alle Dateien wurden erfolgreich geschrieben. |
| 5 | `git add -A` | Neue, geänderte und gelöschte Dateien sind vorgemerkt. |
| 6 | `git diff --cached --quiet` | Exitcode **1** bedeutet Änderungen. Bei **0** erfolgreich beenden, sonst Fehler melden. |
| 7 | `git diff --cached` | Der vorgemerkte Diff wurde zur Ansicht ausgegeben. |
| 8 | `nix flake check --impure` | Die Prüfung war erfolgreich. Bei Fehler vor dem Commit stoppen. |
| 9 | `git commit -m "Xanterella: Konfigurationsvorschlag 42"` | Der geprüfte Stand wurde lokal committet. |
| 10 | `git push -u origin xanterella/vorschlag-42` | Der Vorschlagsbranch liegt auf dem Remote. |

Anschließend kannst du einen Pull Request vom Vorschlagsbranch nach `main` öffnen. Enthält SQLite ältere Werte als `main`, ist die vorgeschlagene Rücknahme deiner manuellen Änderungen im Diff sichtbar.
