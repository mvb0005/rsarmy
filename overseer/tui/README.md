# overseer/tui: status and showcase pane

A ratatui TUI built to sit in a terminal pane next to the main Claude Code session.
Run it with `scripts/tui`, which builds the binary on first use. Use `scripts/tui --dump 100x40` to print
a single frame as plain text, which is how Claude can check what is on screen.

**Server panel** (read-only probes on background threads; an absent source shows as a normal state):
- minikube `rsarmy` and the MTG `minikube` profile (`minikube profile list`, every 20s), plus a red warning
  if kubectl's current context has been left on `rsarmy`.
- Pods in ns `rsarmy` (`kubectl --context rsarmy`, only while the cluster is up).
- TCP probes: web 8888, game 43594, mgmt 8898, bridge 8899, and Tailscale `100.123.76.47:8888`.
- Prometheus scrape of each world. The default target is `local http://127.0.0.1:8898/prometheus`. To
  override it, add lines of `name url` to `.tui/targets`, or set `RSARMY_TUI_TARGETS=w10=http://…,w11=http://…`.
  Tick ms and players/NPCs come from `lostcity_*`, which **the engine only exports when
  `NODE_PRODUCTION=true`** (`World.ts`). Otherwise the panel shows Node event-loop lag, CPU, RSS and heap.
- Each sub-repo's branch and SHA, compared with `pins.lock`, plus a dirty-file count.

**Showcase** (for Claude to show what it built): use `scripts/show`, which needs no compile and writes files atomically.
```sh
scripts/show card <slug> [file.md]     # markdown from a file or stdin; a leading "# Title" becomes the title
scripts/show say "msg" [info|ok|warn|err|new]   # one-line ticker
scripts/show focus <slug> | rm <slug> | ls | clear
```
Cards live in `.tui/showcase/*.md` (gitignored). Rewriting a card's file updates it in place.
With follow mode on (`f`), the newest card is shown automatically.

Supported markdown:
- `#`/`##`/`###` headings, `-` bullets, `>` quotes, `---` rules, and `| tables |`.
- Inline `**bold**` and `` `code` ``.
- Badges: `[ok] [warn] [fail] [info] [new] [wip]`.
- Special fences:
  - ` ```bar ` takes lines of `label value [unit]` and draws a horizontal bar chart.
  - ` ```spark ` takes lines of `label: n n n…` and draws a sparkline.
  - ` ```diff ` colours lines by their leading `+`/`-`.
  - Any other fence renders as a code block.

Keys: `←/→` or `h/l` switch cards, `j/k`/PgUp/PgDn scroll, `f` toggles follow, `z` zooms the showcase, `q` quits.
When the terminal is at least 140 columns wide, the panels sit side by side.
