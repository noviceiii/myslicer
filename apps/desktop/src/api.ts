import type {
  AppConfig,
  EngineStatus,
  ImportedModel,
  PrinterStatus,
  Project,
  SavedPrinter,
  SliceReport,
  Spool,
  Startup,
  Vec3,
} from "./types";

export function inDesktop(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function command<T>(
  name: string,
  args?: Record<string, unknown>,
): Promise<T> {
  if (!inDesktop()) {
    throw new Error("This action needs the MySlicer desktop window.");
  }
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(name, args);
}

export const api = {
  startup: () => command<Startup>("startup"),
  engineStatus: () => command<EngineStatus>("engine_status"),
  setEnginePath: (path: string | null) =>
    command<EngineStatus>("set_engine_path", { path }),
  setPrinterPreset: (path: string | null) =>
    command<void>("set_printer_preset", { path }),
  importModel: (path: string) =>
    command<ImportedModel[]>("import_model", { path }),
  importTriangles: (name: string, vertices: number[]) =>
    command<ImportedModel>("import_triangles", { name, vertices }),
  readModelBytes: (path: string) =>
    command<string>("read_model_bytes", { path }),
  insertCube: () => command<ImportedModel>("insert_cube"),
  insertCalibration: (kind: string) =>
    command<ImportedModel>("insert_calibration", { kind }),
  cut: (
    placement: {
      path: string;
      center: Vec3;
      rotationDeg: Vec3;
      scale: Vec3;
      position: Vec3;
    },
    worldZ: number,
  ) => command<ImportedModel[]>("cut_model", { placement, worldZ }),
  measure: (placement: {
    path: string;
    center: Vec3;
    rotationDeg: Vec3;
    scale: Vec3;
    position: Vec3;
  }) =>
    command<{
      width: number;
      depth: number;
      height: number;
      volume: number;
      triangles: number;
    }>("measure_model", { placement }),
  emboss: (
    placement: {
      path: string;
      center: Vec3;
      rotationDeg: Vec3;
      scale: Vec3;
      position: Vec3;
    },
    text: string,
    depth: number,
  ) => command<ImportedModel>("emboss_model", { placement, text, depth }),
  boolean: (
    left: {
      path: string;
      center: Vec3;
      rotationDeg: Vec3;
      scale: Vec3;
      position: Vec3;
    },
    right: {
      path: string;
      center: Vec3;
      rotationDeg: Vec3;
      scale: Vec3;
      position: Vec3;
    },
    operation: "union" | "difference" | "intersection",
  ) => command<ImportedModel>("boolean_models", { left, right, operation }),
  arrange: (
    items: Array<{ id: string; width: number; depth: number }>,
    gap: number,
  ) =>
    command<{
      placed: Array<{ id: string; centerX: number; centerY: number }>;
      unplaced: string[];
    }>("arrange_on_plate", { items, gap }),
  layFlat: (path: string, scale: Vec3, position: Vec3) =>
    command<{ rotationDeg: Vec3; position: Vec3 }>("lay_flat", {
      path,
      scale,
      position,
    }),
  seat: (path: string, rotationDeg: Vec3, scale: Vec3, position: Vec3) =>
    command<Vec3>("seat", { path, rotationDeg, scale, position }),
  saveProject: (project: Project, destination: string) =>
    command<void>("save_project", { project, destination }),
  openProject: (path: string) =>
    command<{ project: Project; previews: ImportedModel[] }>("open_project", {
      path,
    }),
  slice: (project: Project, plateId: string) =>
    command<SliceReport>("slice", { project, plateId }),
  previewLayer: (path: string, layer: number) =>
    command<{
      layerIndex: number;
      layerCount: number;
      z: number;
      truncated: boolean;
      segments: Array<{
        x1: number;
        y1: number;
        x2: number;
        y2: number;
        travel: boolean;
      }>;
    }>("preview_layer", { path, layer }),
  connectorCapabilities: () =>
    command<{
      id: string;
      vendor: string;
      discover: boolean;
      connect: boolean;
      cloud: boolean;
      status: boolean;
      upload: boolean;
      start: boolean;
      pause: boolean;
      stop: boolean;
      camera: boolean;
      ams: boolean;
    }>("connector_capabilities"),
  libraryMachines: () =>
    command<{
      machines: Array<{
        id: string;
        vendor: string;
        name: string;
        bedWidthMm: number;
        bedDepthMm: number;
        bedHeightMm: number;
        filamentCount: number;
        processCount: number;
      }>;
      errors: string[];
    }>("list_library_machines"),
  discover: (timeoutMs: number) =>
    command<{
      rejected: number;
      printers: Array<{
        serial: string;
        host: string;
        model: string;
        name: string;
        connect: string;
        firmware: string;
      }>;
    }>("discover_printers", { timeoutMs }),
  savePrinter: (printer: {
    name: string;
    host: string;
    serial: string;
    model: string;
    accessCode: string;
    connection: string;
  }) => command<SavedPrinter>("save_printer", printer),
  forgetPrinter: (serial: string) =>
    command<void>("forget_printer", { serial }),
  connect: (serial: string) => command<void>("connect_printer", { serial }),
  disconnect: () => command<void>("disconnect_printer"),
  printerStatus: () =>
    command<{
      connected: boolean;
      error: string | null;
      status: PrinterStatus | null;
    }>("printer_status"),
  control: (action: "pause" | "resume" | "stop") =>
    command<void>("printer_control", { action }),
  sendPrint: (
    serial: string,
    filePath: string,
    plate: number,
    slots: number[],
  ) => command<void>("send_print", { serial, filePath, plate, slots }),
  cloudLogin: (region: string, account: string, password: string) =>
    command<{
      signedIn: boolean;
      codeSent: boolean;
      authenticator: boolean;
      tfaKey: string;
      message: string;
    }>("cloud_login", {
      region,
      account,
      password,
    }),
  cloudTfa: (region: string, tfaKey: string, code: string) =>
    command<{ signedIn: boolean; message: string }>("cloud_submit_tfa", {
      region,
      tfaKey,
      code,
    }),
  cloudCode: (region: string, account: string, code: string) =>
    command<{ signedIn: boolean; codeSent: boolean; message: string }>(
      "cloud_submit_code",
      {
        region,
        account,
        code,
      },
    ),
  cloudDevices: (region: string) =>
    command<
      Array<{
        serial: string;
        name: string;
        online: boolean;
        model: string;
        hasAccessCode: boolean;
      }>
    >("cloud_devices", { region }),
  saveSpool: (spool: Spool) => command<Spool>("save_spool", { spool }),
  deleteSpool: (id: string) => command<void>("delete_spool", { id }),
  setAms: (printerSerial: string, slots: Array<string | null>) =>
    command<void>("set_ams", { layout: { printerSerial, slots } }),
  camera: (serial: string) => command<string>("camera_snapshot", { serial }),
  startCamera: (serial: string) =>
    command<string>("start_camera_stream", { serial }),
  stopCamera: () => command<void>("stop_camera_stream"),
};

export async function assetUrl(path: string): Promise<string> {
  const { convertFileSrc } = await import("@tauri-apps/api/core");
  return convertFileSrc(path);
}

export type { AppConfig };
