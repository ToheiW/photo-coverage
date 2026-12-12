# Photo Coverage

A single-teacher macOS app that records which students have been photographed at each school activity, keeps classroom photos organised inside a self-contained **Vault** with an **Inbox**, and makes semester photo reports quick to assemble.

Everything is **self-contained inside `Photo Coverage.app`** — SQLite, ONNX Runtime, and the local face-matching models are bundled, so you do not need to install or download anything else.

![Photo Coverage — Activities overview and launch toast](docs/screenshots/activities.png)

## Contents

- [Install (macOS Apple Silicon, 13.4+)](#install-macos-apple-silicon-134)
- [Privacy, Vault & Local-Only Design](#privacy-vault--local-only-design)
- [Common Workflows](#common-workflows)
  - [1. Setting up your Vault & using the Inbox](#1-setting-up-your-vault--using-the-inbox)
  - [2. Adding & managing students](#2-adding--managing-students)
  - [3. Organising by Semesters & Categories](#3-organising-by-semesters--categories)
  - [4. Creating activities & tracking Coverage](#4-creating-activities--tracking-coverage)
  - [5. Adding, tagging, moving, sorting & exporting photos](#5-adding-tagging-moving-sorting--exporting-photos)
  - [6. Enabling Face Matching & Enrolment](#6-enabling-face-matching--enrolment)
  - [7. Building & exporting Semester Reports](#7-building--exporting-semester-reports)
  - [8. Backups, Restore & Vault management](#8-backups-restore--vault-management)
- [Pitfalls & Gotchas](#pitfalls--gotchas)
- [Keyboard Shortcuts](#keyboard-shortcuts)
- [Building from Source](#building-from-source)

---

## Install (macOS Apple Silicon, 13.4+)

### Option 1: One-line install (recommended — no Gatekeeper prompt)

Open **Terminal** and paste:

```bash
curl -fsSL https://raw.githubusercontent.com/ToheiW/photo-coverage/main/get.sh | bash
```

This downloads the latest release from GitHub, installs it to `/Applications/Photo Coverage.app` (prompting for your Mac password if needed), clears macOS's download quarantine flag, registers the app with Spotlight, and opens **Photo Coverage**.

### Option 2: Download the `.dmg`

1. Download the latest `Photo-Coverage-*-aarch64.dmg` from [GitHub Releases](https://github.com/ToheiW/photo-coverage/releases/latest).
2. Open the `.dmg` and drag **Photo Coverage** into **Applications**.
3. Because this release is unsigned, macOS may block opening it the first time:
   - Try opening **Photo Coverage** and click **Done** on the warning.
   - Open **System Settings → Privacy & Security**, scroll down, and click **Open Anyway**.

### Updating

Re-run the one-line install command above or drag a newer `.dmg` into **Applications**. Your **Vault** (**Live database**, **Inbox**, and managed photos) and **Snapshots** in `~/Documents/Photo Coverage Backups` stay untouched.

> **Upgrading from v0.1.0:** On first launch after updating, Photo Coverage guides you through a one-time, resumable copy-and-verify migration into a **Vault** folder you choose. Your original external photos and previous database remain untouched.

---

## Privacy, Vault & Local-Only Design

- **100% offline, single Mac:** There are no accounts, no cloud storage, no network sync, and no telemetry.
- **Self-contained Vault:** On first launch you pick one **Vault** folder that holds `vault.db` (**Live database**), `inbox/` (**Inbox**), and managed copies of all tracked images under `assets/` (activity photos, **Unassigned** photos, student pictures, activity covers, and **Enrolment faces**). Moving or cleaning up external folders in Finder never breaks links inside the app.
- **Copy-and-verify + OS Trash discipline:** Importing always copies and byte-verifies files into the **Vault** (deduplicating identical files automatically) before offering an opt-in **Move originals to Trash** action. Routine photo deletions go to macOS Trash, and deleting an activity moves its photos safely to **Unassigned** instead of trashing them.
- **Opt-in face matching per child:** Face matching starts **Off** for every student. Face embeddings only leave memory to sit in your **Live database** once enabled, and never cross the network.
- **Biometrics stay out of Backups:** **Snapshots** never include photo files or face vectors.
- **One-click erasure:** Clicking **Forget face data** on a student's page permanently deletes their **Reference gallery**, retained embeddings, managed **Enrolment faces**, and face links while keeping all manual photo counts and plain tags intact.

---

## Common Workflows

### 1. Setting up your Vault & using the Inbox

When you first open **Photo Coverage**, choose a folder for your **Vault** (or locate an existing **Vault**).

Use **Inbox** (`⌘2`) whenever classroom photos arrive from AirDrop, your phone, or an SD card before you are ready to file them:

- **Drop photos anytime:** Drag photos or folders onto the app window, onto the **Photo Coverage** Dock icon, or directly into `<vault>/inbox/` in Finder. The **Inbox** badge in the top bar updates automatically.
- **Batch triage:** Select photos (`Click`, `Shift`-click for a range, or `⌘A` for all) and:
  - Press `A` (or click **Assign to activity**) to file them into an existing activity — or create a new activity inline from the picker.
  - Move them to **Unassigned** (second tab inside **Inbox**) to keep managed photos in your **Vault** without attaching them to an activity yet.
  - Discard unwanted shots to macOS Trash.
- **Unassigned tab:** View, export, trash, or assign **Unassigned** photos to an activity at any time without moving files on disk.

### 2. Adding & managing students

1. Open **Students** (`⌘3`) and click **New student** (or press `⌘N`).
2. Enter the student's name and optionally pick a profile picture (copied into the **Vault**).
3. Click any student to open their page, see their full activity history and thumbnails, edit their details (`E`), or mark them **Inactive**.
   - Marking a student inactive hides them from newly created activity **Rosters** while preserving all of their past activity history.

### 3. Organising by Semesters & Categories

- **Semesters:** Use the **Semester** selector in the top-right bar on any screen to switch between a specific **Semester** (e.g. `Spring 2026`) or **All semesters**, or to create, edit, or delete a semester.
  - Every activity belongs to one semester; students are global across all semesters.
  - Your chosen semester is remembered between launches.
- **Categories:** Each activity can optionally be assigned one **Category** from the fixed set **`English`**, **`IB`**, or **`Art`**. Uncategorised activities stay searchable and trackable in Activities, and are excluded from **Reports**.

### 4. Creating activities & tracking Coverage

When you launch **Photo Coverage** (once at least one activity exists), it opens to **Activities** (`⌘1`), showing **Coverage** bars for the selected **Semester** plus a brief 6-second bottom toast (`Last opened: …`) if your last-opened activity belongs to the selected semester.

1. Click **New activity** (or press `⌘N`), enter the name, date, **Semester**, and optional **Category** / description / cover picture.
   - Duplicate activity names are allowed; the date distinguishes them.
2. Every new activity starts with a **Roster** snapshot of all currently active students. Click **Edit roster** to remove anyone who wasn't there or add someone back.
3. Use the `−` / `+` stepper (or type a number directly) next to each student to set their manual photo count:
   - `0` means not **Photographed** yet; any count above `0` marks the row **Photographed**.
   - Click **Only missing** (or press `M`) to filter the **Roster** down to students still at `0`.
4. Click **Export coverage** to save a CSV summary of the activity's **Roster** (`name`, `photo count`, and `photographed` yes/no).

![Activity detail — Coverage, Roster, Queue tray, and Photos pile](docs/screenshots/activity-detail.png)

### 5. Adding, tagging, moving, sorting & exporting photos

Next to the **Roster** on any activity screen is its **Photos** section:

- **Add photos:** Drag and drop image files or folders (`JPG`, `PNG`, `HEIC`, `WebP`, `BMP`, `GIF`) anywhere onto the activity screen, or click **Add photos…**. Files are copied and byte-verified into the **Vault** (duplicates skipped), and an optional **Move originals to Trash** toast lets you clean up the external copies once verified.
- **Tag mode:** Click a photo's tag control to tag one or more students on the activity's **Roster**, click a photo to open it in the lightbox (`←` / `→` to step, `Esc` to close), reveal it in Finder, or copy it to the clipboard.
  - Select photos to move them to another activity, move them to **Unassigned**, or move them to macOS Trash.
- **Sync counts from tags:** Tagging photos never alters manual Roster counts automatically. Whenever you want Roster counts to reflect tagged photos, click **Sync counts from tags** — it raises each row's count to the higher of its current value and its tagged photo count (it never lowers a count).
- **Sort mode & export:** Switch the toggle from **Tag** to **Sort** to group photos by tagged student (multi-tagged photos appear under each tagged student, untagged photos appear at the end). Select photos (or press `Space` / `Enter` in the lightbox), then export copies into a chosen folder (duplicate filenames get `-2`, `-3`, etc.).

### 6. Enabling Face Matching & Enrolment

Face detection and recognition run locally on your Mac using bundled OpenCV Zoo models (`YuNet` + `SFace`).

1. Open **Students** (`⌘3`) and select a student.
2. Turn **Face matching** **On** in the top-right toggle of the Face matching card.
3. Click **Add a clear photo** and choose a clear, front-facing photo of that student to add an **Enrolment face** to their **Reference gallery** (a managed copy is stored inside the **Vault**). Accepted **Face tags** from activities also strengthen the student's **Reference gallery**.
4. Open an activity with photos: after a short pause so thumbnails load first, an **Analysis job** detects faces and scores them against consented students' **Reference galleries**:
   - **Clear matches** display a **Suggestion chip** (`Name ✓`) directly under the photo thumbnail — click the chip to accept, or `×` to dismiss. Nothing is ever tagged automatically without your click.
   - Ambiguous matches above the similarity floor appear in the **Queue tray** (**Review queue** card above the pile) one face at a time. Press **`1`**, **`2`**, or **`3`** (or click **Tag**) to accept a candidate, click **Not** to remove that candidate from the face, click **Not on this roster** to dismiss the face, or click **Show this photo** to jump straight to it in the pile.
5. To remove biometrics for a student at any time, delete individual references (`✕`), toggle **Face matching** off, or click **Forget face data**.

![Student profile — Face matching enabled with Reference gallery and Enrolment face](docs/screenshots/student-face-matching.png)

### 7. Building & exporting Semester Reports

Open **Reports** (`⌘4`) and make sure a concrete **Semester** (not *All semesters*) is selected in the top bar:

1. The **Used** card at the top summarises which categorised activities are already used in reports and by which students.
2. The progress card tracks how many active students are **Ready**, how many have a one-photo warning, counts per **Category** (`English`, `IB`, `Art`), and how many are marked **Done**.
3. Expand any student row to build their **Report selection**:
   - Each student's report holds **two Report activities from two different Categories**, aiming for **2 to 3 selected photos** per activity (selecting 1 shows a warning; selecting a 4th asks for confirmation).
   - Tagged photos appear first; toggle **Show all** on an activity if you also want to pick from untagged photos. Press `I` to inspect a photo in the lightbox.
   - Mark **Done** once you've reviewed that student's report.
4. Click **Export reports**, choose which students to export (**All with selections**, **Ready only**, or **Done only**), and pick a destination folder. The app creates one folder per student with files named `Student Name Activity Name 1.jpg`, numbered in the activity's pile order.

![Reports — Used card, progress header, and expanded student selection](docs/screenshots/reports.png)

### 8. Backups, Restore & Vault management

Open **Backups** (`⌘5`) to manage both your **Vault** and your **Snapshots**:

- **Vault card:** Shows your active **Vault** folder, lets you **Reveal in Finder**, or lets you point the app to an existing **Vault** after moving it in Finder.
- **Automatic Snapshots:** Photo Coverage saves a **Backup** snapshot on the first launch of each day to `~/Documents/Photo Coverage Backups` and keeps the newest **14** snapshots.
- Click **Back up now** at any time for an immediate snapshot, or **Reveal folder** to copy snapshots to an external drive.
- Click **Restore** next to any snapshot to replace the **Live database** (`vault.db`) with that snapshot's contents. Photo Coverage saves a fresh safety backup of your current data first before restoring and reloading; managed photo files on disk are left untouched.

![Backups — Daily snapshots in Documents and Restore controls](docs/screenshots/backups.png)

---

## Pitfalls & Gotchas

1. **Backups do not copy photo files or face vectors:**
   **Snapshots** back up students, activities, **Rosters**, counts, tags, **Report selections**, and settings — never the managed photos inside `<vault>/assets/` and never face vectors. Back up your **Vault** folder itself (for example with Time Machine). After a **Restore**, re-enabling or opening activities will re-run local face analysis as needed.
2. **Don't manually delete or rename files inside `<vault>/assets/`:**
   While `<vault>/inbox/` is designed for free Finder editing, files inside `<vault>/assets/` are managed by Photo Coverage. Deleting or moving them directly in Finder causes thumbnails to show missing files and skips them during exports. Use the app's **Move to Trash** or **Unassigned** actions instead.
3. **Moving your Vault folder:**
   To relocate your **Vault**, move the whole **Vault** folder in Finder first, then select the new location from **Backups** (`⌘5`) — or from the recovery screen if you already moved it before launching.
4. **Tagging photos does not change manual photo counts:**
   **Coverage** (`14 of 18 photographed`) is driven strictly by the manual counts on the **Roster** so a teacher can mark students photographed even without attaching photo files. Tagging a photo does *not* raise a student's count until you click **Sync counts from tags**.
5. **Deleting an activity vs. trashing photos:**
   Deleting an activity removes its **Roster**, tags, face data, and **Report selections** immediately, while moving all of its managed photos safely to **Unassigned** (never to Trash). If you deleted an activity by mistake, you can roll back its metadata via **Backups → Restore**. Routine photo deletions go to macOS Trash and can be recovered from Finder's Trash.
6. **Moving photos between activities resets activity-specific state:**
   Moving a photo to another activity drops its **Report selections** (and clears **Done** for affected students) and clears face detections so the destination activity's **Analysis job** can re-score it cleanly. Tags for students present on the destination **Roster** are kept (face tags are demoted to *was a face tag*), without altering manual **Coverage** counts.
7. **Reports require a concrete Semester, Categories, and re-signing Done:**
   - **Reports** is unavailable while **All semesters** is selected in the top bar — pick a specific **Semester** first.
   - Activities without a **Category** (`English`, `IB`, `Art`) never appear in **Reports**.
   - Editing a student's **Report selections** (or moving/removing a selected photo) automatically clears that student's **Done** sign-off so you don't export an unreviewed change.
8. **Rosters are snapshots, and Inactive students keep history:**
   Adding a new student later does *not* automatically add them to older activities' **Rosters** (use **Edit roster** on an activity if they actually attended). Conversely, marking a student **Inactive** only removes them from *future* activity rosters — their older activities and reports remain intact.
9. **macOS Gatekeeper warning when using the `.dmg`:**
   Because the app is unsigned, macOS blocks browser-downloaded `.dmg` copies on first launch until you approve them via **System Settings → Privacy & Security → Open Anyway**. Using the [one-line install command](#option-1-one-line-install-recommended--no-gatekeeper-prompt) clears the quarantine flag automatically so the app opens right away.

---

## Keyboard Shortcuts

Press `?` anywhere outside a text field to open the shortcuts sheet inside the app.

| Shortcut | Action |
| --- | --- |
| `⌘1` – `⌘5` | Switch between **Activities**, **Inbox**, **Students**, **Reports**, and **Backups** |
| `?` | Toggle **Keyboard shortcuts** |
| `⌘F` | Focus search on **Activities**, **Students**, and **Reports** |
| `⌘N` | **New activity** (on Activities) or **New student** (on Students) |
| `⌘A` | Select all (on **Inbox** and **Unassigned**) |
| `A` | Assign selected photos to an activity (on **Inbox** and **Unassigned**) |
| `M` | Toggle **Only missing** on an activity's **Roster** |
| `1` – `3` | Accept candidate `1`–`3` in the **Review queue** |
| `I` | Inspect photo (on **Reports**) |
| `E` | Edit student (on Student detail) |
| `←` / `→` | Previous or next photo in the lightbox |
| `Space` / `Enter` | Toggle selection in **Inbox**, **Unassigned**, **Reports**, Activity photos, or Sort mode in the lightbox |
| `Esc` | Close open modal, menu, or lightbox — or clear selection |

---

## Building from Source

Requires Rust (`cargo`), Node.js, and Xcode Command Line Tools on macOS:

1. Download `yunet.onnx` and `sface.onnx` into `tools/face-eval/models/` and verify their SHA-256 checksums as documented in [tools/face-eval/models/NOTICE.md](tools/face-eval/models/NOTICE.md).
2. Run the local build & install script:

```bash
./install.sh
```
