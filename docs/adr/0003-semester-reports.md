# Semester reports use selected photos

A semester report is a per-student selection of photos that already belong to the semester's activities. An activity carries a semester and an optional category. A student's report may hold exactly two activities from two different categories. One or more photos may be selected in each activity, and a fourth needs explicit confirmation; the report is **Ready** only when each activity contains two or three selected photos. A report uses an activity as soon as its first photo is selected and drops the activity when its last selected photo is removed.

Students stay global across semesters. Activities, and therefore report selections, are scoped to one semester; the top bar selects the semester for Activities and Reports and remembers it. "All semesters" exists for browsing activities but is not offered on Reports, because a report belongs to exactly one semester.

The categories table is seeded with English, IB, and Art. There is no category management screen: a fourth category would be a product decision, not a teacher preference.

Selections save immediately, like tagging. A per-student Done tick records sign-off and clears automatically whenever that student's selections change, including when a selected photo leaves its activity. That removal also writes a dismissible notice naming the affected students, because a report shrinking without explanation is worse than a warning.

Export writes one folder per student into a folder the teacher picks, named `Student Name Activity Name 1.jpg` in photo-pile order. Existing folders merge and files overwrite; missing source files are skipped and listed. The teacher chooses the set to export: everyone with selections, **Ready** students only, or **Done** students only.

## Consequences

- Deleting a semester is refused while it holds activities; the teacher moves or deletes them first.
- Changing an activity's semester carries its report selections along and clears Done for the affected students in both semesters.
- Changing an activity's category is refused when it would leave a student with two activities of the same category or leave an activity used in a report uncategorised.
- Existing databases keep their activities with no semester until the first launch asks for a name; nothing appears in Reports until that is answered.
- A photo may appear in several students' reports; export copies it into each folder.
