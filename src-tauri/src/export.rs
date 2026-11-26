use std::fs;
use std::path::{Path, PathBuf};

/// Result of copying a batch of photos into a folder.
pub struct Outcome {
    pub copied: usize,
    pub missing: Vec<String>,
}

/// Copies each source into `destination`, keeping its original file name.
/// Colliding names get a `-2`, `-3`, … suffix before the extension. Sources
/// that no longer exist are reported instead of failing the whole batch.
pub fn copy_into(destination: &Path, sources: &[PathBuf]) -> std::io::Result<Outcome> {
    let mut copied = 0;
    let mut missing = Vec::new();

    for source in sources {
        if !source.is_file() {
            missing.push(display_name(source));
            continue;
        }
        let file_name = source
            .file_name()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("photo"));
        fs::copy(source, unique_target(destination, &file_name))?;
        copied += 1;
    }

    Ok(Outcome { copied, missing })
}

fn unique_target(directory: &Path, file_name: &Path) -> PathBuf {
    let candidate = directory.join(file_name);
    if !candidate.exists() {
        return candidate;
    }

    let stem = file_name
        .file_stem()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_default();
    let extension = file_name
        .extension()
        .map(|value| value.to_string_lossy().into_owned());

    let mut suffix = 2;
    loop {
        let name = match &extension {
            Some(extension) => format!("{stem}-{suffix}.{extension}"),
            None => format!("{stem}-{suffix}"),
        };
        let candidate = directory.join(name);
        if !candidate.exists() {
            return candidate;
        }
        suffix += 1;
    }
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// Replaces characters that are not accepted in a file or folder name.
/// Dot-only names are rejected so joining them cannot leave the destination.
pub fn safe_name(value: &str) -> String {
    let cleaned: String = value
        .chars()
        .map(|character| {
            if "/\\:*?\"<>|".contains(character) {
                '-'
            } else {
                character
            }
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() || trimmed.chars().all(|character| character == '.') {
        "Untitled".to_string()
    } else {
        trimmed.to_string()
    }
}

/// One student's report export entry: everything the copy and the summary
/// need, so nothing is ever matched by position.
pub struct ReportStudentFiles {
    /// The display name, as the summary reports it.
    pub name: String,
    /// The folder name, already sanitised by the caller.
    pub folder: String,
    pub files: Vec<(PathBuf, String)>,
    pub warnings: Vec<String>,
}

pub struct ReportStudentResult {
    pub name: String,
    pub copied: i64,
    pub missing: Vec<String>,
    pub warnings: Vec<String>,
}

/// Writes one folder per student into `destination`, merging with anything
/// already there. Files are overwritten by name; missing sources are reported.
/// Each result carries its own warnings back out.
pub fn copy_reports(
    destination: &Path,
    students: Vec<ReportStudentFiles>,
) -> std::io::Result<Vec<ReportStudentResult>> {
    let mut results = Vec::new();
    for student in students {
        let folder = destination.join(&student.folder);
        fs::create_dir_all(&folder)?;

        let mut copied = 0;
        let mut missing = Vec::new();
        for (source, file_name) in &student.files {
            if !source.is_file() {
                missing.push(file_name.clone());
                continue;
            }
            fs::copy(source, folder.join(file_name))?;
            copied += 1;
        }

        results.push(ReportStudentResult {
            name: student.name,
            copied,
            missing,
            warnings: student.warnings,
        });
    }
    Ok(results)
}

/// One roster row as it appears in the coverage export.
pub struct CoverageRow {
    pub student: String,
    pub photos: i64,
    pub photographed: bool,
}

/// Serialises roster rows as CSV with a header row.
pub fn coverage_csv(rows: &[CoverageRow]) -> String {
    let mut out = String::from("Student,Photos,Photographed\n");
    for row in rows {
        out.push_str(&csv_field(&row.student));
        out.push(',');
        out.push_str(&row.photos.to_string());
        out.push(',');
        out.push_str(if row.photographed { "Yes" } else { "No" });
        out.push('\n');
    }
    out
}

fn csv_field(value: &str) -> String {
    let needs_quotes = value.contains(',')
        || value.contains('"')
        || value.contains('\n')
        || value.contains('\r')
        || value.trim() != value;
    if needs_quotes {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "checklist-export-{}-{label}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn copies_files_and_suffixes_name_collisions() {
        let root = scratch_dir("collisions");
        let destination = root.join("out");
        fs::create_dir_all(&destination).unwrap();

        let sources = ["a", "b", "c"].map(|label| {
            let folder = root.join(label);
            fs::create_dir_all(&folder).unwrap();
            let path = folder.join("photo.jpg");
            fs::write(&path, label).unwrap();
            path
        });

        let outcome = copy_into(&destination, &sources).unwrap();

        assert_eq!(outcome.copied, 3);
        assert!(outcome.missing.is_empty());
        assert_eq!(
            fs::read_to_string(destination.join("photo.jpg")).unwrap(),
            "a"
        );
        assert_eq!(
            fs::read_to_string(destination.join("photo-2.jpg")).unwrap(),
            "b"
        );
        assert_eq!(
            fs::read_to_string(destination.join("photo-3.jpg")).unwrap(),
            "c"
        );

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn keeps_existing_files_and_reports_missing_sources() {
        let root = scratch_dir("existing");
        let destination = root.join("out");
        fs::create_dir_all(&destination).unwrap();
        fs::write(destination.join("photo.jpg"), "existing").unwrap();

        let source = root.join("photo.jpg");
        fs::write(&source, "new").unwrap();
        let vanished = root.join("gone.jpg");

        let outcome = copy_into(&destination, &[source, vanished]).unwrap();

        assert_eq!(outcome.copied, 1);
        assert_eq!(outcome.missing, vec!["gone.jpg".to_string()]);
        assert_eq!(
            fs::read_to_string(destination.join("photo.jpg")).unwrap(),
            "existing"
        );
        assert_eq!(
            fs::read_to_string(destination.join("photo-2.jpg")).unwrap(),
            "new"
        );

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn coverage_csv_has_a_header_and_yes_no_values() {
        let rows = vec![
            CoverageRow {
                student: "Ada Lovelace".to_string(),
                photos: 3,
                photographed: true,
            },
            CoverageRow {
                student: "Grace Hopper".to_string(),
                photos: 0,
                photographed: false,
            },
        ];

        assert_eq!(
            coverage_csv(&rows),
            "Student,Photos,Photographed\nAda Lovelace,3,Yes\nGrace Hopper,0,No\n",
        );
    }

    #[test]
    fn coverage_csv_quotes_awkward_names() {
        let rows = vec![
            CoverageRow {
                student: "Hopper, Grace".to_string(),
                photos: 1,
                photographed: true,
            },
            CoverageRow {
                student: "Ada \"The Countess\"".to_string(),
                photos: 2,
                photographed: true,
            },
        ];

        let csv = coverage_csv(&rows);
        assert!(csv.contains("\"Hopper, Grace\",1,Yes\n"));
        assert!(csv.contains("\"Ada \"\"The Countess\"\"\",2,Yes\n"));
    }

    #[test]
    fn report_results_carry_their_own_warnings() {
        let root = scratch_dir("report-warnings");
        let destination = root.join("out");
        fs::create_dir_all(&destination).unwrap();

        let source = root.join("photo.jpg");
        fs::write(&source, "x").unwrap();

        let students = vec![
            ReportStudentFiles {
                name: "Ada".to_string(),
                folder: "Ada".to_string(),
                files: vec![(source.clone(), "Ada Poems 1.jpg".to_string())],
                warnings: vec!["1 photo in “Poems”".to_string()],
            },
            ReportStudentFiles {
                name: "Grace".to_string(),
                folder: "Grace".to_string(),
                files: vec![],
                warnings: vec!["4 photos in “Inquiry”".to_string()],
            },
        ];

        let results = copy_reports(&destination, students).unwrap();

        assert_eq!(results[0].name, "Ada");
        assert_eq!(results[0].warnings, vec!["1 photo in “Poems”".to_string()]);
        assert!(destination.join("Ada").join("Ada Poems 1.jpg").is_file());
        assert_eq!(results[1].name, "Grace");
        assert_eq!(
            results[1].warnings,
            vec!["4 photos in “Inquiry”".to_string()]
        );

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn safe_names_replace_path_characters() {
        assert_eq!(safe_name("Ada / Grace: 2026"), "Ada - Grace- 2026");
        assert_eq!(safe_name("   "), "Untitled");
    }

    #[test]
    fn safe_names_reject_dot_only_names() {
        assert_eq!(safe_name("."), "Untitled");
        assert_eq!(safe_name(".."), "Untitled");
        assert_eq!(safe_name("..."), "Untitled");
    }
}
