# Xanterella-Weboberfläche

Der Rust-Server liefert die Oberfläche unter `/` aus. Die gebaute Seite liegt in `server/website/index.html` und wird beim Kompilieren in die Server-Binärdatei eingebettet. Für den normalen Serverstart genügt im Cargo-Workspace:

```sh
cargo run -p xanterella-server
```

Die Standardadresse ist `http://127.0.0.1:3000`. Bei abweichender Konfiguration gilt der Port aus der Serverkonfiguration.

## Am Frontend arbeiten

Im Verzeichnis `website/console` mit Node.js 24 und npm:

```sh
npm ci
npm run dev
```

Vite leitet API-Aufrufe und den Ereignisstrom an den laufenden Rust-Server weiter. Mit `XANTERELLA_API=http://127.0.0.1:3001 npm run dev` lässt sich ein anderes Ziel setzen.

`npm run build` prüft die TypeScript-Typen und schreibt die Seite einschließlich Styles und JavaScript nach `server/website/index.html`. Anschließend den Rust-Server neu bauen und starten.
