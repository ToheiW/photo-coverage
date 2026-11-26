# 02: Bound both photo caches and retire the unused asset protocol

**What to build:** Browsing HEIC photos no longer grows the app's data folder forever. One shared photo-cache module owns the path fingerprint, the cache location and a thirty-day sweep; the display-preview cache and the face-decoding cache both use it, and the sweep runs off the main thread at startup. Every image is served by the app's own protocol, and the scoped asset protocol that nothing uses is gone from configuration.

**Blocked by:** 01

**Status:** ready-for-agent

- [ ] One module owns the fingerprint, the cache location and the age-based sweep; fingerprint behaviour is unchanged so existing entries stay valid
- [ ] Both the preview cache and the face-decoding cache are swept at startup by that policy, on a background thread
- [ ] The sweep tolerates a missing cache directory and failed deletes, and leaves entries younger than thirty days alone
- [ ] Previews stop depending on the face engine for their cache key
- [ ] Asset-protocol configuration is removed, and no image path builds an asset URL
- [ ] A HEIC photo whose cached preview was removed displays again after regeneration
- [ ] Sweep tests cover stale-only removal, fresh survival, idempotence and a missing directory
