# AGENTS.md — RmDesktop

Remote desktop control application with direct P2P connection.

## Tech Stack

- **Backend**: Rust + Tauri v2 (screen capture via `screenshots`, input via `enigo`, clipboard via `arboard`)
- **Frontend**: SvelteKit (static adapter for Tauri)
- **Protocol**: Custom binary TCP with length-prefixed framing (4-byte length + 1-byte type + payload)

## Build Commands

```bash
# Install dependencies (use --legacy-peer-deps due to peer dep conflicts)
npm install --legacy-peer-deps

# Development
npx tauri dev

# Build for current platform
npx tauri build

# Build release binary only (no bundler)
cargo build --release --manifest-path src-tauri/Cargo.toml
```

## Project Structure

```
rm-desktop/
├── src-tauri/           # Rust backend
│   ├── src/
│   │   ├── lib.rs       # Tauri commands, app state, connection handlers
│   │   ├── protocol/    # Binary message framing and types
│   │   └── host/        # Screen capture, input injection, clipboard, file transfer
│   ├── Cargo.toml
│   └── tauri.conf.json
├── src/                 # Svelte frontend
│   ├── routes/
│   │   ├── +page.svelte       # Dashboard (host/connect panels)
│   │   └── remote/+page.svelte # Remote view (canvas, input handling)
│   └── app.html
└── package.json
```

## Key Architecture Notes

- **No relay server**: Direct TCP connection via external IP. Host must port-forward if behind NAT.
- **Frame streaming**: Host captures screen at 24fps, JPEG-encodes, sends via TCP broadcast channel.
- **Input injection**: Uses `enigo` crate via dedicated thread (mpsc channel) since `Enigo` is not `Send`.
- **File transfer**: Chunked binary protocol (64KB chunks) with progress events to frontend.
- **macOS permissions**: Requires Screen Recording and Accessibility permissions (requested at runtime).

## Known Gotchas

- `enigo` 0.2 uses `Direction::Press`/`Direction::Release` (not booleans) for key/button events.
- `enigo` 0.2 uses `move_mouse()` (not `mouse_move()`) with `Coordinate::Abs`.
- `enigo` 0.2 `Key::Super` is deprecated, use `Key::Meta`.
- `screenshots` crate returns `image::RgbaImage` directly from `capture()`.
- Peer dep conflicts require `--legacy-peer-deps` for npm install.
- `broadcast::channel` requires `Clone` on the message type.
- `Enigo` is not `Send` — must use mpsc channel pattern for cross-thread input handling.

## Building for Windows

Cross-compilation from macOS is not straightforward. Use GitHub Actions (`.github/workflows/build.yml`) or run `build-windows.bat` on a Windows machine.

## Testing

No automated tests yet. Manual testing:
1. Run `npx tauri dev` on two machines (or two terminals)
2. Start host on one, connect from the other
3. Verify screen streaming, input forwarding, file transfer
