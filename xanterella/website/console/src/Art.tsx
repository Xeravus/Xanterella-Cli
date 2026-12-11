const paths: Record<string, string> = {
  overview: "M3 3h7v7H3z M14 3h7v7h-7z M3 14h7v7H3z M14 14h7v7h-7z",
  server: "M3 4h18v6H3z M3 14h18v6H3z M6 7h1 M6 17h1",
  layers: "m12 3 10 5-10 5L2 8z M2 12l10 5 10-5 M2 16l10 5 10-5",
  cube: "m12 2 9 5v10l-9 5-9-5V7z M3 7l9 5 9-5 M12 12v10",
  layout: "M3 3h18v18H3z M3 9h18 M9 9v12",
  file: "M5 2h9l5 5v15H5z M14 2v6h5 M8 13h8 M8 17h6",
  workflows:
    "M7 3v12c0 3 2 4 5 4h5 M7 9h5c4 0 5-1 5-5 M5 2h4v4H5z M15 2h4v4h-4z M16 17h4v4h-4z",
  events: "M2 12h5l3-8 4 16 3-8h5",
  refresh:
    "M20 10a8 8 0 0 0-14-4L3 9 M3 4v5h5 M4 14a8 8 0 0 0 14 4l3-3 M21 20v-5h-5",
  plus: "M12 5v14 M5 12h14",
  flask: "M9 2h6 M10 2v7L4 19q-1 2 2 2h12q3 0 2-2L14 9V2 M7 15h10",
  menu: "M3 6h18 M3 12h18 M3 18h18",
  terminal: "M3 4h18v16H3z M6 8l3 3-3 3 M12 15h4",
  close: "M5 5l14 14 M19 5 5 19",
  search: "M16 16l5 5 M18 10a8 8 0 1 1-16 0 8 8 0 0 1 16 0",
  clock: "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0 M12 6v6l4 2",
};
export function Icon({ name, size = 18 }: { name: string; size?: number }) {
  return (
    <svg
      aria-hidden="true"
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.6"
      stroke-linecap="round"
      stroke-linejoin="round"
    >
      <path d={paths[name]} />
    </svg>
  );
}
export function Mark() {
  return (
    <svg viewBox="0 0 40 40" width="38" height="38" aria-hidden="true">
      <rect width="40" height="40" rx="10" fill="#19221e" />
      <g stroke="#c3f86c" stroke-width="1.6" fill="none">
        {[0, 60, 120].map((a) => (
          <ellipse
            cx="20"
            cy="20"
            rx="14"
            ry="5.6"
            transform={`rotate(${a} 20 20)`}
          />
        ))}
      </g>
      <circle cx="20" cy="20" r="2.4" fill="#cdfa83" />
    </svg>
  );
}
export function Atom() {
  return (
    <svg
      class="atom"
      viewBox="0 0 480 235"
      role="img"
      aria-label="Stilisiertes Xenon-Atom mit umlaufenden Elektronen"
    >
      <defs>
        <radialGradient id="ball" cx=".28" cy=".2" r=".83">
          <stop stop-color="#f6ffd4" />
          <stop offset=".23" stop-color="#e0ffa8" />
          <stop offset=".52" stop-color="#a8e657" />
          <stop offset=".8" stop-color="#6da52e" />
          <stop offset="1" stop-color="#355723" />
        </radialGradient>
        <radialGradient id="silver" cx=".28" cy=".22" r=".84">
          <stop stop-color="#fff" />
          <stop offset=".4" stop-color="#d7e0cf" />
          <stop offset="1" stop-color="#556450" />
        </radialGradient>
        <pattern id="grid" width="20" height="20" patternUnits="userSpaceOnUse">
          <circle cx="1" cy="1" r=".8" fill="#76896c" opacity=".55" />
        </pattern>
      </defs>
      <rect width="480" height="235" fill="url(#grid)" />
      <g transform="translate(224 118)">
        {[-48, 8, 62].map((a, i) => (
          <g transform={`rotate(${a})`}>
            <ellipse
              rx={132 - i * 4}
              ry={41 + i * 2}
              fill="none"
              stroke={i === 1 ? "#8aab79" : "#b8d499"}
              stroke-width="1.25"
            />
            <g
              class="electron"
              style={{
                offsetPath: `ellipse(${132 - i * 4}px ${41 + i * 2}px at 0px 0px)`,
                animationDelay: `-${i * 4 + 1}s`,
              }}
            >
              <circle r={i === 1 ? 8 : 6} fill="url(#ball)" />
            </g>
          </g>
        ))}
        {[
          [-10, -16, 16, 1],
          [9, -19, 14, 0],
          [24, -9, 12, 1],
          [-25, -2, 13, 0],
          [3, -3, 19, 1],
          [18, 10, 16, 0],
          [-13, 14, 17, 1],
          [1, 21, 12, 0],
          [-2, 3, 17, 0],
        ].map(([x, y, r, s]) => (
          <circle
            cx={x}
            cy={y}
            r={r}
            fill={s ? "url(#silver)" : "url(#ball)"}
          />
        ))}
      </g>
      <path d="M253 109l27-36h69" stroke="#799567" fill="none" />
      <circle cx="254" cy="108" r="2.5" fill="#bded84" />
      <g transform="translate(350 39)" fill="#b9d1a8" font-family="monospace">
        <rect width="48" height="57" rx="3" stroke="#6b8758" fill="#1e3023" />
        <text x="6" y="12" font-size="9">
          54
        </text>
        <text x="7" y="36" font-size="23">
          Xe
        </text>
        <text x="7" y="50" font-size="9">
          Xenon
        </text>
      </g>
    </svg>
  );
}
