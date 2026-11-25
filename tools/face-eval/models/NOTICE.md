# Model files

Weights used by the face-tagging evaluation harness. Both are redistributable and
come from the OpenCV Zoo, so the detector and the embedder share one ONNX stack.

| File | Model | Source | Licence | SHA-256 |
| --- | --- | --- | --- | --- |
| `yunet.onnx` | YuNet face detection, 2023mar | https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet | MIT (`LICENSE-yunet.txt`) | `8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4` |
| `sface.onnx` | SFace face recognition, 2021dec | https://github.com/opencv/opencv_zoo/tree/main/models/face_recognition_sface | Apache 2.0 (`LICENSE-sface.txt`) | `0ba9fbfa01b5270c96627c4ef784da859931e02f04419c829e83484087c34e79` |

InsightFace's model zoo (buffalo_l and friends) is deliberately absent: those
weights are licensed for non-commercial research only.

## Getting the files

The two `.onnx` files are large binaries and are not committed (`git ls-files`
stays empty for them, and `.gitignore` ignores `*.onnx` here). A fresh clone
needs them placed in this folder before the app can analyse photos or the bundle
can be built:

```sh
cd tools/face-eval/models
curl -L -o yunet.onnx \
  https://github.com/opencv/opencv_zoo/raw/main/models/face_detection_yunet/face_detection_yunet_2023mar.onnx
curl -L -o sface.onnx \
  https://github.com/opencv/opencv_zoo/raw/main/models/face_recognition_sface/face_recognition_sface_2021dec.onnx
shasum -a 256 yunet.onnx sface.onnx   # must match the table above
```

A development build compiles without them; face analysis fails with "Could not
open the face model" until they are in place. `./install.sh` bundles them from
this folder into the app's `models/` directory, and fails the bundle if they are
missing. The evaluation harness in `tools/face-eval` reads them from the same
paths.
