# Database backups live in Documents and restore in place

The SQLite database is the only copy of every count and tag, so a bad edit or a corrupt file would otherwise be unrecoverable. We save a snapshot on the first launch of each day (and on demand) into `~/Documents/Photo Coverage Backups`, keeping the newest 14; restoring one replaces the live database through SQLite's backup API after first snapshotting the current data, then reloads the app. Snapshots are database-only and never touch photo files, since those stay where the teacher put them.

## Considered Options

- **Copy the database file.** Rejected: the database runs in WAL mode, so a plain copy can miss committed pages still in the write-ahead log and produce a corrupt snapshot. `VACUUM INTO` writes a consistent, WAL-merged copy in one statement.
- **Store backups in the app data directory.** Rejected: invisible to the teacher. A visible Documents folder is easier to inspect, copy, or hand to support, at the cost of a one-time macOS permission prompt.
- **Take the daily snapshot during startup.** Rejected: the first Documents write after a rebuild waits on that permission prompt, and doing it on the main thread freezes the launch and any full-screen transition. The daily snapshot now runs on its own connection in a background thread; only the pre-migration safety copy stays synchronous, and it lives in the app data directory so a prompt cannot block a launch.
- **Restore by swapping files and relaunching.** Rejected: the app holds an open connection and cannot reliably relaunch itself, and a swap risks leaving mismatched WAL files behind. The SQLite backup API overwrites the live database in place.
