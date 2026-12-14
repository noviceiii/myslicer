export interface OcctMesh {
  name?: string;
  attributes?: { position?: { array?: ArrayLike<number> } };
  index?: { array?: ArrayLike<number> };
}

export interface TessellatedMesh {
  name: string;
  vertices: number[];
}

export function trianglesFromStepMeshes(meshes: OcctMesh[]): TessellatedMesh[] {
  const tessellated: TessellatedMesh[] = [];
  meshes.forEach((mesh, meshIndex) => {
    const position = mesh.attributes?.position?.array;
    if (!position) {
      return;
    }
    const vertices: number[] = [];
    const index = mesh.index?.array;
    if (index && index.length >= 3) {
      for (let cursor = 0; cursor + 2 < index.length; cursor += 3) {
        for (const corner of [
          index[cursor],
          index[cursor + 1],
          index[cursor + 2],
        ]) {
          const offset = Number(corner) * 3;
          vertices.push(
            Number(position[offset] ?? 0),
            Number(position[offset + 1] ?? 0),
            Number(position[offset + 2] ?? 0),
          );
        }
      }
    } else {
      for (let cursor = 0; cursor + 8 < position.length; cursor += 9) {
        for (let offset = 0; offset < 9; offset += 1) {
          vertices.push(Number(position[cursor + offset] ?? 0));
        }
      }
    }
    if (vertices.length >= 9) {
      tessellated.push({
        name: mesh.name?.trim() || `STEP ${meshIndex + 1}`,
        vertices,
      });
    }
  });
  return tessellated;
}

export function decodeBase64(encoded: string): Uint8Array {
  const binary = atob(encoded);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  return bytes;
}

export async function tessellateStep(
  bytes: Uint8Array,
): Promise<TessellatedMesh[]> {
  const wasmUrl = (await import("occt-import-js/dist/occt-import-js.wasm?url"))
    .default;
  const occtimportjs = (await import("occt-import-js")).default;
  const occt = await occtimportjs({
    locateFile: () => wasmUrl,
  });
  const result = occt.ReadStepFile(bytes, null) as {
    success?: boolean;
    meshes?: OcctMesh[];
  };
  if (!result.success) {
    throw new Error("OpenCascade could not read this STEP file.");
  }
  const meshes = trianglesFromStepMeshes(result.meshes ?? []);
  if (meshes.length === 0) {
    throw new Error("The STEP file has no solid to place on the plate.");
  }
  return meshes;
}
