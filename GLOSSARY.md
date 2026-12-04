# Photo Coverage

A single-teacher app that records which students have been photographed at each school activity, so gaps are easy to find.

## Language

**Roster**:
The snapshot of students attached to one activity, with one manual photo count per student.
_Avoid_: list, attendees, class

**Photographed**:
A roster row whose photo count is above zero. Set by hand; a row can be photographed with no photo files attached, and can carry face tags while its count stays zero.
_Avoid_: covered, ticked, checked, done

**Coverage**:
How many roster rows are photographed compared with the roster size, e.g. "14 of 18 photographed".
_Avoid_: progress, completion, percentage

**Backup**:
A standalone copy of the whole database as it stood at one moment, written to a folder the teacher can open. Never includes photo files or face vectors.
_Avoid_: export, dump, copy

**Restore**:
Replacing the live database with the contents of a chosen backup, after first saving the current data as a fresh backup.
_Avoid_: rollback, revert, import

**Semester**:
A named period, e.g. "Spring 2026", with optional start and end dates. Activities belong to exactly one semester; students do not. The top bar selects which semester the app shows.
_Avoid_: term, year, class

**Category**:
An optional label on an activity, from the fixed set English, IB, and Art. Uncategorised activities never appear in Reports.
_Avoid_: subject, report type

**Report selection**:
The set of photos selected for a student's semester report. A photo is selected once it has been added to that student's report.
_Avoid_: chosen photos, pick, export set, shortlist

**Report activity**:
An activity with at least one selected photo in a student's report. A report holds two activities from different **Categories**, and photos are numbered in each activity's pile order.
_Avoid_: item, entry

**Used**:
The Reports card that lists activities with at least one use in the current **Semester** and names the students who use each activity. Each active student contributes one use when the activity is a **Report activity** in their report.
_Avoid_: chosen activities, tracker, participation list

**Done**:
The teacher's sign-off that one student's semester report has been reviewed. It clears by itself whenever that student's selections change.
_Avoid_: complete, finished, locked

**Ready**:
A student's semester report with exactly two **Report activities** from different **Categories**, each containing two or three selected photos.
_Avoid_: completed, rule-satisfied, complete

**Report export**:
One folder per student, named `Student Name Activity Name 1.jpg`, written into a folder the teacher picks. Photo files are copied; the database keeps only paths.
_Avoid_: download, publish

**Face**:
A detected face box inside one photo, with an embedding and the model version that produced it. Re-analysis replaces a photo's faces.
_Avoid_: head, portrait, detection

**Face tag**:
A photo tag that names one face. Only face tags are gallery material; a tag without a face counts exactly as before but teaches the matcher nothing. When its face disappears (forget, or a re-analysis that finds nothing in its place) it is demoted to a plain tag marked _was a face tag_.
_Avoid_: label, assignment

**Reference gallery**:
The faces one child has taught the matcher: every accepted face tag, deduplicated and capped. It is the only thing suggestions are scored against.
_Avoid_: training set, profile, model

**Enrolment face**:
A face added directly to a child's **Reference gallery** from a chosen photo, whose managed copy lives inside the **Vault** and is removed on **Forget face data**.
_Avoid_: profile photo, training photo

**Similarity score**:
A numeric comparison between a face and a child's **Reference gallery** that measures resemblance, not the probability that the child is the correct match.
_Avoid_: match percentage, confidence, probability

**Clear match**:
A face whose best candidate clears the similarity floor and beats the best candidate for every other child by the margin. Only a clear match may show a suggestion chip.
_Avoid_: confident hit, strong guess

**Suggestion chip**:
The child's name shown under a photo thumbnail for a clear match. Clicking it accepts; it is never applied by itself.
_Avoid_: badge, pill, auto-tag

**Queue tray**:
The strip inside an activity that names the next undecided face from the review queue and jumps the pile to its photo.
_Avoid_: inbox panel, sidebar

**Review queue**:
Faces with at least one candidate above the similarity floor that are not clear matches. Each waits for accept, reject or "not on this roster"; a rejected pairing removes that child from the face and leaves the face queued.
_Avoid_: inbox, triage, suggestions list

**Analysis job**:
The resumable background pass that detects and scores faces for one activity, tracked by a cursor of the last fully analysed photo. Pausing or quitting resumes from the cursor; the photo in flight is redone.
_Avoid_: scan, batch, task, worker

**Rebuild**:
The automatic, resumable re-analysis of every activity after the model version changes. Nothing is scored against a half-rebuilt gallery: activities still waiting show "needs re-scan" and contribute no references.
_Avoid_: upgrade, migration, re-index

**Forget face data**:
Deleting one child's biometrics — gallery, retained embeddings, enrolment faces and the `face_id` on their tags. Their tags survive as plain tags marked *was a face tag*, and coverage never moves.
_Avoid_: erase, purge, wipe

**Live database**:
The single database the app reads and writes while running; the source of truth that a restore replaces.

**Vault**:
The single folder the teacher chooses to hold the **Live database**, the **Inbox**, and all managed photos owned by the app.
_Avoid_: library, workspace, data folder

**Inbox**:
The staging area inside the **Vault** holding newly dropped photos that have not been reviewed yet. Files stay out of the **Live database** until filed to an activity or **Unassigned**, or discarded.
_Avoid_: queue, review queue, import folder, unsorted

**Unassigned**:
Managed photos inside the **Vault** that have been filed out of the **Inbox** without an activity. They carry no student tags, face data, or **Report selections** until assigned to an activity.
_Avoid_: unfiled, unsorted, loose, pool, inbox

**Snapshot**:
The act of writing a backup at a point in time. A backup is the file; a snapshot is the act.
_Avoid_: save, sync
