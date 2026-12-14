import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { transformPoint } from "./transform";

interface Case {
  name: string;
  rotationDeg: [number, number, number];
  scale: [number, number, number];
  position: [number, number, number];
  center: [number, number, number];
  points: Array<[number, number, number]>;
  expected: Array<[number, number, number]>;
}

describe("transformPoint", () => {
  const fixture = JSON.parse(
    readFileSync(
      new URL("../../../../shared/fixtures/transforms.json", import.meta.url),
      "utf8",
    ),
  ) as { cases: Case[] };

  it("matches the shared fixture used by the Rust slicer export", () => {
    for (const item of fixture.cases) {
      item.points.forEach((point, index) => {
        const got = transformPoint(
          point,
          item.center,
          item.rotationDeg,
          item.scale,
          item.position,
        );
        const expected = item.expected[index];
        expect(got[0]).toBeCloseTo(expected[0], 5);
        expect(got[1]).toBeCloseTo(expected[1], 5);
        expect(got[2]).toBeCloseTo(expected[2], 5);
      });
    }
  });
});
