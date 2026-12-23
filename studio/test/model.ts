/** The smallest rigged model: one bone and one triangle in a .glb file. */
export function tinyModel(part = 'Body'): Uint8Array {
  const positions = new Uint8Array(new Float32Array([0, 1, 0, 1, 1, 0, 0, 2, 0]).buffer);
  const json = JSON.stringify({
    asset: { version: '2.0' },
    scene: 0,
    scenes: [{ nodes: [0] }],
    nodes: [
      { name: 'Head', translation: [0, 1, 0], children: [1] },
      { name: part, mesh: 0 },
    ],
    meshes: [{ primitives: [{ attributes: { POSITION: 0 } }] }],
    accessors: [{ bufferView: 0, componentType: 5126, count: 3, type: 'VEC3', min: [0, 1, 0], max: [1, 2, 0] }],
    bufferViews: [{ buffer: 0, byteLength: positions.length }],
    buffers: [{ byteLength: positions.length }],
  });
  const text = new TextEncoder().encode(json.padEnd(Math.ceil(json.length / 4) * 4));
  const header = new Uint32Array([0x46546c67, 2, 28 + text.length + positions.length, text.length, 0x4e4f534a]);
  const binary = new Uint32Array([positions.length, 0x004e4942]);
  const pieces = [new Uint8Array(header.buffer), text, new Uint8Array(binary.buffer), positions];
  return new Uint8Array(pieces.flatMap((piece) => [...piece]));
}
