use image::RgbImage;

/// Solves the least-squares similarity transform that maps five detected
/// landmarks onto the ArcFace template.
pub fn similarity(landmarks: &[[f32; 2]; 5], template: &[[f32; 2]; 5]) -> [f64; 4] {
    let mut normal = [[0f64; 5]; 4];
    for index in 0..5 {
        let (x, y) = (landmarks[index][0] as f64, landmarks[index][1] as f64);
        let (dx, dy) = (template[index][0] as f64, template[index][1] as f64);
        let rows = [[x, -y, 1.0, 0.0, dx], [y, x, 0.0, 1.0, dy]];
        for row in rows {
            for r in 0..4 {
                for c in 0..4 {
                    normal[r][c] += row[r] * row[c];
                }
                normal[r][4] += row[r] * row[4];
            }
        }
    }
    solve(normal)
}

fn solve(mut matrix: [[f64; 5]; 4]) -> [f64; 4] {
    for column in 0..4 {
        let mut pivot = column;
        for row in column + 1..4 {
            if matrix[row][column].abs() > matrix[pivot][column].abs() {
                pivot = row;
            }
        }
        matrix.swap(column, pivot);
        let divisor = matrix[column][column];
        for cell in column..5 {
            matrix[column][cell] /= divisor;
        }
        for row in 0..4 {
            if row == column {
                continue;
            }
            let factor = matrix[row][column];
            for cell in column..5 {
                matrix[row][cell] -= factor * matrix[column][cell];
            }
        }
    }
    [matrix[0][4], matrix[1][4], matrix[2][4], matrix[3][4]]
}

/// Bilinear samples the aligned 112x112 crop as planar RGB, which is what
/// SFace's `data` input expects.
pub fn align(image: &RgbImage, landmarks: &[[f32; 2]; 5], template: &[[f32; 2]; 5]) -> Vec<f32> {
    let [a, b, tx, ty] = similarity(landmarks, template);
    let determinant = a * a + b * b;
    let mut out = vec![0f32; 112 * 112 * 3];
    let (width, height) = image.dimensions();
    for v in 0..112usize {
        for u in 0..112usize {
            let px = u as f64 - tx;
            let py = v as f64 - ty;
            let sx = (a * px + b * py) / determinant;
            let sy = (-b * px + a * py) / determinant;
            let (r, g, b) = bilinear(image, sx, sy, width, height);
            let index = v * 112 + u;
            out[index] = r;
            out[112 * 112 + index] = g;
            out[2 * 112 * 112 + index] = b;
        }
    }
    out
}

fn bilinear(image: &RgbImage, x: f64, y: f64, width: u32, height: u32) -> (f32, f32, f32) {
    let x = x.clamp(0.0, width as f64 - 1.0);
    let y = y.clamp(0.0, height as f64 - 1.0);
    let x0 = x.floor() as u32;
    let y0 = y.floor() as u32;
    let x1 = (x0 + 1).min(width - 1);
    let y1 = (y0 + 1).min(height - 1);
    let fx = (x - x0 as f64) as f32;
    let fy = (y - y0 as f64) as f32;
    let mut channels = [0f32; 3];
    for channel in 0..3 {
        let p00 = image.get_pixel(x0, y0)[channel] as f32;
        let p10 = image.get_pixel(x1, y0)[channel] as f32;
        let p01 = image.get_pixel(x0, y1)[channel] as f32;
        let p11 = image.get_pixel(x1, y1)[channel] as f32;
        channels[channel] = (1.0 - fx) * (1.0 - fy) * p00
            + fx * (1.0 - fy) * p10
            + (1.0 - fx) * fy * p01
            + fx * fy * p11;
    }
    (channels[0], channels[1], channels[2])
}

pub fn iou(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> f32 {
    let left = a.0.max(b.0);
    let top = a.1.max(b.1);
    let right = (a.0 + a.2).min(b.0 + b.2);
    let bottom = (a.1 + a.3).min(b.1 + b.3);
    let overlap = (right - left).max(0.0) * (bottom - top).max(0.0);
    let union = a.2 * a.3 + b.2 * b.3 - overlap;
    if union <= 0.0 {
        0.0
    } else {
        overlap / union
    }
}

/// Variance of the Laplacian on the aligned grayscale crop. Low variance means
/// motion blur or a soft focus, which makes a reference teach the wrong thing.
pub fn sharpness(planar: &[f32]) -> f32 {
    const SIZE: usize = 112;
    let offset_g = SIZE * SIZE;
    let offset_b = 2 * SIZE * SIZE;
    let mut gray = vec![0f32; SIZE * SIZE];
    for index in 0..SIZE * SIZE {
        gray[index] = 0.299 * planar[index] + 0.587 * planar[offset_g + index] + 0.114 * planar[offset_b + index];
    }
    let mut total = 0f32;
    let mut total_squared = 0f32;
    let mut count = 0f32;
    for y in 1..SIZE - 1 {
        for x in 1..SIZE - 1 {
            let index = y * SIZE + x;
            let value = 4.0 * gray[index]
                - gray[index - 1]
                - gray[index + 1]
                - gray[index - SIZE]
                - gray[index + SIZE];
            total += value;
            total_squared += value * value;
            count += 1.0;
        }
    }
    if count == 0.0 {
        return 0.0;
    }
    let mean = total / count;
    total_squared / count - mean * mean
}

/// A cheap yaw/roll check from the five landmarks. Distant profiles are not
/// allowed to become references.
pub fn frontal(landmarks: &[[f32; 2]; 5]) -> bool {
    let (left_eye, right_eye) = (landmarks[0], landmarks[1]);
    let eye_dx = right_eye[0] - left_eye[0];
    let eye_dy = right_eye[1] - left_eye[1];
    let eye_distance = (eye_dx * eye_dx + eye_dy * eye_dy).sqrt();
    if eye_distance <= 1.0 {
        return false;
    }
    if (eye_dy.abs() / eye_distance) > 0.20 {
        return false;
    }
    let (left_mouth, right_mouth) = (landmarks[3], landmarks[4]);
    let mouth_dx = right_mouth[0] - left_mouth[0];
    let mouth_dy = right_mouth[1] - left_mouth[1];
    let mouth_distance = (mouth_dx * mouth_dx + mouth_dy * mouth_dy).sqrt();
    if mouth_distance <= 1.0 || (mouth_dy.abs() / mouth_distance) > 0.25 {
        return false;
    }
    // A straight-on face still sits a little off the eye midpoint because of
    // natural asymmetry, so this only rejects clear turns, not small ones.
    let middle_x = (left_eye[0] + right_eye[0]) / 2.0;
    let nose_offset = (landmarks[2][0] - middle_x).abs();
    nose_offset <= 0.35 * eye_distance
}

pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
