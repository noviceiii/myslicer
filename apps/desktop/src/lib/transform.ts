import type { ModelObject, Vec3 } from "../types";

export function transformPoint(
  point: Vec3,
  center: Vec3,
  rotationDeg: Vec3,
  scale: Vec3,
  position: Vec3,
): Vec3 {
  const scaled: Vec3 = [
    (point[0] - center[0]) * scale[0],
    (point[1] - center[1]) * scale[1],
    (point[2] - center[2]) * scale[2],
  ];
  const rotated = rotate(rotationDeg, scaled);
  return [
    rotated[0] + position[0],
    rotated[1] + position[1],
    rotated[2] + position[2],
  ];
}

function rotate(rotationDeg: Vec3, vector: Vec3): Vec3 {
  const x = (rotationDeg[0] * Math.PI) / 180;
  const y = (rotationDeg[1] * Math.PI) / 180;
  const z = (rotationDeg[2] * Math.PI) / 180;
  const y1 = vector[1] * Math.cos(x) - vector[2] * Math.sin(x);
  const z1 = vector[1] * Math.sin(x) + vector[2] * Math.cos(x);
  const x1 = vector[0];
  const x2 = x1 * Math.cos(y) + z1 * Math.sin(y);
  const z2 = -x1 * Math.sin(y) + z1 * Math.cos(y);
  const y2 = y1;
  return [
    x2 * Math.cos(z) - y2 * Math.sin(z),
    x2 * Math.sin(z) + y2 * Math.cos(z),
    z2,
  ];
}

export function localPoint(object: ModelObject, world: Vec3): Vec3 {
  const delta: Vec3 = [
    world[0] - object.position[0],
    world[1] - object.position[1],
    world[2] - object.position[2],
  ];
  const unrotated = unrotate(object.rotationDeg, delta);
  return [
    unrotated[0] / object.scale[0] + object.center[0],
    unrotated[1] / object.scale[1] + object.center[1],
    unrotated[2] / object.scale[2] + object.center[2],
  ];
}

function unrotate(rotationDeg: Vec3, vector: Vec3): Vec3 {
  const x = (rotationDeg[0] * Math.PI) / 180;
  const y = (rotationDeg[1] * Math.PI) / 180;
  const z = (rotationDeg[2] * Math.PI) / 180;
  const cz = Math.cos(z);
  const sz = Math.sin(z);
  const x2 = vector[0] * cz + vector[1] * sz;
  const y2 = -vector[0] * sz + vector[1] * cz;
  const z2 = vector[2];
  const cy = Math.cos(y);
  const sy = Math.sin(y);
  const x1 = x2 * cy - z2 * sy;
  const z1 = x2 * sy + z2 * cy;
  const y1 = y2;
  const cx = Math.cos(x);
  const sx = Math.sin(x);
  return [x1, y1 * cx + z1 * sx, -y1 * sx + z1 * cx];
}

export function objectPoint(object: ModelObject, point: Vec3): Vec3 {
  return transformPoint(
    point,
    object.center,
    object.rotationDeg,
    object.scale,
    object.position,
  );
}

export interface Placement {
  origin: Vec3;
  x: Vec3;
  y: Vec3;
  z: Vec3;
}

export function placement(object: ModelObject): Placement {
  const origin = objectPoint(object, [0, 0, 0]);
  const axis = (point: Vec3): Vec3 => {
    const world = objectPoint(object, point);
    return [world[0] - origin[0], world[1] - origin[1], world[2] - origin[2]];
  };
  return { origin, x: axis([1, 0, 0]), y: axis([0, 1, 0]), z: axis([0, 0, 1]) };
}

export function footprint(object: ModelObject): {
  width: number;
  depth: number;
  height: number;
} {
  const min = object.boundsMin;
  const max = object.boundsMax;
  const corners: Vec3[] = [
    [min[0], min[1], min[2]],
    [max[0], min[1], min[2]],
    [min[0], max[1], min[2]],
    [max[0], max[1], min[2]],
    [min[0], min[1], max[2]],
    [max[0], min[1], max[2]],
    [min[0], max[1], max[2]],
    [max[0], max[1], max[2]],
  ];
  let minX = Infinity;
  let maxX = -Infinity;
  let minY = Infinity;
  let maxY = -Infinity;
  let minZ = Infinity;
  let maxZ = -Infinity;
  for (const corner of corners) {
    const world = objectPoint(object, corner);
    minX = Math.min(minX, world[0]);
    maxX = Math.max(maxX, world[0]);
    minY = Math.min(minY, world[1]);
    maxY = Math.max(maxY, world[1]);
    minZ = Math.min(minZ, world[2]);
    maxZ = Math.max(maxZ, world[2]);
  }
  return { width: maxX - minX, depth: maxY - minY, height: maxZ - minZ };
}

export function outsidePlate(
  object: ModelObject,
  plateWidth: number,
  plateDepth: number,
): boolean {
  const size = footprint(object);
  const minX = object.position[0] - size.width / 2;
  const maxX = object.position[0] + size.width / 2;
  const minY = object.position[1] - size.depth / 2;
  const maxY = object.position[1] + size.depth / 2;
  return (
    minX < -0.05 ||
    minY < -0.05 ||
    maxX > plateWidth + 0.05 ||
    maxY > plateDepth + 0.05
  );
}
