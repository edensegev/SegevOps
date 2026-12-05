# SegevOps

Local-first Windows command centre. Public source code; private data stays on the device.

## Build 007 — business performance snapshots (runtime verification pending)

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

### Google communications (experimental)
Enable Gmail API and Google Calendar API in a Google Cloud project. Configure consent, create a Desktop OAuth client, and add yourself as a test user if required. Enter the client ID and secret only in the local application. The system browser handles Google authorization with PKCE and a loopback callback. Only Gmail metadata and Calendar events read-only scopes are requested. Credentials and results are in memory, with no refresh token. Sign in again after expiry or restart. Refresh loads up to 20 inbox headers and 20 primary calendar events. No mail bodies, sending, calendar writes, multi-account support or background polling. Google verification and Workspace restrictions may apply. See https://developers.google.com/identity/protocols/oauth2/native-app.

### Attention centre
Displays renewal dates due within 30 days (including overdue), failed/HTTP error checks and TLS expiry within 30 days. Refreshes on demand, not in the background.

### Windows build verification
Open https://github.com/edensegev/SegevOps/actions and select the Windows desktop build workflow. A successful run should upload an unsigned NSIS test installer. Build 003 completed successfully and uploaded an unsigned installer. Verify the exact newer revision in GitHub Actions before installing. Install only after reviewing the run and source.

### Operations overview and Lovable directory
Dashboard summaries use local records only. The Lovable directory is manual, without workspace API access. Project links open in the default browser from the Windows app, with HTTPS and provider-host checks. Browser preview disables native links. Google session validity is checked locally; no background email requests are performed.

### Business performance
Import GitHub repositories first, then open Performance and paste a local JSON snapshot. The generic schema is:
```json
{"version":1,"mappings":[{"name":"Example","repository":"owner/example","business":"Example","lovable_url":null}],"metrics":[{"business":"Example","metric":"visitors","period_start":"2026-10-01","period_end":"2026-10-31","currency":null,"value":10,"source":"Example analytics export"}]}
```
A mapping with a null repository and valid Lovable editor URL creates or reuses a local Lovable record. Existing nonempty conflicting business or Lovable mappings are retained and reported. A mapping does not modify GitHub or Lovable. Metrics use inclusive reporting dates, business names as local grouping keys and one record per metric, period and currency. Supported metrics: users, paid_users, new_users, visitors, pageviews, revenue_minor, mrr_minor. Users and paid_users are period-end counts; revenue_minor is collected revenue net of refunds, before fees, in ISO currency minor units; mrr_minor is normalized monthly recurring revenue. No cross-currency aggregation. Unknown metrics remain unavailable. These are user-supplied snapshots, not automated provider connections. Do not commit private snapshot files.
 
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
- [x] Google mail/calendar source and local alerts
- [x] Operations overview, manual Lovable directory and project links
- [ ] Live Lovable and registrar API access; verify Google sign-in
- [x] Business performance and local snapshot import source
- [ ] Live aggregate data connectors and build management
- [ ] Background sync, Windows notifications and signed installer

### Build 008: live aggregate reporting (Windows preview)
Performance now includes per-business reporting connections. Select a business, configure a provider, save its reporting credential into Windows Credential Manager, then click Sync now. Existing SQLite data and GitHub credential names are unchanged. Disconnect removes the reporting credential and cached live result. Connection failures retain the prior successful snapshot and mark it stale. No background API calls. Reconnect if a business group is renamed.

**Supabase / compatible Lovable Cloud project:** this first implementation supports hosted project references on supabase.co. Install the reviewed SQL example at `examples/supabase/segevops-aggregate.sql` in the selected application project, then deploy `examples/supabase/segevops-metrics/index.ts` as its `segevops-metrics` Edge Function. Generate a unique cryptographically random 32-byte token (64 hexadecimal characters) on your machine, store it as the function secret SEGEVOPS_REPORTING_TOKEN, and paste that token into the desktop app. Configure verify_jwt=false only for this function (it implements its own authentication), never disable auth globally. Verify missing/incorrect token returns 401 and correct token returns only version, as_of, registered_users and paid_users. The server-side service role key remains inside the edge function; never give it to SegevOps. The SQL counts non-anonymous Auth accounts, not active users. Paid users are deliberately null until the project's actual entitlement schema is audited. This template is not deployed or tested against your production database. Check hosting limits and obtain approval before deploying. Lovable-managed projects may require a different deployment path.

**Stripe:** create a restricted LIVE key with read-only balance transaction access, for an account used exclusively by the selected business. Do not use a secret key with unrestricted access. Reads the last 30 complete UTC days of Stripe balance transactions, sums charge and refund reporting categories by balance currency, before fees, with no partial totals if more than 2,500 entries. This is limited payment activity, not recognized revenue, payout, MRR or paying-user count; disputes, reversals and other categories are not included. Shared accounts require product-level attribution before connecting. No charges, invoices, refunds, subscriptions or payments are created or modified. No automatic Lovable traffic connection yet; imported snapshots remain separate.

### Build 009: all-business operations dashboard
Main dashboard shows every local business group with registered and paid users, revenue, separate Stripe payment activity, MRR, website visitors and page views. Latest imported reporting periods are labeled independently; synced readings are labeled with their timestamp and period. A connection is recently synced only when it has a successful result less than 24 hours old, a saved credential and no last error. Missing values are not zero. Reload local data reads SQLite and Credential Manager only. Sync reporting requires confirmation and calls configured reporting providers in batches of three, at most 30 connections per action. No autonomous background polling, no combined monetary totals and no new provider credentials required for existing connections. Project details and existing settings remain intact. No private business records are included in source.
