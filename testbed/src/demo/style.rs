//! The demo screens' stylesheet. Light and dark follow `appearance.dark()`
//! through the `.light` / `.dark` class, not the WebView's media query.
//! Where `dark()` answers `None` (the system did not say), `.system` follows
//! the media query instead.

pub const STYLE: &str = r#"
.demo.light, .demo.system {
  color-scheme: light;
  --bg: #f6f7f9; --surface: #ffffff; --fg: #13151a; --muted: #5f6672;
  --line: #e4e7ec; --accent: #e5484d; --accent-fg: #ffffff;
  --ok: #127a43; --err: #b3261e; --tile: #fde8e8;
}
.demo.dark {
  color-scheme: dark;
  --bg: #0f1115; --surface: #181b21; --fg: #eceef1; --muted: #9aa1ad;
  --line: #262a32; --accent: #ff6369; --accent-fg: #160607;
  --ok: #6fdc9b; --err: #ff9d95; --tile: #3a1a1c;
}

@media (prefers-color-scheme: dark) {
  .demo.system {
    color-scheme: dark;
    --bg: #0f1115; --surface: #181b21; --fg: #eceef1; --muted: #9aa1ad;
    --line: #262a32; --accent: #ff6369; --accent-fg: #160607;
    --ok: #6fdc9b; --err: #ff9d95; --tile: #3a1a1c;
  }
}

* { box-sizing: border-box; -webkit-tap-highlight-color: transparent; }
html, body { margin: 0; }
.demo {
  min-height: 100vh; background: var(--bg); color: var(--fg);
  font: 16px/1.45 system-ui, -apple-system, "Segoe UI", sans-serif;
  padding-top: var(--g3-safe-area-top, env(safe-area-inset-top, 0px));
  padding-bottom: var(--g3-safe-area-bottom, env(safe-area-inset-bottom, 0px));
  overflow-x: hidden;
}
.screen { padding: 0 18px 32px; }
.slide { animation: in-right .28s cubic-bezier(.2,.8,.2,1); }
.slide-back { animation: in-left .28s cubic-bezier(.2,.8,.2,1); }
@keyframes in-right { from { transform: translateX(36px); opacity: 0; } }
@keyframes in-left { from { transform: translateX(-36px); opacity: 0; } }

.home-head { padding: 18px 4px 14px; }
.eyebrow { font-size: 12.5px; font-weight: 650; letter-spacing: .09em;
           text-transform: uppercase; color: var(--accent); }
h1 { margin: 6px 0 0; font-size: 30px; letter-spacing: -.02em; }
.lede { margin: 6px 0 0; color: var(--muted); }

.list { list-style: none; margin: 0; padding: 0; background: var(--surface);
        border: 1px solid var(--line); border-radius: 18px; overflow: hidden; }
.list li { display: flex; align-items: center; gap: 14px; padding: 10px 14px;
           border-bottom: 1px solid var(--line); }
.list li:last-child { border-bottom: 0; }
.list li:active { background: var(--bg); }
.tile { flex: 0 0 auto; width: 38px; height: 38px; border-radius: 11px;
        display: grid; place-items: center; font-weight: 750;
        background: var(--tile); color: var(--accent); }
.row-text { flex: 1; display: flex; flex-direction: column; min-width: 0; }
.row-title { font-weight: 620; }
.row-sub { font-size: 13.5px; color: var(--muted); }
.chev { color: var(--muted); font-size: 24px; line-height: 1; }

.bar { display: flex; align-items: center; gap: 8px; padding: 16px 0 12px; }
.back { flex: 0 0 auto; width: 40px; height: 40px; border-radius: 12px;
        border: 1px solid var(--line); background: var(--surface); color: var(--fg);
        font-size: 26px; line-height: 1; padding: 0 0 3px; }
h2 { margin: 0; font-size: 22px; letter-spacing: -.01em; }
.bar-sub { margin: 1px 0 0; font-size: 13.5px; color: var(--muted); }

.body { display: flex; flex-direction: column; gap: 14px; }

.code { margin: 0; padding: 14px 15px; border-radius: 14px; background: #12141a;
        color: #d6dae2; font: 11.5px/1.6 ui-monospace, "JetBrains Mono", Menlo, monospace;
        overflow-x: auto; border: 1px solid #22262e; }
.code .line { white-space: pre; min-height: 1.6em; }
.code .k { color: #ff7b72; }
.code .s { color: #a5d6ff; }
.code .c { color: #7d8590; font-style: italic; }
.code .f { color: #d2a8ff; }
.code .t { color: #ffa657; }

.actions { display: flex; flex-wrap: wrap; gap: 10px; }
.actions button { flex: 1 1 auto; min-height: 52px; padding: 0 18px;
                  border-radius: 14px; font: inherit; font-weight: 650; }
.primary { background: var(--accent); color: var(--accent-fg); border: 0; }
.secondary { background: var(--surface); color: var(--fg); border: 1px solid var(--line); }
.actions button:active { transform: scale(.98); }

.outcome { background: var(--surface); border: 1px solid var(--line);
           border-radius: 14px; padding: 12px 14px; }
.outcome-label { font: 600 12px/1.4 ui-monospace, Menlo, monospace;
                 color: var(--muted); }
.outcome-value { margin-top: 4px; font: 13.5px/1.5 ui-monospace, Menlo, monospace;
                 word-break: break-word; animation: pop .25s ease-out; }
.outcome-value.ok { color: var(--ok); }
.outcome-value.err { color: var(--err); }
.outcome-value.idle { color: var(--muted); }
@keyframes pop { from { opacity: 0; transform: translateY(4px); } }

.note { margin: 0; font-size: 13.5px; color: var(--muted); }
.credit { margin: -6px 0 0; font-size: 12px; color: var(--muted); }

.player { width: 100%; aspect-ratio: 16 / 9; border-radius: 14px; background: #000;
          display: block; object-fit: cover; }
.camera { display: none; }
.camera.on { display: block; }
.camera .player { aspect-ratio: 4 / 3; }

.stack { position: relative; height: 150px; margin: 4px 6px; }
.stack-card { position: absolute; inset: 0; border-radius: 16px;
              background: var(--surface); border: 1px solid var(--line);
              display: grid; place-items: center; font-weight: 650; color: var(--muted);
              transform: translateY(calc(var(--i) * -10px)) scale(calc(1 - var(--i) * .05));
              opacity: calc(1 - var(--i) * .25); transition: transform .25s, opacity .25s; }
.stack-card.top { color: var(--fg); font-size: 20px; animation: in-right .25s ease-out;
                  box-shadow: 0 8px 24px rgba(0,0,0,.12); }

"#;
