# RmDesktop

Remote desktop control application with direct P2P connection. Connect to remote machines via external IP without relay servers.

## Features

- Direct TCP connection (no relay server needed)
- Real-time screen streaming with JPEG compression
- Mouse and keyboard input forwarding
- Clipboard synchronization
- File transfer via drag-and-drop
- Cross-platform (Windows, macOS)

## Requirements

- Node.js 18+
- Rust 1.70+
- npm

## Development

```bash
# Install dependencies
npm install --legacy-peer-deps

# Start development server
npx tauri dev
```

## Building

### macOS
```bash
npx tauri build
# Output: src-tauri/target/release/bundle/dmg/
```

### Windows (from Windows machine or CI)
```bash
npx tauri build
# Output: src-tauri/target/release/bundle/nsis/
```

### Cross-compile for Windows from macOS
Cross-compilation for Windows requires additional setup (MSVC toolchain). Use GitHub Actions for reliable Windows builds - see `.github/workflows/build.yml`.

## Usage

1. **Host** - Click "Start Host" to share your screen. Share the IP address and connection code with the remote user.
2. **Client** - Enter the host's IP, port, and connection code, then click "Connect".
3. **File Transfer** - Drag and drop files onto the remote view window to transfer them.

## Architecture

- **Backend**: Rust + Tauri v2 (screen capture, input injection, networking)
- **Frontend**: SvelteKit (dashboard, remote view UI)
- **Protocol**: Custom binary TCP protocol with length-prefixed framing

## Permissions (macOS)

The app requires Screen Recording and Accessibility permissions on macOS. You'll be prompted to grant these on first use.

## License

MIT
