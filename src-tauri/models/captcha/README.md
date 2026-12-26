# HFUT 登录验证码 OCR 模型

`kaptcha.onnx` 是给 `src-tauri/src/ocr.rs` 使用的离线验证码识别模型。

## 来源与许可

- 上游项目：[sml2h3/ddddocr](https://github.com/sml2h3/ddddocr)
- 原始模型：`ddddocr/common.onnx`（约 54 MB，SHA-256 `33b5cd351ee94e73a6bf8fa18c415ed8b819b3ffd342e267c30d8ad8334e34e8`）
- 许可：MIT，见同目录 `LICENSE-ddddocr.txt`

## 本仓库内的裁剪

原始 `common.onnx` 的最后一层 `Gemm` 输出 8210 个字符类别，权重约 33.6 MB；LSTM 权重约 16.8 MB。
这里做了两步无损/低损变换（只改推理图，不改上游训练）：

1. 将分类器输出从 8210 类裁剪为 37 类：blank + `a-z` + `0-9`（约 150 KB）。对应字符顺序见 `charset.json`。
2. 将两个 LSTM 权重张量（`498`、`499`）以 float16 存储，并在图中通过 `Cast` 转回 float32 供 LSTM 计算。

最终 `kaptcha.onnx` 约 **12.2 MB**，在 224 张合肥工业大学统一认证实际验证码样本上，与原始模型输出一致。

合肥工业大学当前验证码为 Kaptcha 默认字符集 `abcde2345678gfynmnpwx`（4 位）。`ocr.rs` 会优先在这个字符集内解码，失败后再回退到完整的 `a-z0-9`。

模型可用 `scripts/rebuild-captcha-model.py` 重新生成（需要 Python 的 `numpy` 和 `onnx` 包，脚本会校验上游 SHA-256）。

## 离线推理

`ocr.rs` 使用纯 Rust 的 `tract-onnx` 直接加载内嵌模型，不依赖 ONNX Runtime、Python 或网络。推理前只需把图片转灰度、缩放到高 64 像素，并按 `(pixel / 255 - 0.5) / 0.5` 归一化，然后做 CTC 解码。
