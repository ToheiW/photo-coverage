# Derive analysis progress instead of storing it

An analysis job's progress is a function of two things it already has: the cursor photo it has reached, and the photos currently in the activity. A job is finished when nothing newer than the cursor remains. The job row used to store `total` and `analysed` beside the cursor, written by the analysis starter and again by the worker on every photo, and read by nobody — a second truth that could disagree with the photos table and did disagree whenever a finished activity received new photos.

Progress is therefore computed where a job is loaded, and the stored columns are dropped in a schema migration. The "a finished job must restart when photos arrive later" rule stays, now expressed against the derived numbers.

## Consequences

- Loading a job costs two small counting queries over the activity's photos, which is cheaper than the writes it replaces.
- Existing databases migrate by dropping the columns; no data is lost, because the columns held nothing that the photos do not.
- The front end no longer compares analysed counts with the photo list it holds; it trusts the job payload.
