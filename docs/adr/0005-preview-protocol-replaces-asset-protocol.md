# Serve every image through the app's own protocol

WebKit cannot render HEIC, so photos reach the webview through `preview://`: non-HEIC files are streamed as they are, and HEIC is converted once through the platform decoder into a display-sized JPEG. Every image path in the app uses this protocol — photos, student and activity pictures, and face reference sources — and the scoped Tauri asset protocol that used to serve files is removed from configuration.

The protocol reads whatever path its query string names, with no check against the database. That is deliberate. The webview only ever loads the app's own local frontend, every path it displays came from the database, and there is no remote content, so the only way to ask for an arbitrary file is to already control the rendered page. Validating each request against the database would not remove that precondition, and it would cost a lookup on the single UI connection for every thumbnail in a lazily loaded grid.

## Consequences

- The asset protocol's `$HOME/**` and `/Volumes/**` scopes no longer exist to mislead a reader into thinking they protect something.
- Any future feature that renders remote or user-authored content into the webview must first add path validation to the protocol, because the trade-off above depends on that content never existing.
- HEIC conversion results are cached on disk as disposable derived files, not as photo copies; the cache is swept after 30 days.
