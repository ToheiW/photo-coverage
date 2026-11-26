use super::geometry::{align, frontal, sharpness};
use super::{DETECT_NMS, DETECT_SCORE, DETECT_SIDE, MAX_FACES, MAX_SIDE, TEMPLATE};
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{ImageDecoder, RgbImage};
use ort::session::Session;
use ort::value::Tensor;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static ENVIRONMENT: OnceLock<ort::environment::Environment> = OnceLock::new();

fn environment() -> Result<&'static ort::environment::Environment, String> {
    if let Some(environment) = ENVIRONMENT.get() {
        return Ok(environment);
    }
    let built = ort::init()
        .with_execution_providers([ort::ep::CPU::default().build()])
        .build()
        .map_err(|error| format!("Could not start the face engine: {error}"))?;
    let _ = ENVIRONMENT.set(built);
    ENVIRONMENT
        .get()
        .ok_or_else(|| "Could not start the face engine.".to_string())
}

pub struct Engine {
    detector: Session,
    embedder: Session,
}

pub struct DetectedFace {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub score: f32,
    pub embedding: Vec<f32>,
    pub sharpness: f32,
    pub frontal: bool,
    pub landmarks: [[f32; 2]; 5],
}

pub struct AnalysedPhoto {
    pub width: u32,
    pub height: u32,
    pub faces: Vec<DetectedFace>,
}

impl Engine {
    pub fn new(models_dir: &Path) -> Result<Self, String> {
        let environment = environment()?;
        let cpu = ort::ep::CPU::default().build();
        let detector = Session::builder(environment)
            .map_err(|error| format!("Could not prepare the detector: {error}"))?
            .with_execution_providers([cpu.clone()])
            .map_err(|error| format!("Could not prepare the detector: {error}"))?
            .commit_from_file(models_dir.join("yunet.onnx"))
            .map_err(|error| format!("Could not open the face detector: {error}"))?;
        let embedder = Session::builder(environment)
            .map_err(|error| format!("Could not prepare the face model: {error}"))?
            .with_execution_providers([cpu])
            .map_err(|error| format!("Could not prepare the face model: {error}"))?
            .commit_from_file(models_dir.join("sface.onnx"))
            .map_err(|error| format!("Could not open the face model: {error}"))?;
        Ok(Self { detector, embedder })
    }

    pub fn analyse(&mut self, path: &Path, cache_dir: &Path) -> Result<AnalysedPhoto, String> {
        let image = decode_for_inference(path, cache_dir)?;
        let (width, height) = image.dimensions();
        let boxes = self.detect(&image)?;
        let mut faces = Vec::with_capacity(boxes.len());
        for detected in boxes {
            let aligned = align(&image, &detected.landmarks, &TEMPLATE);
            let embedding = self.embed(&aligned)?;
            faces.push(DetectedFace {
                x: detected.x,
                y: detected.y,
                w: detected.w,
                h: detected.h,
                score: detected.score,
                embedding,
                sharpness: sharpness(&aligned),
                frontal: frontal(&detected.landmarks),
                landmarks: detected.landmarks,
            });
        }
        Ok(AnalysedPhoto {
            width,
            height,
            faces,
        })
    }

    fn detect(&mut self, image: &RgbImage) -> Result<Vec<Detection>, String> {
        const SIDE: usize = DETECT_SIDE as usize;
        const PLANE: usize = SIDE * SIDE;
        let (width, height) = image.dimensions();
        let scale = (DETECT_SIDE as f32 / width.max(height) as f32).min(1.0);
        let resized_width = ((width as f32 * scale) as u32).max(1);
        let resized_height = ((height as f32 * scale) as u32).max(1);
        let small = image::imageops::resize(image, resized_width, resized_height, FilterType::Triangle);

        // YuNet takes BGR as three raw planes, padded to its trained 640 square.
        let mut data = vec![0f32; PLANE * 3];
        for y in 0..resized_height as usize {
            for x in 0..resized_width as usize {
                let pixel = small.get_pixel(x as u32, y as u32);
                let index = y * SIDE + x;
                data[index] = pixel[2] as f32;
                data[PLANE + index] = pixel[1] as f32;
                data[2 * PLANE + index] = pixel[0] as f32;
            }
        }
        let tensor = Tensor::from_array(([1usize, 3, SIDE, SIDE], data))
            .map_err(|error| format!("Could not prepare the detector input: {error}"))?;
        let outputs = self
            .detector
            .run(ort::inputs!["input" => tensor])
            .map_err(|error| format!("The detector failed: {error}"))?;

        let mut candidates = Vec::new();
        for (stride, suffix) in [(8usize, "8"), (16, "16"), (32, "32")] {
            let cls = output_values(&outputs, &format!("cls_{suffix}"))?;
            let obj = output_values(&outputs, &format!("obj_{suffix}"))?;
            let bbox = output_values(&outputs, &format!("bbox_{suffix}"))?;
            let kps = output_values(&outputs, &format!("kps_{suffix}"))?;
            let cols = SIDE / stride;
            let rows = SIDE / stride;
            let anchors = cls.len() / (rows * cols);
            for row in 0..rows {
                for col in 0..cols {
                    for anchor in 0..anchors {
                        let index = (row * cols + col) * anchors + anchor;
                        let score = (cls[index] * obj[index]).sqrt();
                        if score < DETECT_SCORE {
                            continue;
                        }
                        let cx = (col as f32 + bbox[index * 4]) * stride as f32;
                        let cy = (row as f32 + bbox[index * 4 + 1]) * stride as f32;
                        let bw = bbox[index * 4 + 2].exp() * stride as f32;
                        let bh = bbox[index * 4 + 3].exp() * stride as f32;
                        let mut landmarks = [[0f32; 2]; 5];
                        for point in 0..5 {
                            landmarks[point][0] =
                                (col as f32 + kps[index * 10 + 2 * point]) * stride as f32 / scale;
                            landmarks[point][1] =
                                (row as f32 + kps[index * 10 + 2 * point + 1]) * stride as f32 / scale;
                        }
                        candidates.push(Detection {
                            x: (cx - bw / 2.0) / scale,
                            y: (cy - bh / 2.0) / scale,
                            w: bw / scale,
                            h: bh / scale,
                            score,
                            landmarks,
                        });
                    }
                }
            }
        }

        candidates.sort_by(|a, b| b.score.total_cmp(&a.score));
        let mut kept: Vec<Detection> = Vec::new();
        for candidate in candidates {
            if kept.iter().any(|other| {
                super::geometry::iou(
                    (candidate.x, candidate.y, candidate.w, candidate.h),
                    (other.x, other.y, other.w, other.h),
                ) > DETECT_NMS
            }) {
                continue;
            }
            kept.push(candidate);
            if kept.len() >= MAX_FACES {
                break;
            }
        }
        Ok(kept)
    }

    fn embed(&mut self, aligned: &[f32]) -> Result<Vec<f32>, String> {
        let tensor = Tensor::from_array(([1usize, 3, 112, 112], aligned.to_vec()))
            .map_err(|error| format!("Could not prepare the face input: {error}"))?;
        let outputs = self
            .embedder
            .run(ort::inputs!["data" => tensor])
            .map_err(|error| format!("The face model failed: {error}"))?;
        let mut feature = output_values(&outputs, "fc1")?;
        let norm = feature.iter().map(|value| value * value).sum::<f32>().sqrt();
        if norm > 0.0 {
            for value in &mut feature {
                *value /= norm;
            }
        }
        Ok(feature)
    }
}

fn output_values(outputs: &ort::session::SessionOutputs, name: &str) -> Result<Vec<f32>, String> {
    let (_, data) = outputs[name]
        .try_extract_tensor::<f32>()
        .map_err(|error| format!("Could not read {name} from the model: {error}"))?;
    Ok(data.to_vec())
}

struct Detection {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    score: f32,
    landmarks: [[f32; 2]; 5],
}

/// One decoder for the formats the pile can display. HEIC goes through macOS's
/// platform decoder and is cached, because OpenCV-style decoders cannot read it.
pub fn decode_for_inference(path: &Path, cache_dir: &Path) -> Result<RgbImage, String> {
    let source = decoded_source(path, cache_dir)?;
    let reader = image::ImageReader::open(&source)
        .map_err(|error| format!("Could not open the photo: {error}"))?
        .with_guessed_format()
        .map_err(|error| format!("Could not recognise the photo: {error}"))?;
    let mut decoder = reader
        .into_decoder()
        .map_err(|error| format!("Could not decode the photo: {error}"))?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut decoded = image::DynamicImage::from_decoder(decoder)
        .map_err(|error| format!("Could not decode the photo: {error}"))?;
    decoded.apply_orientation(orientation);
    let image = decoded.to_rgb8();
    let (width, height) = image.dimensions();
    let scale = MAX_SIDE as f32 / width.max(height) as f32;
    if scale >= 1.0 {
        return Ok(image);
    }
    Ok(image::imageops::resize(
        &image,
        ((width as f32 * scale) as u32).max(1),
        ((height as f32 * scale) as u32).max(1),
        FilterType::Triangle,
    ))
}

fn decoded_source(path: &Path, cache_dir: &Path) -> Result<PathBuf, String> {
    let extension = path
        .extension()
        .map(|value| value.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if extension != "heic" && extension != "heif" {
        return Ok(path.to_path_buf());
    }
    let metadata = std::fs::metadata(path)
        .map_err(|error| format!("Could not read the photo file: {error}"))?;
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|age| age.as_secs())
        .unwrap_or(0);
    let target = cache_dir.join(format!("{}-{modified}.jpg", fingerprint(path)));
    if target.is_file() {
        return Ok(target);
    }
    std::fs::create_dir_all(cache_dir)
        .map_err(|error| format!("Could not create the photo cache: {error}"))?;
    let status = std::process::Command::new("sips")
        .args(["-s", "format", "jpeg"])
        .arg(path)
        .arg("--out")
        .arg(&target)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|error| format!("HEIC photos cannot be decoded on this system: {error}"))?;
    if !status.success() || !target.is_file() {
        return Err("This HEIC photo could not be decoded on this Mac.".to_string());
    }
    Ok(target)
}

pub fn fingerprint(path: &Path) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in path.to_string_lossy().bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Diagnostic for one real photo: FACE_PROBE=/path/to/photo cargo test
    /// probe_one_photo -- --ignored --nocapture
    #[test]
    #[ignore]
    fn probe_one_photo() {
        let path = std::env::var("FACE_PROBE").expect("FACE_PROBE");
        let models = std::env::var("FACE_MODELS").unwrap_or_else(|_| {
            format!("{}/../tools/face-eval/models", env!("CARGO_MANIFEST_DIR"))
        });
        let mut engine = Engine::new(Path::new(&models)).unwrap();
        let photo = engine
            .analyse(Path::new(&path), Path::new("/tmp/face-probe-cache"))
            .unwrap();
        println!(
            "{}x{} faces={}",
            photo.width,
            photo.height,
            photo.faces.len()
        );
        for face in &photo.faces {
            println!(
                "score={:.3} box=({:.0},{:.0},{:.0}x{:.0}) frontal={} sharpness={:.1} landmarks={:?}",
                face.score,
                face.x,
                face.y,
                face.w,
                face.h,
                face.frontal,
                face.sharpness,
                face.landmarks
            );
        }
    }
}
