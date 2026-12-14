import { useEffect, useRef } from "react";
import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { assetUrl, inDesktop } from "../api";
import { positionsFromMesh } from "../lib/mesh";
import { placement } from "../lib/transform";
import type { ModelObject, Project, Vec3 } from "../types";

export type PaintMode =
  | "off"
  | "support-enforcer"
  | "support-blocker"
  | "seam"
  | "fuzzy"
  | "color-1"
  | "color-2"
  | "brim-ear";

interface Props {
  project: Project;
  previews: Record<string, string>;
  selectedId: string | null;
  paintMode: PaintMode;
  onSelect: (id: string | null) => void;
  onMove: (id: string, position: Vec3, commit: boolean) => void;
  onNudge: (id: string, position: Vec3, rotationDeg: Vec3) => void;
  onPaint: (id: string, triangle: number, point: Vec3) => void;
  onPaintCursor: (index: number) => void;
  paintCursor: number;
  onPreviewError: (message: string) => void;
}

export function Viewport({
  project,
  previews,
  selectedId,
  paintMode,
  onSelect,
  onMove,
  onNudge,
  onPaint,
  onPaintCursor,
  paintCursor,
  onPreviewError,
}: Props) {
  const host = useRef<HTMLButtonElement>(null);
  const state = useRef({
    project,
    previews,
    selectedId,
    paintMode,
    onSelect,
    onMove,
    onNudge,
    onPaint,
    onPaintCursor,
    paintCursor,
    onPreviewError,
  });
  state.current = {
    project,
    previews,
    selectedId,
    paintMode,
    onSelect,
    onMove,
    onNudge,
    onPaint,
    onPaintCursor,
    paintCursor,
    onPreviewError,
  };

  useEffect(() => {
    const element = host.current;
    if (!element) {
      return;
    }
    const scene = new THREE.Scene();
    const camera = new THREE.PerspectiveCamera(40, 1, 0.1, 5000);
    camera.up.set(0, 0, 1);
    camera.position.set(180, -320, 240);
    const renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 1.5));
    element.appendChild(renderer.domElement);
    const controls = new OrbitControls(camera, renderer.domElement);
    controls.target.set(128, 128, 0);
    controls.update();

    const plate = new THREE.Mesh(
      new THREE.BoxGeometry(project.plate.width, project.plate.depth, 4),
      new THREE.MeshStandardMaterial({ color: 0xd7cfc2, roughness: 0.9 }),
    );
    plate.position.set(project.plate.width / 2, project.plate.depth / 2, -2);
    scene.add(plate);
    const grid = new THREE.GridHelper(256, 16, 0x8d8478, 0xc9c0b4);
    grid.rotation.x = Math.PI / 2;
    grid.position.set(128, 128, 0.02);
    scene.add(grid);
    scene.add(new THREE.AmbientLight(0xffffff, 0.7));
    const sun = new THREE.DirectionalLight(0xffffff, 1.2);
    sun.position.set(100, -200, 300);
    scene.add(sun);

    const meshes = new Map<string, THREE.Mesh>();
    const raycaster = new THREE.Raycaster();
    const pointer = new THREE.Vector2();
    const dragPlane = new THREE.Plane(new THREE.Vector3(0, 0, 1), 0);
    const hit = new THREE.Vector3();
    let dragging: {
      id: string;
      offsetX: number;
      offsetY: number;
      moved: boolean;
    } | null = null;
    let frame = 0;

    const resize = () => {
      const width = element.clientWidth;
      const height = element.clientHeight;
      camera.aspect = width / Math.max(height, 1);
      camera.updateProjectionMatrix();
      renderer.setSize(width, height, false);
    };
    resize();
    const observer = new ResizeObserver(resize);
    observer.observe(element);

    const applyMatrix = (mesh: THREE.Mesh, object: ModelObject) => {
      const place = placement(object);
      mesh.matrix.set(
        place.x[0],
        place.y[0],
        place.z[0],
        place.origin[0],
        place.x[1],
        place.y[1],
        place.z[1],
        place.origin[1],
        place.x[2],
        place.y[2],
        place.z[2],
        place.origin[2],
        0,
        0,
        0,
        1,
      );
      mesh.matrixAutoUpdate = false;
      mesh.matrixWorldNeedsUpdate = true;
    };

    const sync = () => {
      const current = state.current.project;
      const wanted = new Set(current.objects.map((object) => object.id));
      for (const [id, mesh] of meshes) {
        if (!wanted.has(id)) {
          scene.remove(mesh);
          mesh.geometry.dispose();
          meshes.delete(id);
        }
      }
      for (const object of current.objects) {
        let mesh = meshes.get(object.id);
        if (!mesh) {
          const geometry = new THREE.BufferGeometry();
          const material = new THREE.MeshStandardMaterial({
            color: current.filaments[object.filamentIndex]?.color ?? "#c4b8a5",
            roughness: 0.55,
            metalness: 0.02,
          });
          mesh = new THREE.Mesh(geometry, material);
          mesh.userData.id = object.id;
          scene.add(mesh);
          meshes.set(object.id, mesh);
          const preview = state.current.previews[object.id];
          if (preview && inDesktop()) {
            void loadPreview(preview, geometry).catch((error: unknown) => {
              const message =
                error instanceof Error
                  ? error.message
                  : "Could not load the preview mesh.";
              state.current.onPreviewError(message);
            });
          }
        }
        applyMatrix(mesh, object);
        const material = mesh.material as THREE.MeshStandardMaterial;
        material.emissive.set(
          object.id === state.current.selectedId ? 0x0f6e56 : 0x000000,
        );
        material.emissiveIntensity =
          object.id === state.current.selectedId ? 0.25 : 0;
        const cursor =
          state.current.paintMode !== "off" &&
          object.id === state.current.selectedId
            ? state.current.paintCursor
            : -1;
        const signature = `${object.supportPaint.length}:${object.seamPaint.length}:${object.fuzzyPaint.length}:${object.colorPaint.length}:${object.brimEars.length}:${cursor}:${object.supportPaint.at(-1)?.triangle ?? ""}`;
        if (
          mesh.userData.paintSig !== signature &&
          mesh.geometry.getAttribute("position")
        ) {
          paintVertices(mesh, object, cursor);
          mesh.userData.paintSig = signature;
        }
      }
    };

    const draw = () => {
      sync();
      controls.update();
      renderer.render(scene, camera);
      frame = requestAnimationFrame(draw);
    };
    frame = requestAnimationFrame(draw);

    const ndc = (event: PointerEvent) => {
      const rect = renderer.domElement.getBoundingClientRect();
      pointer.x = ((event.clientX - rect.left) / rect.width) * 2 - 1;
      pointer.y = -((event.clientY - rect.top) / rect.height) * 2 + 1;
    };

    const onDown = (event: PointerEvent) => {
      element.focus();
      ndc(event);
      raycaster.setFromCamera(pointer, camera);
      const hits = raycaster.intersectObjects([...meshes.values()]);
      const id = hits[0]?.object.userData.id as string | undefined;
      if (state.current.paintMode !== "off") {
        const triangle = hits[0]?.faceIndex;
        if (id && triangle != null && hits[0]) {
          const point = hits[0].point;
          state.current.onPaint(id, triangle, [point.x, point.y, point.z]);
        }
        return;
      }
      state.current.onSelect(id ?? null);
      if (!id) {
        return;
      }
      const object = state.current.project.objects.find(
        (item) => item.id === id,
      );
      if (!object || !raycaster.ray.intersectPlane(dragPlane, hit)) {
        return;
      }
      dragging = {
        id,
        offsetX: object.position[0] - hit.x,
        offsetY: object.position[1] - hit.y,
        moved: false,
      };
      controls.enabled = false;
    };
    const onMove = (event: PointerEvent) => {
      if (!dragging) {
        return;
      }
      ndc(event);
      raycaster.setFromCamera(pointer, camera);
      if (!raycaster.ray.intersectPlane(dragPlane, hit)) {
        return;
      }
      const object = state.current.project.objects.find(
        (item) => item.id === dragging?.id,
      );
      if (!object) {
        return;
      }
      dragging.moved = true;
      state.current.onMove(
        object.id,
        [
          hit.x + dragging.offsetX,
          hit.y + dragging.offsetY,
          object.position[2],
        ],
        false,
      );
    };
    const onUp = () => {
      if (dragging?.moved) {
        const object = state.current.project.objects.find(
          (item) => item.id === dragging?.id,
        );
        if (object) {
          state.current.onMove(object.id, object.position, true);
        }
      }
      dragging = null;
      controls.enabled = true;
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.target !== element) {
        return;
      }
      const id = state.current.selectedId;
      if (!id) {
        return;
      }
      const object = state.current.project.objects.find(
        (item) => item.id === id,
      );
      if (!object) {
        return;
      }
      if (state.current.paintMode !== "off") {
        const mesh = meshes.get(id);
        const count = (mesh?.geometry.getAttribute("position")?.count ?? 0) / 3;
        if (count < 1) {
          return;
        }
        const cursor = ((state.current.paintCursor % count) + count) % count;
        if (event.key === "ArrowRight" || event.key === "ArrowDown") {
          event.preventDefault();
          state.current.onPaintCursor((cursor + 1) % count);
          return;
        }
        if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
          event.preventDefault();
          state.current.onPaintCursor((cursor - 1 + count) % count);
          return;
        }
        if (event.key === "Enter" && mesh) {
          event.preventDefault();
          const attr = mesh.geometry.getAttribute("position");
          const base = cursor * 3;
          const local = new THREE.Vector3(
            (attr.getX(base) + attr.getX(base + 1) + attr.getX(base + 2)) / 3,
            (attr.getY(base) + attr.getY(base + 1) + attr.getY(base + 2)) / 3,
            (attr.getZ(base) + attr.getZ(base + 1) + attr.getZ(base + 2)) / 3,
          );
          local.applyMatrix4(mesh.matrix);
          state.current.onPaint(id, cursor, [local.x, local.y, local.z]);
        }
        return;
      }
      const step = event.shiftKey ? 10 : 1;
      const position: Vec3 = [...object.position];
      const rotationDeg: Vec3 = [...object.rotationDeg];
      if (event.key === "ArrowLeft") position[0] -= step;
      else if (event.key === "ArrowRight") position[0] += step;
      else if (event.key === "ArrowUp") position[1] += step;
      else if (event.key === "ArrowDown") position[1] -= step;
      else if (event.key === "PageUp") position[2] += step;
      else if (event.key === "PageDown") position[2] -= step;
      else if (event.key === "[") rotationDeg[2] -= 15;
      else if (event.key === "]") rotationDeg[2] += 15;
      else return;
      event.preventDefault();
      state.current.onNudge(id, position, rotationDeg);
    };
    renderer.domElement.addEventListener("pointerdown", onDown);
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    element.addEventListener("keydown", onKey);

    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
      renderer.domElement.removeEventListener("pointerdown", onDown);
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      element.removeEventListener("keydown", onKey);
      controls.dispose();
      renderer.dispose();
      element.removeChild(renderer.domElement);
    };
  }, [project.plate.width, project.plate.depth]);

  return (
    <button
      type="button"
      className="viewport"
      ref={host}
      aria-label="Plate view. Arrow keys nudge the selection. Page Up and Page Down change height. Bracket keys rotate."
    />
  );
}

function paintVertices(mesh: THREE.Mesh, object: ModelObject, cursor: number) {
  const position = mesh.geometry.getAttribute("position");
  if (!position) {
    return;
  }
  const colors = new Float32Array(position.count * 3);
  colors.fill(1);
  const tint = (triangle: number, red: number, green: number, blue: number) => {
    for (let corner = 0; corner < 3; corner += 1) {
      const vertex = triangle * 3 + corner;
      if (vertex >= position.count) {
        return;
      }
      colors[vertex * 3] = red;
      colors[vertex * 3 + 1] = green;
      colors[vertex * 3 + 2] = blue;
    }
  };
  for (const facet of object.supportPaint) {
    if (facet.state === 2) {
      tint(facet.triangle, 0.75, 0.2, 0.16);
    } else {
      tint(facet.triangle, 0.12, 0.62, 0.4);
    }
  }
  for (const triangle of object.seamPaint) {
    tint(triangle, 0.16, 0.36, 0.82);
  }
  for (const triangle of object.fuzzyPaint) {
    tint(triangle, 0.55, 0.35, 0.75);
  }
  if (cursor >= 0) {
    tint(cursor, 1, 0.85, 0.2);
  }
  for (const facet of object.colorPaint) {
    tint(
      facet.triangle,
      facet.state === 2 ? 0.15 : 0.85,
      facet.state === 2 ? 0.75 : 0.65,
      0.2,
    );
  }
  mesh.geometry.setAttribute("color", new THREE.BufferAttribute(colors, 3));
  const material = mesh.material as THREE.MeshStandardMaterial;
  material.vertexColors =
    cursor >= 0 ||
    object.supportPaint.length +
      object.seamPaint.length +
      object.fuzzyPaint.length +
      object.colorPaint.length >
      0;
  material.needsUpdate = true;
}

async function loadPreview(path: string, geometry: THREE.BufferGeometry) {
  const url = await assetUrl(path);
  const response = await fetch(url);
  if (!response.ok) {
    throw new Error(`Could not load the preview mesh (${response.status}).`);
  }
  const positions = positionsFromMesh(await response.arrayBuffer());
  geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  geometry.computeVertexNormals();
}
