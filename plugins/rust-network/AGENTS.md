# rust-network

Which programs connect where, their speed (administrator only), data use by day and program, and blocking a program through Windows Firewall.
Test with `scripts\check.ps1 -p rust-network`; look at it with `scripts\shot-window.ps1 rust-network out.png`.

| Path under `src/` | What |
|---|---|
| `main.rs`, `single.rs` | arguments; one window per session |
| `data/mod.rs` | the worker thread: every 2 s while the window can be seen, only bytes, every 10 s, while it is minimised |
| `data/table.rs`, `owners.rs`, `hosts.rs`, `speed.rs` | connection tables; pid -> exe or service; names from Windows' DNS cache; bytes per second (`common::net_bytes`, ETW) |
| `data/usage.rs`, `data/meter.rs` | data use: the pure table by day and program; counting, `network-usage.tsv`, one counter of the PC's total per session |
| `watch/` | `--watch`: the background process for "tell me about a new program" (HKCU Run `WinRustNetwork`), its card, `network-seen.txt` |
| `data/addr.rs`, `data/model.rs` | internet or local, port names; grouping, filter, sorting. Pure, with tests |
| `firewall/rules.rs` | rule names, which paths may be blocked, the command line of the elevated copy. Pure, with tests |
| `firewall/mod.rs`, `firewall/ask.rs` | the firewall's COM API and what the elevated copy does; starting that copy (UAC) and explaining its exit code |
| `speedtest/` | the speed test window (`window.rs`, `graph.rs`, `words.rs`); the run (`engine.rs`: ping, download, upload, caps, cancel), its requests (`http.rs`, WinHTTP), pure maths, `network-speed.tsv` (`history.rs`), adapter and metered (`net.rs`). The only network use of the tool, and only after "Start". Tests use a server on this PC |
| `ui/` | window (`mod.rs`, `layout.rs`), the choice by key (`state.rs`), cells and columns (`cells.rs`), virtual lists (`lists.rs`), the "Data use" page (`usage.rs`), `commands.rs`, `actions.rs`, `menu.rs` |

## Rules

- Never run `--block`, `--block-windows`, `--unblock` or `--unblock-all` on a real system to try a change: they change its firewall.
  The installer runs `--unblock-all` when it removes the plugin: no window, 0 when there is nothing to remove.
- A rule is ours only by its name, `WinRust Network: ...`. Do not keep a list in a file. Do not change the prefix: rules made by older versions
  would stay behind for ever.
- The window never changes the firewall itself, also when it runs as administrator: one way in, `firewall::run`, which checks its argument again.
- Count only what Windows really says: per program needs the ETW session (administrator); without it only the cards' total. Say so on the page.
- The card never blocks by itself: a click, then the usual confirmation and UAC.
- Names come from the DNS cache only. A question to a DNS server is sent for one address, when the user asked for it.
- The choice in a list follows its key; when a program ends nothing is chosen, so "Block" cannot hit its neighbour.
