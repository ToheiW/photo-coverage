use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Student {
    pub id: i64,
    pub name: String,
    pub picture_path: Option<String>,
    pub active: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Semester {
    pub id: i64,
    pub name: String,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub activity_count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: i64,
    pub name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivitySummary {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub picture_path: Option<String>,
    pub date: String,
    pub semester_id: Option<i64>,
    pub semester_name: Option<String>,
    pub category_id: Option<i64>,
    pub category_name: Option<String>,
    pub roster_count: i64,
    pub photographed_count: i64,
    pub missing_students: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RosterEntry {
    pub student_id: i64,
    pub name: String,
    pub picture_path: Option<String>,
    pub active: bool,
    pub photo_count: i64,
    pub face_tag_count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Photo {
    pub id: i64,
    pub activity_id: i64,
    pub tag_sources: BTreeMap<i64, String>,
    pub path: String,
    pub file_name: String,
    pub exists: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnassignedPhoto {
    pub id: i64,
    pub path: String,
    pub file_name: String,
    pub exists: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityDetail {
    pub activity: ActivitySummary,
    pub export_name: String,
    pub roster: Vec<RosterEntry>,
    pub photos: Vec<Photo>,
    pub faces: FaceActivity,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudentHistoryEntry {
    pub activity_id: i64,
    pub activity_name: String,
    pub date: String,
    pub photo_count: i64,
    pub roster_count: i64,
    pub photographed_count: i64,
    pub missing_students: Vec<String>,
    pub photos: Vec<Photo>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudentDetail {
    pub student: Student,
    pub history: Vec<StudentHistoryEntry>,
    pub face: ReferenceGallery,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportActivity {
    pub activity_id: i64,
    pub name: String,
    pub category_id: i64,
    pub category_name: String,
    pub photo_count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportStudent {
    pub student_id: i64,
    pub name: String,
    pub picture_path: Option<String>,
    pub done: bool,
    pub ready: bool,
    pub activities: Vec<ReportActivity>,
    pub warnings: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryCount {
    pub id: i64,
    pub name: String,
    pub count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportStats {
    pub total: i64,
    pub ready: i64,
    pub one_photo: i64,
    pub done: i64,
    pub categories: Vec<CategoryCount>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportOverview {
    pub semester: Semester,
    pub students: Vec<ReportStudent>,
    pub stats: ReportStats,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportPhoto {
    pub id: i64,
    pub path: String,
    pub file_name: String,
    pub exists: bool,
    pub tagged: bool,
    pub selected: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportActivityPhotos {
    pub activity_id: i64,
    pub name: String,
    pub date: String,
    pub category_id: i64,
    pub category_name: String,
    pub photos: Vec<ReportPhoto>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportExportStudent {
    pub name: String,
    pub copied: i64,
    pub missing: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportExportSummary {
    pub folder: String,
    pub copied: i64,
    pub missing: Vec<String>,
    pub students: Vec<ReportExportStudent>,
}

#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub struct FaceBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FaceJob {
    pub status: String,
    pub analysed: i64,
    pub total: i64,
    pub unreadable: i64,
    pub message: Option<String>,
    pub consented_children: i64,
    pub needs_rescan: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FaceSuggestion {
    pub face_id: i64,
    pub photo_id: i64,
    pub student_id: i64,
    pub name: String,
    pub score: f32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FaceCandidate {
    pub student_id: i64,
    pub name: String,
    pub score: f32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FaceQueueItem {
    pub face_id: i64,
    pub photo_id: i64,
    #[serde(rename = "box")]
    pub box_: FaceBox,
    pub candidates: Vec<FaceCandidate>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FaceActivity {
    pub job: FaceJob,
    pub suggestions: Vec<FaceSuggestion>,
    pub queue: Vec<FaceQueueItem>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FaceReferenceItem {
    pub face_id: i64,
    pub photo_id: Option<i64>,
    pub path: Option<String>,
    pub file_name: Option<String>,
    pub enrolment: bool,
    #[serde(rename = "box")]
    pub box_: FaceBox,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceGallery {
    pub consent: bool,
    pub reference_count: i64,
    pub references: Vec<FaceReferenceItem>,
    pub floor: f32,
}
