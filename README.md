# SegevOps

Local-first personal project and operations dashboard for Windows.

## v0.1 milestone: UI preview

Open `index.html` in a modern desktop browser. No installation, server, external libraries, or accounts are needed for this preview. All initial records are fictional demonstration data. The project registry is stored in browser localStorage on the current device; it is not intended for sensitive information.

## Planned desktop architecture

- React and TypeScript frontend, Tauri desktop shell
- SQLite local database; OS credential storage for secrets
- Read-only GitHub, Lovable (subject to API access), domain and email connectors
- Local scheduled sync, explicit opt-in actions, and Windows packaging

## Security

Never commit tokens, credentials, personal records, database files or exports. Do not store credentials in localStorage. This preview makes no API requests and does not implement production authentication, encryption, or live integrations.

## Milestones

- [ ] Dashboard design and interactive local preview
- [ ] Native desktop shell and database
- [ ] GitHub read-only integration
- [ ] Domain and Lovable connectors
- [ ] Email and calendar connectors
- [ ] Secure credential storage, tests and Windows installer
