import { describe, expect, it } from "vitest";
import { decodeBase64, trianglesFromStepMeshes } from "./step";

describe("STEP tessellation", () => {
  it("expands indexed OpenCascade meshes into triangle corners", () => {
    const meshes = trianglesFromStepMeshes([
      {
        name: "box",
        attributes: {
          position: {
            array: [0, 0, 0, 1, 0, 0, 0, 1, 0],
          },
        },
        index: { array: [0, 1, 2] },
      },
      { name: "empty" },
    ]);
    expect(meshes).toEqual([
      { name: "box", vertices: [0, 0, 0, 1, 0, 0, 0, 1, 0] },
    ]);
  });

  it("decodes the file bytes the desktop command returns", () => {
    const bytes = decodeBase64(btoa("STEP"));
    expect(Array.from(bytes)).toEqual([83, 84, 69, 80]);
  });
});
