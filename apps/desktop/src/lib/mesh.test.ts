import { describe, expect, it } from "vitest";
import { positionsFromMesh } from "./mesh";

describe("positionsFromMesh", () => {
  it("reads a one-vertex preview and rejects a bad header", () => {
    const bytes = new ArrayBuffer(24);
    const view = new DataView(bytes);
    view.setUint8(0, 77);
    view.setUint8(1, 89);
    view.setUint8(2, 83);
    view.setUint8(3, 76);
    view.setUint32(4, 1, true);
    view.setUint32(8, 1, true);
    view.setFloat32(12, 1.5, true);
    view.setFloat32(16, 2.5, true);
    view.setFloat32(20, 3.5, true);
    const positions = positionsFromMesh(bytes);
    expect(Array.from(positions)).toEqual([1.5, 2.5, 3.5]);
    expect(() => positionsFromMesh(new ArrayBuffer(16))).toThrow(
      /not a MySlicer mesh/,
    );
  });
});
