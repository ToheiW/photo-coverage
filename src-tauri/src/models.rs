use serde::Serialize;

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
pub struct ActivitySummary {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub picture_path: Option<String>,
    pub date: String,
    pub roster_count: i64,
    pub photographed_count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RosterEntry {
    pub student_id: i64,
    pub name: String,
    pub picture_path: Option<String>,
    pub active: bool,
    pub photo_count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Photo {
    pub id: i64,
    pub activity_id: i64,
    pub student_ids: Vec<i64>,
    pub path: String,
    pub file_name: String,
    pub exists: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityDetail {
    pub activity: ActivitySummary,
    pub roster: Vec<RosterEntry>,
    pub photos: Vec<Photo>,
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
    pub photos: Vec<Photo>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudentDetail {
    pub student: Student,
    pub history: Vec<StudentHistoryEntry>,
}
