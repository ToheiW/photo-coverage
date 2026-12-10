# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

- **Primary user:** One specific school teacher using a single Mac (Apple Silicon, macOS 13.4+) to manage classroom photography across an entire school year.
- **Job to be done:** Make sure no student is missed during school activities, keep incoming classroom photos organised without manual Finder housekeeping, and assemble compliant **Semester** photo reports for every student without end-of-term scramble.

## Product Purpose

**Photo Coverage** exists to answer *"which students still need to be photographed for each activity?"* at a glance and to turn a semester's classroom photos into ready-to-deliver student photo reports.

Success means:
- Gaps in **Coverage** are obvious before an activity wraps up.
- Incoming batches of photos can be dropped into the **Inbox** and triaged later without breaking file links or losing originals.
- Every active student reaches **Ready** and **Done** for their **Semester** report, and **Report export** produces clean, properly named student folders in one pass.

## Positioning

A bespoke, 100% offline single-Mac desktop tool built around one teacher's exact classroom and school rules — combining manual **Coverage** tracking, a self-contained managed **Vault** with a filesystem-backed **Inbox**, opt-in local on-device face matching, and strict **Semester** report validation — with no accounts, cloud storage, telemetry, or external photo-library maintenance.

## Operating Context

- **Capture & intake:** Photos arrive in batches transferred from a phone or camera (e.g., AirDrop or SD card) after class or weekly, including HEIC files from iPhone.
- **Deferred triage:** Photos can be dropped onto the app, Dock icon, or `<vault>/inbox/` folder to sit in the **Inbox** until the teacher has time to file them to an activity or **Unassigned**, or discard them to OS Trash.
- **Mid-activity gap checks:** Between lessons or mid-week, the teacher checks an activity's **Roster** and **Only missing** filter to catch students who are not yet **Photographed** before the activity ends.
- **End-of-semester report crunch:** At the end of a **Semester**, the teacher works student-by-student in **Reports** to pick two **Report activities** from different **Categories** (2–3 photos each), sign off each student as **Done**, and run **Report export** into a chosen destination folder.
- **Single-Mac environment:** Runs as a desktop window (`Photo Coverage.app`, default 1200×820, minimum 900×600) alongside Finder, with local **Backups** saved to `~/Documents/Photo Coverage Backups`.

## Capabilities and Constraints

- **Self-contained managed Vault (ADR 0007):** One user-chosen **Vault** folder owns `vault.db` (**Live database**), `inbox/` (**Inbox**), and ID-scoped managed media under `assets/` (activity photos, **Unassigned** photos, student pictures, activity cover pictures, and **Enrolment faces**). Derived preview and inference caches live outside the **Vault** in OS app data. (Supersedes the older external file-path model in `README.md` and `SPEC.md`.)
- **Manual Coverage separated from photo tags:** Each activity captures a **Roster** snapshot of active students. **Coverage** is driven strictly by manual integer photo counts (`0` = not **Photographed**, `> 0` = **Photographed**); tagging photos never changes counts automatically unless the teacher explicitly runs **Sync counts from tags** (which only raises counts, never lowers them).
- **Fixed school report rules:** **Categories** are the fixed set `English`, `IB`, and `Art`; uncategorised activities never appear in **Reports**. A student's semester report requires a concrete **Semester** and holds exactly two **Report activities** from two different **Categories**, aiming for 2–3 photos each (**Ready**). Changing a student's **Report selection** automatically clears **Done**.
- **Opt-in local face matching (ADR 0004):** Bundled on-device ONNX models (`YuNet` + `SFace`) run in resumable background **Analysis jobs**. Face matching starts off per student; **Suggestion chips** appear only for **Clear matches** and never auto-tag; ambiguous matches go to the **Review queue** / **Queue tray**. **Forget face data** permanently deletes biometrics and managed **Enrolment faces** while preserving manual counts and demoting face tags to plain tags (*was a face tag*).
- **Safety & non-destructive workflows:** Routine photo deletions go to OS Trash; deleting an activity moves its managed photos to **Unassigned** instead of trashing them. Importing copies and byte-verifies before offering an opt-in move-originals-to-Trash action. Daily and manual **Snapshots** (**Backups**) are database-only (`VACUUM INTO`, 14 retained) and never include photo files or face vectors; **Restore** writes a safety backup first.
- **Architecture & interaction constraints:** Rust + SQLite (`src-tauri`) owns all reads, writes, and domain invariants; the SvelteKit/Svelte 5 frontend is a read-only projection sending intents over Tauri IPC and rendering images via `preview://` (converting HEIC on demand, ADR 0005). Desktop keyboard shortcuts (`⌘1`–`⌘5`, `⌘N`, `⌘F`, `M`, `1`–`3`, `←`/`→`, `Space`/`Enter`, `Esc`, `?`) and `prefers-reduced-motion: reduce` are baseline behaviour.
- **Strict domain vocabulary:** All UI copy, specs, and tests follow `GLOSSARY.md` terminology and avoid its listed synonyms.

## Brand Commitments

- **Product name:** **Photo Coverage** (`Photo Coverage.app` in the Dock, menu bar, and install path).
- **Bundle identifier:** `com.scottjenkins.checklist` must remain unchanged so macOS app data and TCC permissions survive updates (ADR 0002).
- **App icon assets:** Existing icon sources live in `src-tauri/icons/` (including `src-tauri/icons/source-icon.svg`).

## Evidence on Hand

- **Working application & tests:** Full Tauri 2 + Rust/SQLite + Svelte 5 desktop implementation under `src/` and `src-tauri/`.
- **Authoritative domain & architecture docs:** `GLOSSARY.md`, `SPEC.md`, `README.md`, `docs/vault_advice.md`, and ADRs `docs/adr/0001` through `docs/adr/0007` (note: `README.md` and `SPEC.md` predate ADR 0007's managed **Vault** and **Inbox**).
- **Screenshots:** `docs/screenshots/` (`activities.png`, `activity-detail.png`, `backups.png`, `reports.png`, `student-face-matching.png` — note: captured prior to ADR 0007 Vault/Inbox additions).
- **Explicit absences (must not be fabricated):** No marketing site copy, external customer testimonials, multi-user usage data, pricing, or cloud-sync capabilities.

## Product Principles

1. **Coverage gaps come first:** Finding who still needs a photo must take seconds, never buried behind photo-management ceremony.
2. **Never lose a photo or break a link:** Copy-and-verify into the **Vault**, route routine deletions to OS Trash, make activity deletion non-destructive via **Unassigned**, and back up before restoring.
3. **Human stays in control of every judgment:** Face matching is opt-in and never auto-tags; tagging never silently alters manual **Coverage** counts; editing a report automatically clears **Done** so nothing unreviewed gets exported.
4. **Private and local by architecture:** Student photos and biometrics never leave the teacher's Mac, biometrics never enter **Backups**, and **Forget face data** erases biometrics completely without disturbing records.
5. **Respect the teacher's exact school rules and language:** Encode the fixed `English` / `IB` / `Art` two-activity report rules and `GLOSSARY.md` terms directly rather than abstracting them into generic configuration.
