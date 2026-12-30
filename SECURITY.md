# Security Policy

## Supported versions

Only the latest `main` build is supported. There are no backports.

## Reporting a vulnerability

Report privately via GitHub Security Advisories on this repository
(Security -> Report a vulnerability). Do not open a public issue for a
vulnerability.

Include affected component, reproduction steps, impact, and any suggested fix.
We aim to acknowledge within 14 days.

## Scope notes

- Asteria runs a local backend and game server on loopback only and is offline by
  default. A report that a feature makes an unintended external request or binds
  outside loopback is in scope and treated as high priority.
- The launcher must never execute arbitrary user-supplied paths or commands
  without validation; report path traversal, injection, or privilege issues.
- Do not include secrets, tokens, or Epic game files in reports. Redact logs.

## Out of scope

- Cheating/anti-cheat bypass discussions, or modified game clients.
- Issues that require a malicious local administrator or a pre-compromised host.
