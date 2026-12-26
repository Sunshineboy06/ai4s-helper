#!/usr/bin/env python3
"""Rebuild src-tauri/models/captcha/kaptcha.onnx from upstream ddddocr.

Requires: pip install numpy onnx
Usage:
    python scripts/rebuild-captcha-model.py [--source path/to/common.onnx]

The upstream common.onnx is ~54 MB and is downloaded on demand from the
MIT-licensed https://github.com/sml2h3/ddddocr project.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import tempfile
import urllib.request
from pathlib import Path

import numpy as np
import onnx
from onnx import TensorProto, helper, numpy_helper

UPSTREAM_URL = (
    "https://raw.githubusercontent.com/sml2h3/ddddocr/master/ddddocr/common.onnx"
)
UPSTREAM_SHA256 = "33b5cd351ee94e73a6bf8fa18c415ed8b819b3ffd342e267c30d8ad8334e34e8"
OUT_DIR = Path(__file__).resolve().parent.parent / "src-tauri" / "models" / "captcha"

# Output-class indices in the upstream 8210-entry charset for:
# blank, a..z, 0..9 (in that order).
SELECTED_INDICES = [
    0,
    7266, 4393, 1151, 6810, 5428, 55, 5690, 7412, 782, 4730, 5737, 2457,
    320, 1503, 4429, 209, 7576, 2376, 2714, 4102, 4588, 1073, 306, 689,
    7877, 3073,
    4733, 4018, 2851, 309, 3606, 5223, 13, 6794, 4919, 4725,
]
CHARSET = [""] + list("abcdefghijklmnopqrstuvwxyz") + list("0123456789")


def load_upstream(source: str | None) -> bytes:
    if source:
        data = Path(source).read_bytes()
    else:
        print("downloading upstream common.onnx (~54 MB)...")
        with urllib.request.urlopen(UPSTREAM_URL, timeout=300) as response:
            data = response.read()
    digest = hashlib.sha256(data).hexdigest()
    if digest != UPSTREAM_SHA256:
        raise SystemExit(
            f"unexpected upstream model checksum: {digest} (expected {UPSTREAM_SHA256})"
        )
    return data


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--source", help="use a local upstream common.onnx")
    args = parser.parse_args()

    data = load_upstream(args.source)
    with tempfile.NamedTemporaryFile(suffix=".onnx", delete=False) as tmp:
        tmp.write(data)
        tmp_path = tmp.name
    try:
        model = onnx.load(tmp_path)
    finally:
        os.unlink(tmp_path)

    graph = model.graph
    selected = np.array(SELECTED_INDICES, dtype=np.int64)
    weight = bias = None
    replacements = []
    for init in graph.initializer:
        if init.name == "135":
            weight = numpy_helper.to_array(init)
        elif init.name == "136":
            bias = numpy_helper.to_array(init)
    if weight is None or bias is None or weight.shape[0] != 8210:
        raise SystemExit("the upstream model layout changed; refusing to rewrite it")

    for init in graph.initializer:
        if init.name == "135":
            replacements.append(numpy_helper.from_array(weight[selected], "135"))
        elif init.name == "136":
            replacements.append(numpy_helper.from_array(bias[selected], "136"))
        else:
            replacements.append(init)
    del graph.initializer[:]
    graph.initializer.extend(replacements)

    out = graph.output[0]
    out.type.tensor_type.ClearField("shape")
    for dim in (None, 1, len(SELECTED_INDICES)):
        d = out.type.tensor_type.shape.dim.add()
        if dim is None:
            d.dim_param = "seqlen"
        else:
            d.dim_value = dim
    onnx.checker.check_model(model)

    # Store the two large LSTM weight tensors as float16 and cast them back to
    # float32 inside the graph, cutting the model from ~20.6 MB to ~12.2 MB.
    fp16_model = onnx.load_from_string(model.SerializeToString())
    graph = fp16_model.graph
    casts = []
    targets = {"498", "499"}
    for init in graph.initializer:
        if init.name not in targets:
            continue
        original = init.name
        fp16_name = original + "_fp16"
        init.CopyFrom(
            numpy_helper.from_array(
                numpy_helper.to_array(init).astype(np.float16), fp16_name
            )
        )
        casts.append(
            helper.make_node(
                "Cast",
                inputs=[fp16_name],
                outputs=[original + "_f32"],
                name="cast_" + original,
                to=TensorProto.FLOAT,
            )
        )
    for node in graph.node:
        if node.op_type == "LSTM":
            for i, inp in enumerate(node.input):
                if inp in targets:
                    node.input[i] = inp + "_f32"
    for cast in reversed(casts):
        graph.node.insert(0, cast)
    onnx.checker.check_model(fp16_model)

    OUT_DIR.mkdir(parents=True, exist_ok=True)
    onnx.save(fp16_model, OUT_DIR / "kaptcha.onnx")
    (OUT_DIR / "charset.json").write_text(
        json.dumps(
            {
                "word": False,
                "image": [-1, 64],
                "channel": 1,
                "charset": CHARSET,
            },
            ensure_ascii=False,
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )
    print("wrote", OUT_DIR / "kaptcha.onnx")


if __name__ == "__main__":
    main()
