# KeyThock (Tauri v2 — macOS & Windows)

Velocity-sensitive mechanical keyboard sound app built with **Tauri v2**, **Rust (`rdev` + `rodio`)**, and a dark-mode interactive keyboard UI.

## Prerequisites
- **Node.js** (18+)
- **Rust** (`rustup` / `cargo`)
- **macOS:** Xcode Command Line Tools (`xcode-select --install`)
- **Windows:** Microsoft C++ Build Tools + WebView2 (pre-installed on Windows 10/11)

## Run in Development
```bash
npm install
npm run dev
```

## Build Desktop Installers (`.dmg` / `.app` / `.msi` / `.exe`)
```bash
npm run build
```

## macOS Accessibility Permission
To hear keystrokes while typing in other apps on macOS, grant **KeyThock** access under:
`System Settings → Privacy & Security → Accessibility`
