"""Writes test-model.vrm: a tiny, original, valid VRM 1.0 file used to test the loader without any real model.

It has a humanoid skeleton (nodes only), eye bones for look-at, a three-bone spring chain (stand-in for hair), one
box mesh and a `blink` expression driven by a morph target. It is not meant to look good. Run: python3 make_test_vrm.py
"""
import json, struct

# --- skeleton: (name, parent, local translation) -----------------------------------------------------------
bones = [
    ("hips", None, (0, 0.85, 0)),
    ("spine", "hips", (0, 0.1, 0)),
    ("chest", "spine", (0, 0.15, 0)),
    ("neck", "chest", (0, 0.2, 0)),
    ("head", "neck", (0, 0.08, 0)),
    ("leftEye", "head", (0.03, 0.07, 0.08)),
    ("rightEye", "head", (-0.03, 0.07, 0.08)),
    ("leftUpperArm", "chest", (0.15, 0.15, 0)),
    ("leftLowerArm", "leftUpperArm", (0.25, 0, 0)),
    ("leftHand", "leftLowerArm", (0.22, 0, 0)),
    ("rightUpperArm", "chest", (-0.15, 0.15, 0)),
    ("rightLowerArm", "rightUpperArm", (-0.25, 0, 0)),
    ("rightHand", "rightLowerArm", (-0.22, 0, 0)),
    ("leftUpperLeg", "hips", (0.09, -0.05, 0)),
    ("leftLowerLeg", "leftUpperLeg", (0, -0.38, 0)),
    ("leftFoot", "leftLowerLeg", (0, -0.38, 0)),
    ("rightUpperLeg", "hips", (-0.09, -0.05, 0)),
    ("rightLowerLeg", "rightUpperLeg", (0, -0.38, 0)),
    ("rightFoot", "rightLowerLeg", (0, -0.38, 0)),
]
# A three-link chain hanging from the head, simulated as spring bones (a stand-in for hair).
bones += [
    ("hair1", "head", (0, 0.1, -0.08)),
    ("hair2", "hair1", (0, -0.3, 0)),
    ("hair3", "hair2", (0, -0.3, 0)),
]
index = {name: i for i, (name, _, _) in enumerate(bones)}
nodes = [{"name": n, "translation": list(t)} for n, _, t in bones]
for i, (name, parent, _) in enumerate(bones):
    if parent is not None:
        nodes[index[parent]].setdefault("children", []).append(i)

# --- one box mesh with a "blink" morph target ----------------------------------------------------------------
hx, hy, hz = 0.16, 0.5, 0.1
faces = [  # normal, four corners
    ((0, 0, 1), [(-hx, -hy, hz), (hx, -hy, hz), (hx, hy, hz), (-hx, hy, hz)]),
    ((0, 0, -1), [(hx, -hy, -hz), (-hx, -hy, -hz), (-hx, hy, -hz), (hx, hy, -hz)]),
    ((1, 0, 0), [(hx, -hy, hz), (hx, -hy, -hz), (hx, hy, -hz), (hx, hy, hz)]),
    ((-1, 0, 0), [(-hx, -hy, -hz), (-hx, -hy, hz), (-hx, hy, hz), (-hx, hy, -hz)]),
    ((0, 1, 0), [(-hx, hy, hz), (hx, hy, hz), (hx, hy, -hz), (-hx, hy, -hz)]),
    ((0, -1, 0), [(-hx, -hy, -hz), (hx, -hy, -hz), (hx, -hy, hz), (-hx, -hy, hz)]),
]
positions, normals, indices = [], [], []
for normal, corners in faces:
    base = len(positions)
    positions += corners
    normals += [normal] * 4
    indices += [base, base + 1, base + 2, base, base + 2, base + 3]
morph = [(0.02 * (1 if x > 0 else -1), 0, 0) for x, _, _ in positions]  # widens the box slightly

def pack(values, fmt):
    return b"".join(struct.pack(fmt, *v) if isinstance(v, tuple) else struct.pack(fmt, v) for v in values)

blob = bytearray()
views = []
def add_view(data, target=None):
    while len(blob) % 4:
        blob.append(0)
    view = {"buffer": 0, "byteOffset": len(blob), "byteLength": len(data)}
    if target:
        view["target"] = target
    views.append(view)
    blob.extend(data)
    return len(views) - 1

pos_view = add_view(pack(positions, "<3f"), 34962)
nor_view = add_view(pack(normals, "<3f"), 34962)
mor_view = add_view(pack(morph, "<3f"), 34962)
idx_view = add_view(pack(indices, "<H"), 34963)
lo = [min(p[i] for p in positions) for i in range(3)]
hi = [max(p[i] for p in positions) for i in range(3)]
accessors = [
    {"bufferView": pos_view, "componentType": 5126, "count": len(positions), "type": "VEC3", "min": lo, "max": hi},
    {"bufferView": nor_view, "componentType": 5126, "count": len(normals), "type": "VEC3"},
    {"bufferView": mor_view, "componentType": 5126, "count": len(morph), "type": "VEC3",
     "min": [-0.02, 0, 0], "max": [0.02, 0, 0]},
    {"bufferView": idx_view, "componentType": 5123, "count": len(indices), "type": "SCALAR"},
]
mesh = {"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1}, "indices": 3, "material": 0,
                        "targets": [{"POSITION": 2}]}],
        "extras": {"targetNames": ["blink"]}}
body_node = len(nodes)
nodes.append({"name": "body", "mesh": 0, "translation": [0, 0.9, 0]})

human_bones = {name: {"node": index[name]} for name in index if not name.startswith("hair")}
gltf = {
    "asset": {"version": "2.0", "generator": "make_test_vrm.py"},
    "scene": 0,
    "scenes": [{"nodes": [index["hips"], body_node]}],
    "nodes": nodes,
    "meshes": [mesh],
    "materials": [{"name": "test", "pbrMetallicRoughness": {"baseColorFactor": [0.6, 0.4, 0.8, 1], "metallicFactor": 0}}],
    "accessors": accessors,
    "bufferViews": views,
    "buffers": [{"byteLength": len(blob)}],
    "extensionsUsed": ["VRMC_vrm", "VRMC_springBone"],
    "extensions": {"VRMC_springBone": {
        "specVersion": "1.0",
        "springs": [{"name": "hair", "joints": [
            {"node": index[n], "hitRadius": 0.02, "stiffness": 0.3, "gravityPower": 0.3,
             "gravityDir": [0, -1, 0], "dragForce": 0.4} for n in ("hair1", "hair2", "hair3")]}],
    }, "VRMC_vrm": {
        "specVersion": "1.0",
        "meta": {"name": "Synthetic test model", "version": "1", "authors": ["test"],
                 "licenseUrl": "https://vrm.dev/licenses/1.0/", "avatarPermission": "onlyAuthor",
                 "commercialUsage": "personalNonProfit", "creditNotation": "required", "modification": "prohibited"},
        "humanoid": {"humanBones": human_bones},
        "lookAt": {"type": "bone", "offsetFromHeadBone": [0, 0.07, 0],
                   "rangeMapHorizontalInner": {"inputMaxValue": 90, "outputScale": 10},
                   "rangeMapHorizontalOuter": {"inputMaxValue": 90, "outputScale": 10},
                   "rangeMapVerticalDown": {"inputMaxValue": 90, "outputScale": 10},
                   "rangeMapVerticalUp": {"inputMaxValue": 90, "outputScale": 10}},
        "expressions": {"preset": {"blink": {"morphTargetBinds": [{"node": body_node, "index": 0, "weight": 1.0}]}}},
    }},
}

json_bytes = json.dumps(gltf, separators=(",", ":")).encode()
json_bytes += b" " * (-len(json_bytes) % 4)
bin_bytes = bytes(blob) + b"\0" * (-len(blob) % 4)
total = 12 + 8 + len(json_bytes) + 8 + len(bin_bytes)
with open("test-model.vrm", "wb") as f:
    f.write(struct.pack("<4sII", b"glTF", 2, total))
    f.write(struct.pack("<I4s", len(json_bytes), b"JSON") + json_bytes)
    f.write(struct.pack("<I4s", len(bin_bytes), b"BIN\0") + bin_bytes)
print("wrote test-model.vrm", total, "bytes")
