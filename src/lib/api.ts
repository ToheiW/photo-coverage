import { invoke } from "@tauri-apps/api/core";

export interface Student {
  id: number;
  name: string;
  picturePath: string | null;
  active: boolean;
}

export interface ActivitySummary {
  id: number;
  name: string;
  description: string | null;
  picturePath: string | null;
  date: string;
  semesterId: number | null;
  semesterName: string | null;
  categoryId: number | null;
  categoryName: string | null;
  rosterCount: number;
  photographedCount: number;
  missingStudents: string[];
}

export interface Semester {
  id: number;
  name: string;
  startDate: string | null;
  endDate: string | null;
  activityCount: number;
}

export interface Category {
  id: number;
  name: string;
}

export interface ReportActivity {
  activityId: number;
  name: string;
  categoryId: number;
  categoryName: string;
  photoCount: number;
}

export interface ReportStudent {
  studentId: number;
  name: string;
  picturePath: string | null;
  done: boolean;
  ready: boolean;
  activities: ReportActivity[];
  warnings: string[];
}

export interface CategoryCount {
  id: number;
  name: string;
  count: number;
}

export interface ReportStats {
  total: number;
  ready: number;
  onePhoto: number;
  done: number;
  categories: CategoryCount[];
}

export interface ReportOverview {
  semester: Semester;
  students: ReportStudent[];
  stats: ReportStats;
}

export interface ReportPhoto {
  id: number;
  path: string;
  fileName: string;
  exists: boolean;
  tagged: boolean;
  selected: boolean;
}

export interface ReportActivityPhotos {
  activityId: number;
  name: string;
  date: string;
  categoryId: number;
  categoryName: string;
  photos: ReportPhoto[];
}

export interface ReportExportStudent {
  name: string;
  copied: number;
  missing: string[];
  warnings: string[];
}

export interface ReportExportSummary {
  folder: string;
  copied: number;
  missing: string[];
  students: ReportExportStudent[];
}

export interface RosterEntry {
  studentId: number;
  name: string;
  picturePath: string | null;
  active: boolean;
  photoCount: number;
  faceTagCount: number;
}

export interface Photo {
  id: number;
  activityId: number;
  tagSources: Record<number, string>;
  path: string;
  fileName: string;
  exists: boolean;
}

export interface UnassignedPhoto {
  id: number;
  path: string;
  fileName: string;
  exists: boolean;
}

export interface FaceBox {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface FaceJob {
  status: string;
  analysed: number;
  total: number;
  unreadable: number;
  message: string | null;
  consentedChildren: number;
  needsRescan: boolean;
}

export interface FaceSuggestion {
  faceId: number;
  photoId: number;
  studentId: number;
  name: string;
  score: number;
}

export interface FaceCandidate {
  studentId: number;
  name: string;
  score: number;
}

export interface FaceQueueItem {
  faceId: number;
  photoId: number;
  box: FaceBox;
  candidates: FaceCandidate[];
}

export interface FaceActivity {
  job: FaceJob;
  suggestions: FaceSuggestion[];
  queue: FaceQueueItem[];
}

export interface FaceReferenceItem {
  faceId: number;
  photoId: number | null;
  path: string | null;
  fileName: string | null;
  enrolment: boolean;
  box: FaceBox;
}

export interface ReferenceGallery {
  consent: boolean;
  referenceCount: number;
  references: FaceReferenceItem[];
  floor: number;
}

export interface ActivityDetail {
  activity: ActivitySummary;
  exportName: string;
  roster: RosterEntry[];
  photos: Photo[];
  faces: FaceActivity;
}

export interface StudentHistoryEntry {
  activityId: number;
  activityName: string;
  date: string;
  photoCount: number;
  rosterCount: number;
  photographedCount: number;
  missingStudents: string[];
  photos: Photo[];
}

export interface StudentDetail {
  student: Student;
  history: StudentHistoryEntry[];
  face: ReferenceGallery;
}

export interface ActivityInput {
  name: string;
  description: string | null;
  picturePath: string | null;
  date: string;
  semesterId: number;
  categoryId: number | null;
}

export interface ExportOutcome {
  copied: number;
  missing: string[];
}

export interface ImportSummary {
  added: number;
  duplicatesSkipped: number;
  nonImagesSkipped: number;
  verifiedOriginals: string[];
}

export interface ImportPhotosOutcome extends ImportSummary {
  photos: Photo[];
}

export interface InboxItem {
  relativePath: string;
  path: string;
  fileName: string;
  subfolder: string | null;
  modifiedMs: number;
  sizeBytes: number;
}

export interface TriageOutcome {
  moved: number;
  duplicatesSkipped: number;
  photoIds: number[];
}

export interface BackupInfo {
  fileName: string;
  sizeBytes: number;
  modifiedMs: number;
}

export interface BackupList {
  dir: string;
  backups: BackupInfo[];
}

export type MigratedAssetKind =
  | "photo"
  | "student_picture"
  | "activity_cover"
  | "enrolment_face";

export interface MissingMigrationFile {
  kind: MigratedAssetKind;
  fileName: string;
  path: string;
}

export interface MigrationProgress {
  completed: number;
  total: number;
  migrated: number;
  missing: number;
  currentFile: string | null;
}

export interface MigrationReport {
  vaultPath: string;
  safetyBackupPath: string | null;
  photosMigrated: number;
  studentPicturesMigrated: number;
  activityCoversMigrated: number;
  enrolmentFacesMigrated: number;
  hashesBackfilled: number;
  missingFiles: MissingMigrationFile[];
}

export type VaultStatus =
  | { state: "ready"; vaultPath: string }
  | { state: "needs_setup" }
  | { state: "needs_migration"; legacyDbPath: string }
  | {
      state: "needs_migration_resume";
      vaultPath: string;
      remainingCount: number;
    }
  | { state: "missing_vault"; configuredPath: string };

export const api = {
  listStudents: () => invoke<Student[]>("list_students"),
  createStudent: (name: string, picturePath: string | null) =>
    invoke<Student>("create_student", { name, picturePath }),
  updateStudent: (
    id: number,
    name: string,
    picturePath: string | null,
    active: boolean,
  ) => invoke<void>("update_student", { id, name, picturePath, active }),
  getStudentDetail: (id: number) =>
    invoke<StudentDetail>("get_student_detail", { id }),

  listActivities: (semesterId: number | null) =>
    invoke<ActivitySummary[]>("list_activities", { semesterId }),
  getActivity: (id: number) => invoke<ActivityDetail>("get_activity", { id }),
  createActivity: (input: ActivityInput) =>
    invoke<number>("create_activity", { ...input }),
  updateActivity: (id: number, input: ActivityInput) =>
    invoke<void>("update_activity", { id, ...input }),
  deleteActivity: (id: number) => invoke<void>("delete_activity", { id }),

  setRoster: (activityId: number, studentIds: number[]) =>
    invoke<void>("set_roster", { activityId, studentIds }),
  setPhotoCount: (activityId: number, studentId: number, count: number) =>
    invoke<void>("set_photo_count", { activityId, studentId, count }),

  addPhotos: (activityId: number, paths: string[]) =>
    invoke<ImportPhotosOutcome>("add_photos", { activityId, paths }),
  trashImportOriginals: (paths: string[]) =>
    invoke<number>("trash_import_originals", { paths }),
  trashPhoto: (id: number) => invoke<void>("trash_photo", { id }),
  movePhotosToActivity: (photoIds: number[], activityId: number) =>
    invoke<number>("move_photos_to_activity", { photoIds, activityId }),
  movePhotosToUnassigned: (photoIds: number[]) =>
    invoke<number>("move_photos_to_unassigned", { photoIds }),
  setPhotoTags: (id: number, studentIds: number[]) =>
    invoke<void>("set_photo_tags", { id, studentIds }),
  applyTagCounts: (activityId: number) =>
    invoke<number>("apply_tag_counts", { activityId }),
  exportPhotos: (photoIds: number[], destination: string) =>
    invoke<ExportOutcome>("export_photos", { photoIds, destination }),
  exportCoverage: (activityId: number, destination: string) =>
    invoke<number>("export_coverage_csv", { activityId, destination }),

  copyPhotoToClipboard: (path: string) =>
    invoke<void>("copy_photo_to_clipboard", { path }),

  getFaceActivity: (activityId: number) =>
    invoke<FaceActivity>("get_face_activity", { activityId }),
  startFaceAnalysis: (activityId: number) =>
    invoke<FaceJob>("start_face_analysis", { activityId }),
  pauseFaceAnalysis: (activityId: number) =>
    invoke<FaceJob>("pause_face_analysis", { activityId }),
  cancelFaceAnalysis: (activityId: number) =>
    invoke<FaceJob>("cancel_face_analysis", { activityId }),
  retryUnreadableFaces: (activityId: number) =>
    invoke<FaceJob>("retry_unreadable_faces", { activityId }),
  acceptFace: (
    faceId: number,
    studentId: number,
    source: "chip" | "queue",
  ) => invoke<void>("accept_face", { faceId, studentId, source }),
  rejectFace: (faceId: number, studentId: number) =>
    invoke<void>("reject_face", { faceId, studentId }),
  dismissFace: (faceId: number) => invoke<void>("dismiss_face", { faceId }),
  undoFaceTags: (activityId: number) =>
    invoke<number>("undo_face_tags", { activityId }),
  getReferenceGallery: (studentId: number) =>
    invoke<ReferenceGallery>("get_reference_gallery", { studentId }),
  setFaceConsent: (studentId: number, enabled: boolean) =>
    invoke<ReferenceGallery>("set_face_consent", { studentId, enabled }),
  addEnrolmentPhoto: (studentId: number, path: string) =>
    invoke<ReferenceGallery>("add_enrolment_photo", { studentId, path }),
  removeFaceReference: (studentId: number, faceId: number) =>
    invoke<ReferenceGallery>("remove_face_reference", { studentId, faceId }),
  forgetFaceData: (studentId: number) =>
    invoke<ReferenceGallery>("forget_face_data", { studentId }),

  getLastActivityId: () => invoke<number | null>("get_last_activity_id"),
  setLastActivityId: (activityId: number) =>
    invoke<void>("set_last_activity_id", { activityId }),

  listSemesters: () => invoke<Semester[]>("list_semesters"),
  createSemester: (
    name: string,
    startDate: string | null,
    endDate: string | null,
  ) => invoke<Semester>("create_semester", { name, startDate, endDate }),
  updateSemester: (
    id: number,
    name: string,
    startDate: string | null,
    endDate: string | null,
  ) => invoke<void>("update_semester", { id, name, startDate, endDate }),
  deleteSemester: (id: number) => invoke<void>("delete_semester", { id }),
  getSelectedSemester: () =>
    invoke<string | null>("get_selected_semester"),
  setSelectedSemester: (semesterId: number | null) =>
    invoke<void>("set_selected_semester", { semesterId }),
  getOrphanActivityCount: () => invoke<number>("get_orphan_activity_count"),
  assignOrphanActivities: (name: string) =>
    invoke<Semester>("assign_orphan_activities", { name }),
  listCategories: () => invoke<Category[]>("list_categories"),

  getReportOverview: (semesterId: number) =>
    invoke<ReportOverview>("get_report_overview", { semesterId }),
  listReportPhotos: (studentId: number, semesterId: number) =>
    invoke<ReportActivityPhotos[]>("list_report_photos", {
      studentId,
      semesterId,
    }),
  selectReportPhoto: (
    studentId: number,
    photoId: number,
    allowOverLimit = false,
  ) =>
    invoke<void>("select_report_photo", {
      studentId,
      photoId,
      allowOverLimit,
    }),
  unselectReportPhoto: (studentId: number, photoId: number) =>
    invoke<void>("unselect_report_photo", { studentId, photoId }),
  setReportDone: (studentId: number, semesterId: number, done: boolean) =>
    invoke<void>("set_report_done", { studentId, semesterId, done }),
  listReportNotices: () => invoke<string[]>("list_report_notices"),
  dismissReportNotices: () => invoke<void>("dismiss_report_notices"),
  exportReports: (
    semesterId: number,
    destination: string,
    scope: "all" | "ready" | "done",
  ) =>
    invoke<ReportExportSummary>("export_reports", {
      semesterId,
      destination,
      scope,
    }),

  listBackups: () => invoke<BackupList>("list_backups"),
  backupNow: () => invoke<BackupInfo>("backup_now"),
  restoreBackup: (fileName: string) =>
    invoke<void>("restore_backup", { fileName }),

  getVaultStatus: () => invoke<VaultStatus>("get_vault_status"),
  setupVault: (path: string) => invoke<VaultStatus>("setup_vault", { path }),
  openExistingVault: (path: string) =>
    invoke<VaultStatus>("open_existing_vault", { path }),
  runVaultMigration: (path: string) =>
    invoke<MigrationReport>("run_vault_migration", { path }),
  resumeVaultMigration: () =>
    invoke<MigrationReport>("resume_vault_migration"),

  listInbox: () => invoke<InboxItem[]>("list_inbox"),
  importToInbox: (paths: string[]) =>
    invoke<ImportSummary>("import_to_inbox", { paths }),
  triageInboxToActivity: (relativePaths: string[], activityId: number) =>
    invoke<TriageOutcome>("triage_inbox_to_activity", {
      relativePaths,
      activityId,
    }),
  triageInboxToUnassigned: (relativePaths: string[]) =>
    invoke<TriageOutcome>("triage_inbox_to_unassigned", { relativePaths }),
  trashInboxItems: (relativePaths: string[]) =>
    invoke<number>("trash_inbox_items", { relativePaths }),
  takePendingDockDrops: () => invoke<string[]>("take_pending_dock_drops"),

  listUnassignedPhotos: () =>
    invoke<UnassignedPhoto[]>("list_unassigned_photos"),
  assignPhotosToActivity: (photoIds: number[], activityId: number) =>
    invoke<number>("assign_photos_to_activity", { photoIds, activityId }),
  trashPhotos: (photoIds: number[]) =>
    invoke<number>("trash_photos", { photoIds }),
};

/// Photos are served by the app itself so HEIC can be converted on the way to
/// the webview; see src-tauri/src/preview.rs.
export function mediaUrl(path: string): string {
  return `preview://localhost/?p=${encodeURIComponent(path)}`;
}

export function errorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return "Something went wrong.";
}
