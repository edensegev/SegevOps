# SegevOps

Local-first Windows command centre. Public source code; private data stays on the device.

## Build 004 — domain registry and launchers (not yet Windows-tested)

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
Create a fine-grained personal access token for only the repositories you want to monitor. Repository Metadata: read-only is sufficient for discovery. For activity details, additionally allow Contents, Issues and Pull requests: read-only. Grant no write permissions. Enter it only in the installed application's Integrations page, never in a chat or repository. The native backend stores it in Windows Credential Manager; it is never stored in SQLite or browser storage. The sync uses GET requests only and imports accessible repositories into the local portfolio. Disconnect removes the credential, not cached project records. GitHub pagination is capped at 1,000 records.

### Project workspace
Select Details on any project to assign a business group, domain, Lovable project URL and local folder. Group filtering works across the local portfolio. These are manual mappings, not live Lovable/domain discovery. For an imported GitHub repository, Load GitHub activity retrieves the first page (up to 10 items per category) of commits, branches, open issues and pull requests. GitHub issue responses can contain pull requests, which are filtered out. The activity is fetched on demand and not persisted. Save an absolute local Windows directory to enable the folder, VS Code and Claude Code launchers. Launchers use known executable locations, not shell commands. Claude Code requires a supported native installation and explicit confirmation; any usage costs are governed by your Claude account.

### Domain management
Map a domain to a project, then open Domains. Renewal dates are manually entered; no registrar integration exists. Check HTTPS makes a user-triggered HEAD request to the mapped public host (no redirects or proxy), records HTTP status and elapsed time, and attempts to extract the validated peer certificate expiry when exposed by the TLS backend. Failed checks do not distinguish every possible TLS/network cause. Results and dates are stored locally. No scheduled polling, DNS record inventory, notification delivery or uptime percentage is implemented.

### Windows build verification
Open https://github.com/edensegev/SegevOps/actions and select the Windows desktop build workflow. A successful run should upload an unsigned NSIS test installer. The connector cannot list push-triggered runs, so verify in GitHub directly. Install only after reviewing the run and source.

### Security and scope
Never commit credentials, private project records, local database files or exports. The database is local, not encrypted by this application; protect the Windows account and disk. No remote telemetry or server is configured. The native shell uses static HTML/CSS/JS for now rather than the planned React/TypeScript migration. Browser preview mode never accepts credentials or makes network requests.

### Milestones
- [x] Interactive browser dashboard
- [x] Tauri/SQLite/GitHub connector source added
- [ ] Verify Windows build, persistence, credential storage and actual GitHub sync
- [x] Business grouping, manual domain/Lovable/folder mappings and GitHub activity source
- [ ] Verify activity API, database migration and native UI
- [x] Domain registry, manual renewal dates, on-demand HTTPS/TLS probe and Windows launcher source
- [ ] Verify native domain probe, credential storage and launchers
- [ ] Live Lovable, registrar and email connectors
- [ ] Background sync, Windows notifications and signed installer
