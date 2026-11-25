# Face tagging suggestions run on ONNX Runtime

End-of-semester tagging is the slow part of the app: photos have to be matched to children by eye. Automatic suggestions are worth having, but the app is offline-only, holds biometric data about children, and the teacher may later hand it to colleagues running Windows.

Public Apple Vision has no identity API — it detects faces and landmarks, it does not answer "is this the same child". Recognition therefore needs a bundled model, and Vision can only provide the crop.

## Decision

Suggestions run on ONNX Runtime with permissively licensed ONNX models:

- **Detection** is also ONNX (YuNet or OpenCV's res10 SSD), not Vision, so a Windows build needs no second detection stack.
- **Embedding** is an ArcFace/MobileFaceNet-family ONNX model whose weights permit redistribution.
- Model files and their licences are recorded in the repo and reviewed like code. InsightFace's own model zoo (buffalo_l and friends) is excluded: it is licensed for non-commercial research only.

Nothing is trained in the app; it stores reference embeddings per child and compares.

## Tag model

A tag stays `(photo_id, student_id)` and gains a nullable `face_id`. Detected faces get their own `faces` table (photo, box, embedding, model version). Existing tags keep `face_id = NULL`: they count for coverage, Sync, Sort and reports exactly as before, but they are not gallery material until a face is attached — by the backfill or by re-tagging in the UI. Rejected: a parallel `face_tags` table (two tables to keep consistent through every accept, reject and delete) and making every tag face-bound (coverage could shrink on upgrade, which the app promises never happens by itself).

## Reference gallery

Every accepted face tag joins the child's reference gallery. A face is skipped when it is nearly identical to a reference the child already has, and each child's gallery is capped (about 20 references). A per-child reference list lets the teacher remove any face, and "forget face data" clears the whole gallery. Rejected: references only from the backfill or an explicit "Use as reference" action (a child never improves from new angles), and promoting only confident chip accepts (the hard angles, which need the help most, would never teach).

## Clear matches

A face may only show a chip when its best candidate clears a similarity floor *and* beats the best candidate for a different child by a margin. Everything else with a usable score goes to the review queue with its top three candidates; below the floor it goes to the queue with no candidate. Rejected: two global similarity bands (single numbers drift with lighting, age and distance) and per-child adaptive thresholds (behaviour changes as the gallery grows and cannot be explained when it misfires). The floor and margin live in one constants module.

## Review queue

The queue holds only faces with at least one candidate above the floor, so every item is a decision the teacher can make; a per-child "find more photos" action re-scans an activity at a lower threshold for deliberate hunting. "Not on this roster" deletes the retained embedding, marks that face in that activity so it never returns, and leaves every tag untouched. Rejected: queueing every non-chip face (hundreds of crops that can never become suggestions) and queueing only the middle band (a face just under the floor could never be recovered).

## Rejections

Reject suppresses one pairing, not one face: the record is (face, child) and the face stays in the queue showing its next candidates, finishing when every candidate has been rejected or the teacher uses "not on this roster". Rejecting a chip therefore returns the face to the queue with that child removed. Rejected: dismissing the whole face on reject (a wrong click loses a real match permanently, and a child who is not on the roster cannot be told apart from a child who is) and hiding the face for the session only (the queue would re-offer what the teacher just answered, which is the noise the queue exists to remove).

## Accepting a suggestion

Accepting a chip or a queue item writes an ordinary tag with provenance: a `source` value of `face chip`, `review queue` or `backfill` sits beside `face_id` and shows as a small mark in the tag list. "Undo all face tags in this activity" clears them in one action. Accepting never changes the manual photo count — Sync count stays the only thing that raises that number, so coverage still moves only by hand. A tag can therefore exist while the row's count is still zero; the row shows that state plainly (the tag mark next to an unchanged count) rather than looking broken. Rejected: accepting as an indistinguishable manual tag (a threshold mistake leaves no trace and cannot be undone in bulk) and leaving the count untouched *and* the tags detached from it (a photo with three tags and a count of zero would make coverage untrustworthy).

## Where the teacher works

Suggestions live in the pile: a chip sits under the thumbnail, and the queue is a tray inside the activity that names the next undecided face and jumps the pile to that photo. Accept, reject and "not on this roster" all act on the full frame, so a decision is never made from a crop alone — the group shot and the only-child-in-frame case stay visible. Rejected: a full-screen walk-through deck (fast per face, but the crop hides the frame, and every doubtful face means leaving the deck to look at the photo) and reviewing only from the student page (faces belonging to no rostered child, and faces near the floor, would never surface).

## Cold start

Historical photos only teach the matcher when a photo has exactly one detected face and exactly one tagged student, and the face passes a quality gate (box size, near-frontal, not badly blurred); the face is then attached to the existing tag. Backfill never creates tags, is idempotent, and runs again when the model version changes. Rejected: accepting every detected face (distant profiles become the signal everything is judged against) and allowing multi-face photos with the largest face (a group shot can bind the wrong child).

## Enrolment photos

An enrolment face is a `faces` row with no activity photo and a student, carrying the embedding and the original file path. Nothing is copied into the app and no image blob enters the database, so a moved file only costs a placeholder crop. Enrolment is offered after the backfill to children below the reference threshold, per child, skippable and revisitable from the student page. Rejected: copying files into app data (forget and restore would have to manage the copies) and thumbnail blobs in the database (every backup would then contain children's faces).

## Consent and retention

A child opts in individually and is off by default. An embedding is retained only when it matches an opted-in child above the similarity floor; every other face is scored in memory and discarded. Opting a child in later re-analyses the photos that could contain them. Rejected: retaining every face in an analysed activity (biometrics of children whose families did not consent) and requiring a whole roster to opt in (with the default off, the feature could never run).

## No master switch

There is no feature-wide on/off setting: per-child consent is the only gate. As soon as one child in the roster is opted in, the tray and chips exist and analysis jobs can run; with nobody opted in, no model is loaded, the surface is absent, and the reason shown is "no child has face matching enabled" rather than a setting that was turned off. Rejected: an app-level switch (a second gate that answers the same question as consent, and one more thing that can be off while a semester's work waits on it), and per-activity switches (twenty decisions a semester that nobody remembers making, and no real protection the consent gate does not already give).

## Forgetting a child

"Forget face data" for one child removes biometrics only: the reference gallery, every embedding retained solely because it matched that child, enrolment faces, and the `face_id` on their tags. The tags survive as plain `(photo, student)` tags and their mark changes from *face chip* to *was a face tag*, which is the honest statement that the evidence behind them is gone. Photo counts, coverage, Sync and reports are untouched — forgetting never shrinks coverage. Rejected: deleting the child's face tags too (a family's request would destroy a semester of the teacher's tagging and lower coverage, breaking the promise that coverage only moves by hand) and offering a second "delete the tags as well" button at the confirmation (an irreversible choice presented when someone is already upset, protecting nothing the default does not already protect).

## Analysis lifecycle

Analysis is a persisted background job, one row per activity, carrying a cursor of the last fully analysed photo. A worker takes the database lock only for short per-photo transactions, so the rest of the app keeps working while it runs; progress ("Finding faces… 18 of 40") streams from the same cursor. The job can be paused, cancelled and resumed, and a restart picks up at the cursor rather than starting over — at worst the photo in flight is redone. A photo deleted mid-run is skipped and the cursor steps past it. A job starts, or resumes, when its activity is opened: the queue has no consumer while the activity is closed, so import is never slowed by inference, and an activity that has not been analysed says so instead of showing an empty tray. Rejected: analysing inline with the import (the app freezes for the length of a semester drop, and a quit loses everything), analysing lazily as photos scroll into view (the queue stays empty until the teacher has seen every photo, and a deliberate "find more photos" pass crawls), and analysis behind an explicit "analyse this activity" button (an activity with no suggestions and no explanation is indistinguishable from one where nothing matched).

## Re-analysis

When a photo's faces are replaced — a model upgrade or a manual re-scan — each old face box is matched to the new face with the best overlap (intersection-over-union above roughly 0.5) and the tag's `face_id` moves to the winner. An old face with no successor demotes its tag to a plain tag marked *was a face tag*, using the same demotion path as forgetting a child, so one rule covers every way a tag can lose its face. Rejected: demoting every face tag and re-offering the faces (the teacher re-accepts work they already did and the queue refills with faces they already answered) and pinning tagged photos to the old model (two embedding spaces in one gallery makes every score involving those photos meaningless).

## Model upgrades

A new model version invalidates every embedding, so the app rebuilds the archive rather than mixing versions. On first launch after an update it creates a job for every activity that has faces, oldest first, and shows a pausable banner ("Improving face matching — 4 of 22 activities"). Until an activity is rebuilt it contributes no references and shows "needs re-scan" in place of chips; the rebuild never deletes a tag, because re-analysis reattaches faces by overlap and demotes what it cannot find. Rejected: re-scanning per activity on request (the gallery spans activities, so a partly rebuilt gallery produces comparisons across two embedding spaces) and shipping the old model alongside the new one (the same mixed gallery, with more disk).

## Photos that cannot be read

A photo the analyser cannot decode is skipped and marked with the reason on its thumbnail; the job always runs to the end and the tray reports how many were skipped ("3 photos could not be read"), each offering a retry so a volume that was merely unmounted can be recovered. Decoding itself is not a source of "unreadable" noise: it goes through one `decode_for_inference` function, covering png/jpeg/webp/gif/bmp through the `image` crate and HEIC/HEIF through the platform image stack — the same formats the pile can display. A missing decoder is a build-time fact of the Windows port, not a runtime failure the teacher has to interpret. Rejected: stopping the job at the first bad file (one bad export blocks an activity indefinitely) and skipping silently (a gap in the queue would be indistinguishable from "no face in this photo").

## Backups

A backup carries everything except photo files *and face vectors*: tags, provenance, consent flags, face boxes, model version and job cursors are in; embeddings, gallery vectors and enrolment vectors are out. Restore therefore lands with activities marked for analysis and rebuilds the gallery through the ordinary backfill and analysis path. Every vector is derived from photos and tags, so nothing is lost — and a backup file copied to a stick or sent to a colleague never carries children's faces. Rejected: backing up everything (biometric vectors would leave the machine with every backup, outside the consent the feature is built on) and backing up only opted-in children's vectors (the same leak with a rule that is harder to state than "backups never contain faces").

## Deletions

Face data rides the deletes that already exist, through the same foreign keys that remove tags: deleting a photo removes its faces, deleting an activity removes its job, removing a student removes their gallery, enrolment and tags. The gallery simply shrinks — the cap is a maximum, not a target — and no delete gains a new confirmation step. Rejected: prompting whenever face data would be destroyed (every routine roster edit becomes a scare dialog about a feature the teacher may not use) and leaving orphan faces for a later cleanup (every scoring pass would have to defend against dangling references in the meantime). "Forget face data" stays the only deletion that asks, because it is the only one that is about privacy rather than tidying.

## Evaluation before the UI

The tagged archive is the test set: those photos already say which face belongs to which child. Before any chip, tray, job or consent screen is built, an offline harness runs the real detector and embedder over existing activities, holds out one accepted photo per child as that child's reference, and reports precision of clear matches, recall, and how often the child is among a face's top three — at the actual floor and margin. The constants are tuned on that report, and the numbers are taken back to the teacher before UI work starts. Rejected: building first and letting real use judge it (a bad floor ships as a product defect and every wrong chip spends trust the feature cannot earn back) and a twenty-photo smoke test (proves the pipeline runs, says nothing about whether the numbers are right).

The harness lives in `tools/face-eval` and reads the live database read-only. On the 2026-11-25 archive it found only twelve photos that bind one face to one child, which leaves four held-out queries: too few to certify anything. The teacher's call is to ship at the best precision the data did support — floor 0.60, margin 0.30, which reached 83% photo-level precision at 28% recall with single-photo references — and re-measure as the archive grows, since every accepted tag is a new label. The floor and margin live in one constants module so re-tuning is a one-line change.

The first pass of the harness was wrong and is worth recording: it fed sideways images (EXIF orientation ignored) and ran the detector outside its trained 640 input. Both were fixed before the constants were chosen; the app must apply EXIF orientation and letterbox detection to 640, or the shipped scores will not mean what the measurement said.

## Acceptance bar

The feature is done when a release build on the teacher's own Mac meets three numbers: a 300-photo activity analysed in under three minutes with detection and embedding together, no visible change in interaction latency while a job runs, and under 60 MB added to the installed size. The measurements are recorded beside the numbers, so a later regression can be recognised rather than debated. Rejected: judging speed by feel on a real activity (no way to tell a slow day from a regression) and shipping with no bar at all (the likeliest outcome is an app that appears to stop responding on an older machine).

## Consequences

- The bundle grows by ONNX Runtime plus the weights; the acceptance bar caps it.
- The inference path is identical on macOS and Windows. Apple's ANE is given up in exchange for portability.
- Face detection runs once per photo and its result is cached; a model version change invalidates the cache.
- Windows portability blockers outside this feature, flagged not fixed: the four ⌘-only shortcut handlers in the frontend, the macOS-only `install.sh`, the asset-protocol scope (`$HOME/**`, `/Volumes/**`), and export name sanitising that covers `/` and `:` but not `\`.
