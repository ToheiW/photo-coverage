# Photo Coverage

A single-teacher macOS app that records which students have been photographed at each school activity, so coverage gaps are easy to spot.

Everything is self-contained inside **Photo Coverage.app** (SQLite, ONNX Runtime, and the local face-matching models are bundled) — you do not need to install or download anything else.

## Install (macOS Apple Silicon, macOS 13.4+)

### Option 1: One-line install (recommended — no Gatekeeper prompt)

Open **Terminal** and paste:

```bash
curl -fsSL https://raw.githubusercontent.com/ToheiW/photo-coverage/main/get.sh | bash
```

This downloads the latest release from GitHub, installs it to `/Applications/Photo Coverage.app` (prompting for your Mac password if needed), clears macOS's download quarantine flag, and opens **Photo Coverage**.

### Option 2: Download the `.dmg`

1. Download the latest `Photo-Coverage-*-aarch64.dmg` from [GitHub Releases](https://github.com/ToheiW/photo-coverage/releases/latest).
2. Open the `.dmg` and drag **Photo Coverage** into **Applications**.
3. Because this release is unsigned, macOS may block opening it the first time:
   - Try opening **Photo Coverage** and click **Done** on the warning.
   - Open **System Settings → Privacy & Security**, scroll down, and click **Open Anyway**.

## Updating

Re-run the one-line install command above or drag a newer `.dmg` into **Applications**. Your database, photo references, and daily backups in `~/Documents/Photo Coverage Backups` stay untouched.

## Building from source

1. Download the face models into `tools/face-eval/models/` as described in [tools/face-eval/models/NOTICE.md](tools/face-eval/models/NOTICE.md).
2. Run:

```bash
./install.sh
```
