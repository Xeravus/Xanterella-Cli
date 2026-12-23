import { defineConfig } from "vite";

const endpoints =
  "hosts|profiles|modules|templates|packages|raw|health|stream|ping|config|deploy|generate|extract|clear|wipe";
export default defineConfig({
  esbuild: { jsxImportSource: "preact", jsx: "automatic" },
  server: {
    proxy: {
      [`^/(${endpoints})(/|$)`]:
        process.env.XANTERELLA_API || "http://127.0.0.1:3000",
    },
  },
  build: { modulePreload: false, assetsInlineLimit: 100000 },
});
