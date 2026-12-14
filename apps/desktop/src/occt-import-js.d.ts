declare module "occt-import-js" {
  interface OcctMesh {
    name?: string;
    attributes?: { position?: { array?: ArrayLike<number> } };
    index?: { array?: ArrayLike<number> };
  }

  interface OcctModule {
    ReadStepFile(
      content: Uint8Array,
      params: null,
    ): { success: boolean; meshes?: OcctMesh[] };
  }

  export default function occtimportjs(options?: {
    locateFile?: (file: string) => string;
  }): Promise<OcctModule>;
}
