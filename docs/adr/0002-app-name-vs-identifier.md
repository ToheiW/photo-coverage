# The app is called Photo Coverage but keeps the checklist identifier

The name shown in the Dock, menu bar and install path becomes "Photo Coverage" to match the window title and the UI, while the bundle identifier stays `com.scottjenkins.checklist`. Renaming the identifier would make macOS treat this as a different app: its database folder, Documents permissions, and any future update path would move, for no user-visible gain.

## Consequences

- The installed app bundle is now `Photo Coverage.app`, but Application Support still lives under `com.scottjenkins.checklist`.
- A future reader seeing the mismatch should not "fix" the identifier; the data and TCC grants depend on it.
