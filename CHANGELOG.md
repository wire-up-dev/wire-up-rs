# Changelog

Release notes for Wire Up for Rust. Each release is a `## vX.Y.Z` section; the release workflow publishes it as the release's notes, and **Settings → Updates** shows the notes of every release newer than the installed one.

## Unreleased

- `wireup:install` run without a terminal finishes the install and says to create the first admin with `wireup wireup:admin`, instead of stopping at the admin prompt and filling the error log.

## v0.1.0 — 2026-12-18

- The first release of Wire Up for Rust: the same site builder as the PHP app (v0.10.1), as one binary with its frontend and templates.
- Every admin page of the PHP app is here except Settings → Assistant and Remote MCP, which wait for Laravel for Rust's MCP and AI SDK.
- Sites move from the PHP app as an export bundle: Settings → Export / Import, or `wireup wireup:import`.
- Updates install signed releases, one site at a time per server, and put the previous version back when a migration fails.
- Runs on Linux (x86_64 and aarch64) with SQLite or MySQL.
