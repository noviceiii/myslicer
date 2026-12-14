export type Vec3 = [number, number, number];

export interface SettingOption {
  value: string;
  label: string;
}

export interface Setting {
  id: string;
  scope: "process" | "filament" | string;
  group: string;
  label: string;
  description: string;
  level: "basic" | "advanced" | string;
  kind: "number" | "bool" | "enum" | "text" | string;
  default: number | boolean | string;
  orca: string;
  unit?: string;
  min?: number;
  max?: number;
  step?: number;
  options?: SettingOption[];
}

export interface Catalog {
  version: number;
  settings: Setting[];
}

export interface Plate {
  width: number;
  depth: number;
  height: number;
  origin: string;
}

export interface ModelObject {
  id: string;
  name: string;
  sourcePath: string;
  position: Vec3;
  rotationDeg: Vec3;
  scale: Vec3;
  center: Vec3;
  boundsMin: Vec3;
  boundsMax: Vec3;
  filamentIndex: number;
  plateId: string;
  supportPaint: Array<{ triangle: number; state: number }>;
  seamPaint: number[];
  fuzzyPaint: number[];
  colorPaint: Array<{ triangle: number; state: number }>;
  brimEars: Array<{ x: number; y: number; z: number; radius: number }>;
  layerBands: Array<{ zLow: number; zHigh: number; height: number }>;
}

export interface Filament {
  id: string;
  material: string;
  color: string;
  spoolId: string | null;
  settings: Record<string, number | boolean | string>;
}

export interface WorkPlate {
  id: string;
  name: string;
}

export interface Project {
  version: number;
  name: string;
  printerId: string;
  plate: Plate;
  plates: WorkPlate[];
  objects: ModelObject[];
  process: Record<string, number | boolean | string>;
  filaments: Filament[];
}

export interface ImportedModel {
  object: ModelObject;
  previewPath: string;
}

export interface EngineStatus {
  found: boolean;
  path: string | null;
  source: string | null;
  message: string;
  preset: string | null;
}

export interface SavedPrinter {
  id: string;
  name: string;
  host: string;
  serial: string;
  model: string;
  connection: string;
}

export interface Spool {
  id: string;
  name: string;
  material: string;
  color: string;
  remainingGrams: number;
}

export interface AmsLayout {
  printerSerial: string;
  slots: Array<string | null>;
}

export interface AppConfig {
  enginePath: string | null;
  printerPreset: string | null;
  printers: SavedPrinter[];
  spools: Spool[];
  ams: AmsLayout[];
}

export interface Startup {
  project: Project;
  warnings: string[];
  secretBackend: string;
  config: AppConfig;
  version: string;
}

export interface PrinterStatus {
  gcodeState: string;
  percent: number | null;
  remainingMinutes: number | null;
  layer: number | null;
  totalLayers: number | null;
  subtaskName: string;
  nozzleTemp: number | null;
  nozzleTarget: number | null;
  bedTemp: number | null;
  bedTarget: number | null;
  chamberTemp: number | null;
  printError: number | null;
  wifiSignal: string | null;
}

export interface SliceReport {
  outputPath: string;
  predictionSeconds: number | null;
  filamentGrams: number | null;
  logTail: string;
  warning: string | null;
}
