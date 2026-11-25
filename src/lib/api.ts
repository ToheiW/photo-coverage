import { convertFileSrc, invoke } from "@tauri-apps/api/core";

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
  rosterCount: number;
  photographedCount: number;
}

export interface RosterEntry {
  studentId: number;
  name: string;
  picturePath: string | null;
  active: boolean;
  photoCount: number;
}

export interface Photo {
  id: number;
  activityId: number;
  studentIds: number[];
  path: string;
  fileName: string;
  exists: boolean;
}

export interface ActivityDetail {
  activity: ActivitySummary;
  roster: RosterEntry[];
  photos: Photo[];
}

export interface StudentHistoryEntry {
  activityId: number;
  activityName: string;
  date: string;
  photoCount: number;
  rosterCount: number;
  photographedCount: number;
  photos: Photo[];
}

export interface StudentDetail {
  student: Student;
  history: StudentHistoryEntry[];
}

export interface ActivityInput {
  name: string;
  description: string | null;
  picturePath: string | null;
  date: string;
}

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

  listActivities: () => invoke<ActivitySummary[]>("list_activities"),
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
    invoke<Photo[]>("add_photos", { activityId, paths }),
  removePhoto: (id: number) => invoke<void>("remove_photo", { id }),
  setPhotoTags: (id: number, studentIds: number[]) =>
    invoke<void>("set_photo_tags", { id, studentIds }),
  applyTagCounts: (activityId: number) =>
    invoke<number>("apply_tag_counts", { activityId }),

  copyPhotoToClipboard: (path: string) =>
    invoke<void>("copy_photo_to_clipboard", { path }),

  getLastActivityId: () => invoke<number | null>("get_last_activity_id"),
  setLastActivityId: (activityId: number) =>
    invoke<void>("set_last_activity_id", { activityId }),
};

export function assetUrl(path: string): string {
  return convertFileSrc(path);
}

export function errorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return "Something went wrong.";
}
