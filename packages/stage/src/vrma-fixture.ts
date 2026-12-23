// Builds a tiny .vrma file in memory: the left upper arm is raised out to the side and the hips are lowered.
// Used by the tests, and handy for trying clips out before real ones exist.

export function sampleVrma(): ArrayBuffer {
  const times = [0, 1];
  // Left arm up: a turn about z. In a VRMA the figure faces +z with arms out in a T, so +1.2 rad is a raised arm.
  const half = 0.6;
  const arm = [0, 0, Math.sin(half), Math.cos(half), 0, 0, Math.sin(half), Math.cos(half)];
  const hips = [0, 0.8, 0, 0, 0.8, 0];
  const floats = new Float32Array([...times, ...arm, ...hips]);
  const json = {
    asset: { version: "2.0" },
    extensionsUsed: ["VRMC_vrm_animation"],
    extensions: {
      VRMC_vrm_animation: {
        specVersion: "1.0",
        humanoid: { humanBones: { hips: { node: 0 }, leftUpperArm: { node: 1 } } },
      },
    },
    scene: 0,
    scenes: [{ nodes: [0] }],
    nodes: [
      { name: "hips", translation: [0, 1, 0], children: [1] },
      { name: "leftUpperArm", translation: [0.2, 0.4, 0] },
    ],
    animations: [
      {
        channels: [
          { sampler: 0, target: { node: 1, path: "rotation" } },
          { sampler: 1, target: { node: 0, path: "translation" } },
        ],
        samplers: [
          { input: 0, output: 1 },
          { input: 0, output: 2 },
        ],
      },
    ],
    buffers: [{ byteLength: floats.byteLength }],
    bufferViews: [
      { buffer: 0, byteOffset: 0, byteLength: 8 },
      { buffer: 0, byteOffset: 8, byteLength: 32 },
      { buffer: 0, byteOffset: 40, byteLength: 24 },
    ],
    accessors: [
      { bufferView: 0, componentType: 5126, count: 2, type: "SCALAR", min: [0], max: [1] },
      { bufferView: 1, componentType: 5126, count: 2, type: "VEC4" },
      { bufferView: 2, componentType: 5126, count: 2, type: "VEC3" },
    ],
  };
  // A .glb file: a 12-byte header, then a JSON chunk and a binary chunk, each padded to four bytes.
  let text = JSON.stringify(json);
  while (text.length % 4) text += " ";
  const head = new TextEncoder().encode(text);
  const total = 12 + 8 + head.length + 8 + floats.byteLength;
  const out = new ArrayBuffer(total);
  const view = new DataView(out);
  const words = (offset: number, ...values: number[]) => values.forEach((v, i) => view.setUint32(offset + i * 4, v, true));
  words(0, 0x46546c67, 2, total);
  words(12, head.length, 0x4e4f534a);
  new Uint8Array(out, 20, head.length).set(head);
  words(20 + head.length, floats.byteLength, 0x004e4942);
  new Uint8Array(out, 28 + head.length).set(new Uint8Array(floats.buffer));
  return out;
}
