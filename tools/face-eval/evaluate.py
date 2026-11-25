#!/usr/bin/env python3
"""Offline evaluation of face-tagging suggestions on the existing tagged archive.

Reads the live database read-only. For each child one accepted face is held out
as that child's only reference; every other unambiguously labelled face is a
query. Reports clear-match precision, recall and top-3 at a sweep of floors and
margins, plus detector coverage.

A face is only used as a label when its photo has exactly one detected face and
exactly one tag: with several faces or several tags the archive does not say
which face belongs to which child.
"""

import argparse
import json
import sqlite3
import statistics
import subprocess
import sys
from pathlib import Path

import cv2
import numpy as np
from PIL import Image, ImageOps

DETECT_SIDE = 640
DETECT_SCORE = 0.6
NMS = 0.3
MAX_SIDE = 1600
MIN_REF_WIDTH = 80
MIN_REF_SCORE = 0.80


def load_rows(db_path: Path):
    conn = sqlite3.connect(f"file:{db_path}?mode=ro", uri=True)
    rows = conn.execute(
        "SELECT p.id, p.path, GROUP_CONCAT(pt.student_id) "
        "FROM photos p LEFT JOIN photo_tags pt ON pt.photo_id = p.id "
        "GROUP BY p.id"
    ).fetchall()
    names = dict(conn.execute("SELECT id, name FROM students").fetchall())
    conn.close()
    return rows, names


CACHE = Path("/tmp/face-eval/cache")


def decoded_path(path: str) -> Path:
    """OpenCV cannot read HEIC; macOS decodes it through the platform stack."""
    source = Path(path)
    if source.suffix.lower() not in {".heic", ".heif"}:
        return source
    CACHE.mkdir(parents=True, exist_ok=True)
    target = CACHE / f"{source.stem}-{int(source.stat().st_mtime)}.jpg"
    if not target.exists():
        subprocess.run(
            ["sips", "-s", "format", "jpeg", str(source), "--out", str(target)],
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
    return target


def read_image(path: str):
    source = decoded_path(path)
    with Image.open(source) as opened:
        upright = ImageOps.exif_transpose(opened).convert("RGB")
        image = cv2.cvtColor(np.array(upright), cv2.COLOR_RGB2BGR)
    h, w = image.shape[:2]
    scale = MAX_SIDE / max(h, w)
    if scale < 1.0:
        image = cv2.resize(image, (int(w * scale), int(h * scale)), interpolation=cv2.INTER_AREA)
    return image


def detect(detector, image):
    """YuNet is trained at 640x640: letterbox, then map boxes back."""
    h, w = image.shape[:2]
    scale = min(1.0, DETECT_SIDE / max(h, w))
    small = cv2.resize(image, (max(1, int(w * scale)), max(1, int(h * scale))))
    canvas = cv2.copyMakeBorder(
        small,
        0,
        DETECT_SIDE - small.shape[0],
        0,
        DETECT_SIDE - small.shape[1],
        cv2.BORDER_CONSTANT,
        value=(0, 0, 0),
    )
    detector.setInputSize((DETECT_SIDE, DETECT_SIDE))
    _, faces = detector.detect(canvas)
    if faces is None:
        return []
    faces = faces.copy()
    faces[:, :14] /= scale
    return faces


def embed(detector, recogniser, image):
    faces = detect(detector, image)
    vectors = []
    for face in faces:
        aligned = recogniser.alignCrop(image, face)
        feature = recogniser.feature(aligned).flatten().astype(np.float32)
        vectors.append((face, feature / np.linalg.norm(feature)))
    return vectors


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--db", default=str(Path.home() / "Library/Application Support/com.scottjenkins.checklist/checklist.db"))
    parser.add_argument("--models", default=str(Path(__file__).resolve().parent / "models"))
    parser.add_argument("--json", default="")
    args = parser.parse_args()

    models = Path(args.models)
    detector = cv2.FaceDetectorYN.create(str(models / "yunet.onnx"), "", (320, 320), DETECT_SCORE, NMS, 5000)
    recogniser = cv2.FaceRecognizerSF.create(str(models / "sface.onnx"), "")

    rows, names = load_rows(Path(args.db))

    photos = []
    unreadable = []
    for photo_id, path, tag_ids in rows:
        image = read_image(path)
        if image is None:
            unreadable.append(path)
            continue
        faces = embed(detector, recogniser, image)
        tags = [int(t) for t in tag_ids.split(",")] if tag_ids else []
        photos.append({"id": photo_id, "path": path, "faces": faces, "tags": tags})

    labelled = [p for p in photos if len(p["faces"]) == 1 and len(p["tags"]) == 1]
    ambiguous = [p for p in photos if len(p["tags"]) == 1 and len(p["faces"]) > 1]
    missed = [p for p in photos if len(p["tags"]) == 1 and len(p["faces"]) == 0]
    unlabelled = [p for p in photos if len(p["faces"]) == 1 and not p["tags"]]

    # One reference per child: the largest, highest-scoring labelled face.
    references = {}
    reference_photo = {}
    for photo in labelled:
        child = photo["tags"][0]
        face = photo["faces"][0][0]
        key = (float(face[2] * face[3]), float(face[14]))
        if key[1] < MIN_REF_SCORE or float(face[2]) < MIN_REF_WIDTH:
            continue
        if child not in references or key > references[child][0]:
            references[child] = (key, photo["faces"][0][1])
            reference_photo[child] = photo["id"]

    queries = [
        p for p in labelled
        if reference_photo.get(p["tags"][0]) != p["id"] and p["tags"][0] in references
    ]

    def score(feature):
        sims = {child: float(np.dot(feature, ref[1])) for child, ref in references.items()}
        ranked = sorted(sims.items(), key=lambda item: -item[1])
        return ranked, sims

    rows_out = []
    top1 = 0
    top3 = 0
    true_scores = []
    wrong_scores = []
    for photo in queries:
        true_child = photo["tags"][0]
        ranked, sims = score(photo["faces"][0][1])
        ordered = [child for child, _ in ranked]
        top1 += ordered[0] == true_child
        top3 += true_child in ordered[:3]
        true_scores.append(sims[true_child])
        wrongs = [value for child, value in sims.items() if child != true_child]
        wrong_scores.append(max(wrongs) if wrongs else 0.0)
        rows_out.append({
            "photo": photo["id"],
            "true": true_child,
            "ranked": ranked,
        })

    # Photo level. The archive tags a photo, not a face, so the only thing the
    # labels can say is "this child appears somewhere in this photo". A child
    # counts as found when their best face clears the floor and the margin.
    photo_pairs = []
    for photo in photos:
        if not photo["faces"]:
            continue
        per_child = {
            child: max(float(np.dot(feature, ref[1])) for _, feature in photo["faces"])
            for child, ref in references.items()
        }
        marked = [child for child in photo["tags"] if child in per_child]
        photo_pairs.append({
            "photo": photo["id"],
            "tags": photo["tags"],
            "referenced_tags": marked,
            "sims": per_child,
            "faces": len(photo["faces"]),
        })

    positives = sum(len(p["referenced_tags"]) for p in photo_pairs)
    negatives = sum(1 for p in photo_pairs for child in p["sims"] if child not in p["tags"])
    positive_scores = [p["sims"][child] for p in photo_pairs for child in p["referenced_tags"]]
    negative_scores = [value for p in photo_pairs for child, value in p["sims"].items() if child not in p["tags"]]

    def quantile(values, q):
        return float(np.quantile(values, q)) if values else None

    photo_sweep = []
    for floor in [round(0.20 + 0.02 * i, 2) for i in range(0, 21)]:
        for margin in [round(0.02 * i, 2) for i in range(0, 16)]:
            chips = correct = found = 0
            for photo in photo_pairs:
                ranked = sorted(photo["sims"].items(), key=lambda item: -item[1])
                for child, value in ranked:
                    best_other = max((other for other, _ in ranked if other != child), default=None)
                    rival = photo["sims"][best_other] if best_other is not None else 0.0
                    if value >= floor and value - rival >= margin:
                        chips += 1
                        correct += child in photo["tags"]
                        found += child in photo["tags"]
            photo_sweep.append({
                "floor": floor,
                "margin": margin,
                "chips": chips,
                "correct": correct,
                "precision": correct / chips if chips else None,
                "recall": found / positives if positives else None,
            })

    sweep = []
    for floor in [round(0.20 + 0.02 * i, 2) for i in range(0, 21)]:
        for margin in [round(0.02 * i, 2) for i in range(0, 16)]:
            chips = correct = 0
            for row in rows_out:
                true_child = row["true"]
                ranked = row["ranked"]
                best_child, best = ranked[0]
                rival = next((value for child, value in ranked if child != best_child), 0.0)
                if best >= floor and best - rival >= margin:
                    chips += 1
                    correct += best_child == true_child
            sweep.append({
                "floor": floor,
                "margin": margin,
                "chips": chips,
                "correct": correct,
                "precision": correct / chips if chips else None,
                "recall": correct / len(rows_out) if rows_out else None,
            })

    def pick(min_precision):
        eligible = [s for s in sweep if s["chips"] >= 5 and (s["precision"] or 0) >= min_precision]
        if not eligible:
            return None
        return max(eligible, key=lambda s: (s["correct"], s["floor"] + s["margin"]))

    # Unlabelled single-face photos would produce chips the teacher never made.
    stray = []
    for photo in unlabelled:
        ranked, _ = score(photo["faces"][0][1])
        stray.append({"photo": photo["id"], "top": ranked[0], "second": ranked[1] if len(ranked) > 1 else None})

    photo_top1_hits = sum(
        1 for photo in photo_pairs
        if photo["referenced_tags"]
        and max(photo["sims"].items(), key=lambda item: item[1])[0] in photo["tags"]
    )
    photo_top1_total = sum(1 for photo in photo_pairs if photo["referenced_tags"])

    def pick_photo(min_precision):
        eligible = [s for s in photo_sweep if s["chips"] >= 10 and (s["precision"] or 0) >= min_precision]
        if not eligible:
            return None
        return max(eligible, key=lambda s: (s["correct"], s["floor"] + s["margin"]))

    result = {
        "photos": len(photos),
        "unreadable": len(unreadable),
        "labelled": len(labelled),
        "ambiguous_single_tag_multi_face": len(ambiguous),
        "detector_misses_on_tagged_photos": len(missed),
        "single_face_untagged": len(unlabelled),
        "children": len(names),
        "children_with_reference": len(references),
        "queries": len(rows_out),
        "top1": top1,
        "top3": top3,
        "top3_within_labelled": len(labelled),
        "median_similarity_true_child": statistics.median(true_scores) if true_scores else None,
        "median_similarity_best_wrong_child": statistics.median(wrong_scores) if wrong_scores else None,
        "picked_99": pick(0.99),
        "picked_95": pick(0.95),
        "sweep": sweep,
        "photo_positives": positives,
        "photo_negatives": negatives,
        "photo_positive_quantiles": [quantile(positive_scores, q) for q in (0.1, 0.5, 0.9)],
        "photo_negative_quantiles": [quantile(negative_scores, q) for q in (0.1, 0.5, 0.9)],
        "photo_top1": photo_top1_hits,
        "photo_top1_total": photo_top1_total,
        "photo_picked_99": pick_photo(0.99),
        "photo_picked_95": pick_photo(0.95),
        "photo_sweep": photo_sweep,
        "stray_chips": [s for s in stray if s["top"][1] >= 0.40],
        "failures": [r for r in rows_out if r["ranked"][0][0] != r["true"]],
        "unreadable_paths": unreadable,
    }

    if args.json:
        Path(args.json).write_text(json.dumps(result, indent=2))

    def pct(part, whole):
        return f"{part}/{whole} ({100 * part / whole:.0f}%)" if whole else f"{part}/0"

    print(f"photos analysed: {len(photos)}  unreadable: {len(unreadable)}")
    print(f"children: {len(names)}  with a usable reference: {len(references)}")
    print(f"labelled faces (one face, one tag): {len(labelled)}")
    print(f"  queries after holding out a reference: {len(rows_out)}")
    print(f"  ambiguous (one tag, several faces, excluded): {len(ambiguous)}")
    print(f"  detector found nothing on a tagged photo: {len(missed)}")
    print(f"  single face with no tag (possible missed tags): {len(unlabelled)}")
    print(f"top-1: {pct(top1, len(rows_out))}")
    print(f"top-3: {pct(top3, len(rows_out))}")
    if true_scores:
        print(f"median similarity, true child: {statistics.median(true_scores):.3f}")
        print(f"median similarity, best wrong child: {statistics.median(wrong_scores):.3f}")
    for label in ("picked_99", "picked_95"):
        picked = result[label]
        if picked:
            print(
                f"{label}: floor {picked['floor']:.2f} margin {picked['margin']:.2f} -> "
                f"{picked['chips']} chips, precision {picked['precision']:.2f}, "
                f"recall {picked['recall']:.2f}"
            )
        else:
            print(f"{label}: no configuration reached that precision")

    print()
    print(f"photo level (child appears somewhere in the photo): {positives} positives, {negatives} negatives")
    if positive_scores:
        q = result["photo_positive_quantiles"]
        print(f"  similarity, tagged pair p10/p50/p90: {q[0]:.3f} / {q[1]:.3f} / {q[2]:.3f}")
    if negative_scores:
        q = result["photo_negative_quantiles"]
        print(f"  similarity, untagged pair p10/p50/p90: {q[0]:.3f} / {q[1]:.3f} / {q[2]:.3f}")
    print(f"  best child is tagged: {pct(photo_top1_hits, photo_top1_total)}")
    for label in ("photo_picked_99", "photo_picked_95"):
        picked = result[label]
        if picked:
            print(
                f"  {label}: floor {picked['floor']:.2f} margin {picked['margin']:.2f} -> "
                f"{picked['chips']} chips, precision {picked['precision']:.2f}, "
                f"recall {picked['recall']:.2f}"
            )
        else:
            print(f"  {label}: no configuration reached that precision")
    if result["stray_chips"]:
        print("single-face photos with no tag that would show a chip:")
        for stray in result["stray_chips"]:
            print(f"  photo {stray['photo']}: {names.get(stray['top'][0], stray['top'][0])} at {stray['top'][1]:.3f}")
    if result["failures"]:
        print("top-1 failures:")
        for failure in result["failures"]:
            print(f"  photo {failure['photo']}: true {names.get(failure['true'], failure['true'])}, "
                  f"said {names.get(failure['ranked'][0][0], failure['ranked'][0][0])} at {failure['ranked'][0][1]:.3f}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
