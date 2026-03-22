# kak-pi

Full [PI](https://github.com/mariozechner/pi) integration for [Kakoune](https://kakoune.org). Stream AI responses, run tools, manage sessions, fork conversations — all from your editor.

[![asciicast](https://asciinema.org/a/KuJ6IHCUNSXVcyNp.svg)](https://asciinema.org/a/KuJ6IHCUNSXVcyNp)

## Features

- **Streaming output** in a dedicated `*pi*` buffer with markdown highlighting
- **Tool rendering** — bash output, file reads, edits, and creates with navigable labels
- **30+ commands** — ask, steer, fork, resume, model picker, slash commands, and more
- **User mode** — single key press access to all features via `enter-user-mode pi`
- **Auto-start** — daemon starts on first command, no manual setup
- **Session management** — persistent sessions, fork/resume, export to HTML
- **Extension UI** — select menus, confirm dialogs, input prompts, widget buffers
- **Context-aware** — sends file, selection, cursor, and language to PI automatically

## Install

Requires [PI](https://github.com/mariozechner/pi) (`pi` CLI) and Rust toolchain.

```sh
git clone https://github.com/nicholasgasior/kak-pi.git
cd kak-pi
make install   # installs to ~/.local/bin
```

Add to your `kakrc`:

```kak
eval %sh{ kak-pi init }
# optional: map a key to enter pi user mode
map global normal <a-p> ': enter-user-mode pi<ret>'
```

## Usage

All commands auto-start the daemon. No need to run `:pi-start` first.

```
:pi-ask          prompt PI with a question (Esc with text → compose buffer)
:pi-compose      multi-line input buffer (:w to send)
:pi-steer        steer the agent during streaming
:pi-abort        stop current operation
```

### User Mode

Map a key (e.g. `<a-p>`) to `enter-user-mode pi`, then:

```
a  ask            m  pick model      /  slash commands
s  steer          M  cycle model     b  bash command
f  follow-up      t  cycle thinking  e  export HTML
c  compose        T  set thinking    y  copy response
o  open buffer    k  compact         i  session info
q  abort          n  new session     N  name session
F  fork           r  resume          w  widgets
S  refresh stats  x  stop            ?  show hotkeys
```

### Navigation

Press `<ret>` on tool output labels in the `*pi*` buffer:

| Label | Action |
|-------|--------|
| `*`read path:10-50`*` | Open file, select lines 10-50 |
| `*`$ ls -la`*` | Re-execute command, show output |
| `*edited `path`*` | Open edited file |
| `*created `path`*` | Open created file |

### Code Actions

Select code first, then run:

```
:pi-explain      explain selected code
:pi-fix          fix selected code
:pi-refactor     refactor selected code
:pi-test         write tests for selected code
:pi-doc          document selected code
```

### Session Management

```
:pi-new-session  start fresh conversation
:pi-fork         fork from a previous message (editable prompt)
:pi-resume       resume a previous session (shows first message + date)
:pi-export       export session to HTML
:pi-name         set session display name
:pi-session      show session info (tokens, cost, messages)
:pi-compact      compact conversation context
```

### Model & Thinking

```
:pi-models          pick from available models (menu)
:pi-cycle-model     cycle to next model
:pi-model           set model manually (provider + ID)
:pi-thinking        cycle thinking level
:pi-thinking-level  pick thinking level (menu)
```

### Extension Support

PI extensions that use `select`, `confirm`, `input`, and `setWidget` UI methods work through Kakoune's native menus, prompts, and scratch buffers. Extension slash commands are accessible via `:pi-commands`.

```
:pi-commands     pick and run a slash command
:pi-widgets      show active extension widget buffers
```

## Architecture

```
Kakoune ←→ Unix Socket ←→ kak-pi daemon ←→ PI (stdin/stdout JSONL)
                              ↓
                         FIFO buffer → *pi* buffer
```

- **Single-threaded** mio event loop — no async runtime
- **FIFO streaming** — `edit -fifo` for native O(delta) buffer updates
- **Fire-and-forget** — `kak -p` for daemon → Kakoune commands
- **6 runtime dependencies** — mio, serde, serde_json, clap, uuid, libc

## Development

```sh
cargo build          # debug build
cargo test           # 89 tests
cargo build --release
make install
```

## License

MIT
