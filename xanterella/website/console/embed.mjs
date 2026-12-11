// Axum embeds this self-contained build into the server binary.
import { readFile, writeFile } from "node:fs/promises";
let html = await readFile("dist/index.html", "utf8");
for (const match of [
  ...html.matchAll(/<script[^>]+src="([^"]+)"[^>]*><\/script>/g),
]) {
  const script = await readFile("dist" + match[1], "utf8");
  html = html.replace(
    match[0],
    () =>
      '<script type="module">' +
      script.replaceAll("</script", "<\\/script") +
      "</script>",
  );
}
for (const match of [
  ...html.matchAll(/<link[^>]+rel="stylesheet"[^>]+href="([^"]+)"[^>]*>/g),
]) {
  const css = await readFile("dist" + match[1], "utf8");
  html = html.replace(match[0], () => "<style>" + css + "</style>");
}
await writeFile("../../server/website/index.html", html);
