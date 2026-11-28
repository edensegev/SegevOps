# SegevOps

Local-first Windows command centre. Public source code; private data stays on the device.

## Build 002 — native foundation (not yet Windows-tested)

The original browser demo is still available in `index.html`. The native frontend is in `desktop/`, and the Tauri/Rust backend in `src-tauri/`.

### Windows development
Install Node.js 22 LTS (or a supported current LTS), Rust stable with the MSVC toolchain, Visual Studio Build Tools with Desktop development with C++, and WebView2. See https://v2.tauri.app/start/prerequisites/.

```powershell
git clone https://github.com/edensegev/SegevOps.git
cd SegevOps
npm install
npm run desktop:dev
npm run desktop:build
```

The build is configured to generate an NSIS installer. It is not signed or verified yet. Do not distribute as a production installer until build and runtime checks pass.

### GitHub connection
Create a fine-grained personal access token for only the repositories you want to monitor. Repository Metadata: read-only is sufficient for repository discovery. Grant no write permissions. Enter it only in the installed application's Integrations page, never in a chat or repository. The native backend stores it in Windows Credential Manager; it is never stored in SQLite or browser storage. The sync uses GET requests only and imports accessible repositories into the local portfolio. Disconnect removes the credential, not cached project records. GitHub pagination is capped at 1,000 records.

### Security and scope
Never commit credentials, private project records, local database files or exports. The database is local, not encrypted by this application; protect the Windows account and disk. No remote telemetry or server is configured. The native shell uses static HTML/CSS/JS for now rather than the planned React/TypeScript migration. Browser preview mode never accepts credentials or makes network requests.

### Milestones
- [x] Interactive browser dashboard
- [x] Tauri/SQLite/GitHub connector source added
- [ ] Verify Windows build, persistence, credential storage and actual GitHub sync
- [ ] Domain, Lovable and email connectors
- [ ] Background sync, Windows notifications and signed installer
