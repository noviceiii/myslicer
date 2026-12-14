export function positionsFromMesh(buffer: ArrayBuffer): Float32Array {
  const view = new DataView(buffer);
  if (view.byteLength < 12) {
    throw new Error("The preview mesh is too small to read.");
  }
  const magic = String.fromCharCode(
    view.getUint8(0),
    view.getUint8(1),
    view.getUint8(2),
    view.getUint8(3),
  );
  if (magic !== "MYSL") {
    throw new Error("This preview file is not a MySlicer mesh.");
  }
  const version = view.getUint32(4, true);
  if (version !== 1) {
    throw new Error(`Preview mesh version ${version} is not supported.`);
  }
  const count = view.getUint32(8, true);
  const needed = 12 + count * 12;
  if (view.byteLength < needed) {
    throw new Error("The preview mesh ended before all vertices were read.");
  }
  const positions = new Float32Array(count * 3);
  for (let index = 0; index < count * 3; index += 1) {
    positions[index] = view.getFloat32(12 + index * 4, true);
  }
  return positions;
}
