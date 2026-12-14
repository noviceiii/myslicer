import { lazy, Suspense, useEffect, useMemo, useRef, useState } from "react";
import catalogFile from "../../../shared/settings-catalog.json";
import { api, inDesktop } from "./api";
import { commit, historyOf, redo, undo, type History } from "./lib/history";
import { searchSettings } from "./lib/search";
import { decodeBase64, tessellateStep } from "./lib/step";
import { footprint, localPoint, outsidePlate } from "./lib/transform";
import type { PaintMode } from "./view/Viewport";
import type {
  AppConfig,
  Catalog,
  EngineStatus,
  ImportedModel,
  ModelObject,
  PrinterStatus,
  Project,
  SavedPrinter,
  Setting,
  SliceReport,
  Spool,
  Vec3,
} from "./types";
const Viewport = lazy(() =>
  import("./view/Viewport").then((module) => ({ default: module.Viewport })),
);

const catalog = catalogFile as Catalog;

type Mode = "prepare" | "preview" | "printers" | "filaments";

export function App() {
  const [mode, setMode] = useState<Mode>("prepare");
  const [history, setHistory] = useState<History<Project> | null>(null);
  const [previews, setPreviews] = useState<Record<string, string>>({});
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [paintMode, setPaintMode] = useState<PaintMode>("off");
  const [paintCursor, setPaintCursor] = useState(0);
  const [earRadius, setEarRadius] = useState(8);
  const [showAdvanced, setShowAdvanced] = useState(false);
  const [query, setQuery] = useState("");
  const [palette, setPalette] = useState(false);
  const [shortcuts, setShortcuts] = useState(false);
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [engine, setEngine] = useState<EngineStatus | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [slice, setSlice] = useState<SliceReport | null>(null);
  const [printers, setPrinters] = useState<SavedPrinter[]>([]);
  const [connector, setConnector] = useState<{
    vendor: string;
    discover: boolean;
    cloud: boolean;
    camera: boolean;
    ams: boolean;
  } | null>(null);
  const [machines, setMachines] = useState<
    Array<{
      id: string;
      vendor: string;
      name: string;
      bedWidthMm: number;
      bedDepthMm: number;
      bedHeightMm: number;
      filamentCount: number;
      processCount: number;
    }>
  >([]);
  const [status, setStatus] = useState<PrinterStatus | null>(null);
  const [connected, setConnected] = useState(false);
  const [activePlate, setActivePlate] = useState("plate-1");
  const previousPrintState = useRef<string | null>(null);
  const [layer, setLayer] = useState(0);
  const [layerView, setLayerView] = useState<string>(
    "Slice the plate to preview toolpaths.",
  );
  const dragOrigin = useRef<Project | null>(null);
  const actions = useRef({
    import: async () => {},
    open: async () => {},
    save: async () => {},
    slice: async () => {},
    deleteSelected: () => {},
  });
  const project = history?.present ?? null;

  useEffect(() => {
    if (!inDesktop()) {
      setHistory(historyOf(demoProject()));
      setNotice(
        "This window is the interface only. Printer, cloud, and slicing commands run in the desktop app.",
      );
      return;
    }
    void (async () => {
      try {
        const start = await api.startup();
        setHistory(historyOf(start.project));
        setConfig(start.config);
        const caps = await api.connectorCapabilities();
        setConnector(caps);
        try {
          const library = await api.libraryMachines();
          setMachines(library.machines);
          if (library.errors.length > 0) {
            setNotice(
              `${library.machines.length} printer profiles loaded. ${library.errors.length} vendor files could not be read.`,
            );
          }
        } catch (reason: unknown) {
          setNotice(messageOf(reason));
        }
        setPrinters(start.config.printers);
        setEngine(await api.engineStatus());
        if (start.warnings.length > 0) {
          setNotice(start.warnings.join(" "));
        }
      } catch (reason) {
        setError(messageOf(reason));
      }
    })();
  }, []);

  useEffect(() => {
    if (!connected) {
      return;
    }
    const timer = window.setInterval(() => {
      void api
        .printerStatus()
        .then((next) => {
          setStatus(next.status);
          setConnected(next.connected);
          const stateName = next.status?.gcodeState ?? null;
          const previous = previousPrintState.current;
          if (
            previous &&
            previous !== stateName &&
            (stateName === "FINISH" || stateName === "FAILED")
          ) {
            void notifyJob(stateName, next.status?.subtaskName ?? "");
          }
          previousPrintState.current = stateName;
          if (next.error) {
            setError(next.error);
          }
        })
        .catch((reason: unknown) => setError(messageOf(reason)));
    }, 3000);
    return () => window.clearInterval(timer);
  }, [connected]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const meta = event.metaKey || event.ctrlKey;
      const target = event.target as HTMLElement | null;
      const typing =
        target?.tagName === "INPUT" ||
        target?.tagName === "TEXTAREA" ||
        target?.tagName === "SELECT";
      if (meta && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setPalette(true);
      } else if (meta && event.key.toLowerCase() === "j") {
        event.preventDefault();
        setShowAdvanced((value) => !value);
      } else if (meta && event.key === "Enter") {
        event.preventDefault();
        void actions.current.slice();
      } else if (
        !typing &&
        meta &&
        event.key.toLowerCase() === "z" &&
        event.shiftKey
      ) {
        event.preventDefault();
        setHistory((value) => (value ? redo(value) : value));
      } else if (!typing && meta && event.key.toLowerCase() === "z") {
        event.preventDefault();
        setHistory((value) => (value ? undo(value) : value));
      } else if (
        !typing &&
        (event.key === "Delete" || event.key === "Backspace")
      ) {
        event.preventDefault();
        actions.current.deleteSelected();
      } else if (event.key === "Escape") {
        setPalette(false);
        setShortcuts(false);
      }
    };
    const onMenu = (event: Event) => {
      const action = (event as CustomEvent<string>).detail;
      if (action === "undo")
        setHistory((value) => (value ? undo(value) : value));
      if (action === "redo")
        setHistory((value) => (value ? redo(value) : value));
      if (action === "import") void actions.current.import();
      if (action === "open") void actions.current.open();
      if (action === "save") void actions.current.save();
      if (action === "slice") void actions.current.slice();
      if (action === "search") setPalette(true);
      if (action === "advanced") setShowAdvanced((value) => !value);
      if (action === "shortcuts") setShortcuts(true);
      if (
        action === "prepare" ||
        action === "preview" ||
        action === "printers" ||
        action === "filaments"
      ) {
        setMode(action);
      }
    };
    window.addEventListener("keydown", onKey);
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    if (inDesktop()) {
      void import("@tauri-apps/api/event").then(({ listen }) =>
        listen<string>("menu-action", (event) => {
          onMenu(new CustomEvent("menu", { detail: event.payload }));
        }).then((stop) => {
          if (cancelled) {
            stop();
          } else {
            unlisten = stop;
          }
        }),
      );
    }
    return () => {
      cancelled = true;
      window.removeEventListener("keydown", onKey);
      unlisten?.();
    };
  }, []);

  const matches = useMemo(
    () => searchSettings(catalog.settings, query, showAdvanced),
    [query, showAdvanced],
  );
  const selected =
    project?.objects.find((object) => object.id === selectedId) ?? null;
  actions.current = {
    import: onImport,
    open: onOpen,
    save: onSave,
    slice: onSlice,
    deleteSelected: () => {
      if (!selectedId) {
        return;
      }
      edit((current) => ({
        ...current,
        objects: current.objects.filter((object) => object.id !== selectedId),
      }));
      setSelectedId(null);
    },
  };

  function edit(update: (project: Project) => Project) {
    setHistory((value) =>
      value ? commit(value, update(value.present)) : value,
    );
  }

  async function run(work: () => Promise<void>) {
    try {
      await work();
    } catch (reason) {
      setError(messageOf(reason));
    }
  }

  function addImported(imported: ImportedModel[]) {
    setPreviews((current) => {
      const next = { ...current };
      for (const item of imported) {
        next[item.object.id] = item.previewPath;
      }
      return next;
    });
    edit((current) => ({
      ...current,
      objects: [
        ...current.objects,
        ...imported.map((item) => ({ ...item.object, plateId: activePlate })),
      ],
    }));
    setSelectedId(imported[0]?.object.id ?? null);
    setMode("prepare");
  }

  function replaceWith(removeIds: string[], imported: ImportedModel[]) {
    setPreviews((current) => {
      const next = { ...current };
      for (const id of removeIds) {
        delete next[id];
      }
      for (const item of imported) {
        next[item.object.id] = item.previewPath;
      }
      return next;
    });
    edit((current) => ({
      ...current,
      objects: [
        ...current.objects.filter((object) => !removeIds.includes(object.id)),
        ...imported.map((item) => ({ ...item.object, plateId: activePlate })),
      ],
    }));
    setSelectedId(imported[0]?.object.id ?? null);
  }

  function paintFacet(id: string, triangle: number, point: Vec3) {
    edit((current) => {
      const mode = paintMode;
      let supportType = current.process.support_type;
      if (mode === "support-enforcer" || mode === "support-blocker") {
        if (supportType === "tree(auto)") supportType = "tree(manual)";
        if (supportType === "normal(auto)") supportType = "normal(manual)";
      }
      let fuzzySkin = current.process.fuzzy_skin;
      if (
        mode === "fuzzy" &&
        (fuzzySkin === "disabled_fuzzy" || fuzzySkin === undefined)
      ) {
        fuzzySkin = "none";
      }
      let brimType = current.process.brim_type;
      if (mode === "brim-ear") {
        brimType = "brim_ears";
      }
      return {
        ...current,
        process: {
          ...current.process,
          support_type: supportType,
          fuzzy_skin: fuzzySkin,
          brim_type: brimType,
        },
        objects: current.objects.map((object) => {
          if (object.id !== id) return object;
          if (mode === "seam") {
            return object.seamPaint.includes(triangle)
              ? object
              : { ...object, seamPaint: [...object.seamPaint, triangle] };
          }
          if (mode === "fuzzy") {
            return object.fuzzyPaint.includes(triangle)
              ? object
              : { ...object, fuzzyPaint: [...object.fuzzyPaint, triangle] };
          }
          if (mode === "brim-ear") {
            const here = localPoint(object, point);
            return {
              ...object,
              brimEars: [
                ...object.brimEars,
                { x: here[0], y: here[1], z: here[2], radius: earRadius },
              ],
            };
          }
          if (mode === "color-1" || mode === "color-2") {
            const state = mode === "color-2" ? 2 : 1;
            return {
              ...object,
              colorPaint: [
                ...object.colorPaint.filter(
                  (facet) => facet.triangle !== triangle,
                ),
                { triangle, state },
              ],
            };
          }
          const state = mode === "support-blocker" ? 2 : 1;
          return {
            ...object,
            supportPaint: [
              ...object.supportPaint.filter(
                (facet) => facet.triangle !== triangle,
              ),
              { triangle, state },
            ],
          };
        }),
      };
    });
  }

  async function onImport() {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const picked = await open({
      multiple: false,
      filters: [
        { name: "3D model", extensions: ["stl", "3mf", "step", "stp"] },
      ],
    });
    if (typeof picked !== "string") {
      return;
    }
    const lower = picked.toLowerCase();
    if (lower.endsWith(".step") || lower.endsWith(".stp")) {
      await run(async () => {
        const encoded = await api.readModelBytes(picked);
        const meshes = await tessellateStep(decodeBase64(encoded));
        const imported = [];
        for (const mesh of meshes) {
          imported.push(await api.importTriangles(mesh.name, mesh.vertices));
        }
        addImported(imported);
      });
      return;
    }
    await run(async () => addImported(await api.importModel(picked)));
  }

  async function onOpen() {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const picked = await open({
      multiple: false,
      filters: [{ name: "MySlicer project", extensions: ["myslicer"] }],
    });
    if (typeof picked !== "string") {
      return;
    }
    await run(async () => {
      const opened = await api.openProject(picked);
      setHistory(historyOf(opened.project));
      setPreviews(
        Object.fromEntries(
          opened.previews.map((item) => [item.object.id, item.previewPath]),
        ),
      );
      setNotice(`Opened ${picked}.`);
    });
  }

  async function onSave() {
    if (!project) return;
    const { save } = await import("@tauri-apps/plugin-dialog");
    const destination = await save({
      defaultPath: `${project.name}.myslicer`,
      filters: [{ name: "MySlicer project", extensions: ["myslicer"] }],
    });
    if (typeof destination !== "string") {
      return;
    }
    await run(async () => {
      await api.saveProject(project, destination);
      setNotice(`Saved ${destination}.`);
    });
  }

  async function onSlice() {
    if (!project) return;
    const onPlate = project.objects.filter(
      (object) => object.plateId === activePlate,
    );
    if (onPlate.length === 0) {
      setError("Add a model to this plate before slicing.");
      return;
    }
    setBusy("Slicing with the bundled engine…");
    await run(async () => {
      const report = await api.slice(project, activePlate);
      setSlice(report);
      setMode("preview");
      setLayer(0);
      setNotice(report.warning);
      await loadLayer(report.outputPath, 0);
    });
    setBusy(null);
  }

  async function loadLayer(path: string, index: number) {
    const view = await api.previewLayer(path, index);
    const lines = view.segments
      .slice(0, 400)
      .map(
        (segment) =>
          `${segment.travel ? "travel" : "extrude"} ${segment.x1.toFixed(1)},${segment.y1.toFixed(1)} → ${segment.x2.toFixed(1)},${segment.y2.toFixed(1)}`,
      )
      .join("\n");
    setLayerView(
      `Layer ${view.layerIndex + 1} of ${view.layerCount} at Z ${view.z.toFixed(2)} mm.${view.truncated ? " This layer was shortened for the preview." : ""}\n${lines}`,
    );
    setLayer(view.layerIndex);
  }

  function moveObject(id: string, position: Vec3, commitMove: boolean) {
    setHistory((value) => {
      if (!value) return value;
      const next: Project = {
        ...value.present,
        objects: value.present.objects.map((object) =>
          object.id === id ? { ...object, position } : object,
        ),
      };
      if (!commitMove) {
        if (!dragOrigin.current) {
          dragOrigin.current = value.present;
        }
        return { ...value, present: next };
      }
      const origin = dragOrigin.current ?? value.present;
      dragOrigin.current = null;
      return commit({ ...value, present: origin }, next);
    });
  }

  const groups = groupSettings(
    matches.filter(
      (setting) => setting.scope === "process" || setting.scope === "filament",
    ),
  );

  return (
    <div className="app">
      <header className="topbar">
        <div className="brand">MySlicer</div>
        <input
          aria-label="Project name"
          className="name"
          value={project?.name ?? ""}
          onChange={(event) =>
            edit((current) => ({ ...current, name: event.target.value }))
          }
        />
        <button
          type="button"
          className="primary"
          onClick={() => void onSlice()}
          disabled={busy !== null}
        >
          {busy ?? "Slice"}
        </button>
        <div
          className={`chip ${engine?.found ? "ok" : "warn"}`}
          title={
            engine?.message ??
            "The slicing engine ships inside the desktop build."
          }
        >
          {engine == null
            ? inDesktop()
              ? "Checking engine"
              : "Preview"
            : engine.found
              ? engine.source === "bundled"
                ? "Engine bundled"
                : "Engine ready"
              : "Engine not built"}
        </div>
        <div className="chip">
          {connected ? (status?.gcodeState ?? "Connected") : "No printer"}
        </div>
      </header>
      {error ? (
        <div className="banner error" role="alert">
          <span>{error}</span>
          <button type="button" onClick={() => setError(null)}>
            Dismiss
          </button>
        </div>
      ) : null}
      {notice ? (
        <div className="banner" role="status">
          <span>{notice}</span>
          <button type="button" onClick={() => setNotice(null)}>
            Dismiss
          </button>
        </div>
      ) : null}
      <div className="shell">
        <nav className="rail" aria-label="Workspaces">
          <RailButton
            current={mode}
            id="prepare"
            label="Prepare"
            onClick={setMode}
          />
          <RailButton
            current={mode}
            id="preview"
            label="Preview"
            onClick={setMode}
          />
          <RailButton
            current={mode}
            id="printers"
            label="Printers"
            onClick={setMode}
          />
          <RailButton
            current={mode}
            id="filaments"
            label="Filament"
            onClick={setMode}
          />
        </nav>
        <main className="stage">
          {mode === "prepare" && project ? (
            <div className="prepare">
              <div className="plates" role="tablist" aria-label="Build plates">
                {(project.plates ?? [{ id: "plate-1", name: "Plate 1" }]).map(
                  (plate) => (
                    <button
                      key={plate.id}
                      type="button"
                      role="tab"
                      aria-selected={plate.id === activePlate}
                      onClick={() => setActivePlate(plate.id)}
                    >
                      {plate.name}
                    </button>
                  ),
                )}
                <button
                  type="button"
                  onClick={() => {
                    const id = `plate-${(project.plates?.length ?? 1) + 1}`;
                    edit((current) => ({
                      ...current,
                      plates: [
                        ...(current.plates ?? []),
                        {
                          id,
                          name: `Plate ${(current.plates?.length ?? 1) + 1}`,
                        },
                      ],
                    }));
                    setActivePlate(id);
                  }}
                >
                  Add plate
                </button>
              </div>
              <Suspense
                fallback={
                  <p className="viewport-fallback">Opening the plate…</p>
                }
              >
                <Viewport
                  project={{
                    ...project,
                    objects: project.objects.filter(
                      (object) => object.plateId === activePlate,
                    ),
                  }}
                  previews={previews}
                  selectedId={selectedId}
                  paintMode={paintMode}
                  onSelect={setSelectedId}
                  onMove={moveObject}
                  onNudge={(id, position, rotationDeg) =>
                    edit((current) => ({
                      ...current,
                      objects: current.objects.map((object) =>
                        object.id === id
                          ? { ...object, position, rotationDeg }
                          : object,
                      ),
                    }))
                  }
                  onPaint={paintFacet}
                  onPaintCursor={setPaintCursor}
                  paintCursor={paintCursor}
                  onPreviewError={setError}
                />
              </Suspense>
            </div>
          ) : null}
          {mode === "preview" ? (
            <Preview
              report={slice}
              text={layerView}
              layer={layer}
              onLayer={(index) =>
                slice && void run(() => loadLayer(slice.outputPath, index))
              }
            />
          ) : null}
          {mode === "printers" ? (
            <Printers
              printers={printers}
              status={status}
              connected={connected}
              connector={connector}
              onChange={() =>
                void run(async () => {
                  const start = await api.startup();
                  setPrinters(start.config.printers);
                  setConfig(start.config);
                })
              }
              onError={setError}
              onNotice={setNotice}
              onConnected={(value) => {
                setConnected(value);
              }}
              slicePath={slice?.outputPath ?? null}
            />
          ) : null}
          {mode === "filaments" && project && config ? (
            <Filaments
              config={config}
              showAms={connector?.ams !== false}
              onConfig={setConfig}
              onError={setError}
              onNotice={setNotice}
            />
          ) : null}
        </main>
        <aside className="inspector">
          {mode === "prepare" && project ? (
            <PrepareInspector
              project={project}
              selected={selected}
              showAdvanced={showAdvanced}
              groups={groups}
              onToggleAdvanced={() => setShowAdvanced((value) => !value)}
              onSearch={() => setPalette(true)}
              onImport={() => void onImport()}
              onCube={() =>
                void run(async () => addImported([await api.insertCube()]))
              }
              onArrange={() =>
                void run(async () => {
                  const items = project.objects.map((object) => {
                    const size = footprint(object);
                    return {
                      id: object.id,
                      width: size.width,
                      depth: size.depth,
                    };
                  });
                  const result = await api.arrange(items, 2);
                  if (result.unplaced.length > 0) {
                    setError(
                      `These objects do not fit the plate: ${result.unplaced.join(", ")}.`,
                    );
                  }
                  edit((current) => ({
                    ...current,
                    objects: current.objects.map((object) => {
                      const place = result.placed.find(
                        (item) => item.id === object.id,
                      );
                      return place
                        ? {
                            ...object,
                            position: [
                              place.centerX,
                              place.centerY,
                              object.position[2],
                            ] as Vec3,
                          }
                        : object;
                    }),
                  }));
                })
              }
              onLayFlat={() =>
                selected &&
                void run(async () => {
                  const pose = await api.layFlat(
                    selected.sourcePath,
                    selected.scale,
                    selected.position,
                  );
                  edit((current) => ({
                    ...current,
                    objects: current.objects.map((object) =>
                      object.id === selected.id
                        ? {
                            ...object,
                            rotationDeg: pose.rotationDeg,
                            position: pose.position,
                          }
                        : object,
                    ),
                  }));
                })
              }
              onSeat={() =>
                selected &&
                void run(async () => {
                  const position = await api.seat(
                    selected.sourcePath,
                    selected.rotationDeg,
                    selected.scale,
                    selected.position,
                  );
                  edit((current) => ({
                    ...current,
                    objects: current.objects.map((object) =>
                      object.id === selected.id
                        ? { ...object, position }
                        : object,
                    ),
                  }));
                })
              }
              machines={machines}
              onEdit={edit}
              paintMode={paintMode}
              onPaintMode={setPaintMode}
              onMeasure={() => {
                if (!selected) return;
                void run(async () => {
                  const measured = await api.measure(placementOf(selected));
                  setNotice(
                    `${selected.name} is ${measured.width.toFixed(1)} × ${measured.depth.toFixed(1)} × ${measured.height.toFixed(1)} mm, about ${measured.volume.toFixed(0)} mm³, ${measured.triangles} triangles.`,
                  );
                });
              }}
              earRadius={earRadius}
              onEarRadius={setEarRadius}
              onEmboss={(text, depth) => {
                if (!selected) return;
                void run(async () => {
                  const raised = await api.emboss(
                    placementOf(selected),
                    text,
                    depth,
                  );
                  replaceWith([selected.id], [raised]);
                });
              }}
              onClearPaint={() => {
                if (!selected) return;
                edit((current) => ({
                  ...current,
                  objects: current.objects.map((object) =>
                    object.id === selected.id
                      ? {
                          ...object,
                          supportPaint: [],
                          seamPaint: [],
                          fuzzyPaint: [],
                          colorPaint: [],
                          brimEars: [],
                        }
                      : object,
                  ),
                }));
              }}
              onCut={(worldZ) => {
                if (!selected) return;
                void run(async () => {
                  const parts = await api.cut(placementOf(selected), worldZ);
                  replaceWith([selected.id], parts);
                });
              }}
              onBoolean={(operation, targetId) => {
                if (!selected || !project) return;
                const target = project.objects.find(
                  (object) => object.id === targetId,
                );
                if (!target) return;
                void run(async () => {
                  const result = await api.boolean(
                    placementOf(selected),
                    placementOf(target),
                    operation,
                  );
                  const remove =
                    operation === "difference"
                      ? [selected.id]
                      : [selected.id, target.id];
                  replaceWith(remove, [result]);
                });
              }}
              onCalibration={(kind) =>
                void run(async () =>
                  addImported([await api.insertCalibration(kind)]),
                )
              }
              onDelete={() => {
                if (!selected) return;
                edit((current) => ({
                  ...current,
                  objects: current.objects.filter(
                    (object) => object.id !== selected.id,
                  ),
                }));
                setSelectedId(null);
              }}
              overflow={
                selected
                  ? outsidePlate(
                      selected,
                      project.plate.width,
                      project.plate.depth,
                    )
                  : false
              }
            />
          ) : (
            <div className="panel">
              <h2>Settings</h2>
              <p>
                Object placement and slice settings stay on Prepare. Printer and
                filament pages keep their own forms.
              </p>
              <EngineForm
                engine={engine}
                onEngine={setEngine}
                onError={setError}
              />
            </div>
          )}
        </aside>
      </div>
      <footer className="statusbar">
        <span>{project ? `${project.objects.length} objects` : "Loading"}</span>
        <span>
          Plate{" "}
          {project
            ? `${project.plate.width}×${project.plate.depth}×${project.plate.height} mm`
            : ""}
        </span>
        <button
          type="button"
          onClick={() => setHistory((value) => (value ? undo(value) : value))}
        >
          Undo
        </button>
        <button
          type="button"
          onClick={() => setHistory((value) => (value ? redo(value) : value))}
        >
          Redo
        </button>
      </footer>
      {palette ? (
        <CommandPalette
          query={query}
          onQuery={setQuery}
          matches={matches}
          onClose={() => setPalette(false)}
          onPick={(setting) => {
            if (setting.level === "advanced") setShowAdvanced(true);
            setMode("prepare");
            setPalette(false);
            setQuery("");
            window.setTimeout(
              () => document.getElementById(`setting-${setting.id}`)?.focus(),
              0,
            );
          }}
        />
      ) : null}
      {shortcuts ? <Shortcuts onClose={() => setShortcuts(false)} /> : null}
    </div>
  );
}

function RailButton({
  current,
  id,
  label,
  onClick,
}: {
  current: Mode;
  id: Mode;
  label: string;
  onClick: (mode: Mode) => void;
}) {
  return (
    <button
      type="button"
      aria-current={current === id}
      onClick={() => onClick(id)}
    >
      {label}
    </button>
  );
}

function groupSettings(settings: Setting[]): Array<[string, Setting[]]> {
  const groups = new Map<string, Setting[]>();
  for (const setting of settings) {
    const list = groups.get(setting.group) ?? [];
    list.push(setting);
    groups.set(setting.group, list);
  }
  return [...groups.entries()];
}

function PrepareInspector(props: {
  project: Project;
  selected: ModelObject | null;
  showAdvanced: boolean;
  groups: Array<[string, Setting[]]>;
  overflow: boolean;
  onToggleAdvanced: () => void;
  onSearch: () => void;
  onImport: () => void;
  onCube: () => void;
  onArrange: () => void;
  onLayFlat: () => void;
  onSeat: () => void;
  onDelete: () => void;
  paintMode: PaintMode;
  onPaintMode: (mode: PaintMode) => void;
  onClearPaint: () => void;
  onMeasure: () => void;
  onEmboss: (text: string, depth: number) => void;
  earRadius: number;
  onEarRadius: (radius: number) => void;
  onCut: (worldZ: number) => void;
  onBoolean: (
    operation: "union" | "difference" | "intersection",
    targetId: string,
  ) => void;
  onCalibration: (kind: string) => void;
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
  onEdit: (update: (project: Project) => Project) => void;
}) {
  const [cutZ, setCutZ] = useState(10);
  const [embossText, setEmbossText] = useState("Hi");
  const [embossDepth, setEmbossDepth] = useState(1);
  const [band, setBand] = useState({ zLow: 0, zHigh: 10, height: 0.12 });
  const [booleanTarget, setBooleanTarget] = useState("");
  const others =
    props.project.objects.filter(
      (object) => object.id !== props.selected?.id,
    ) ?? [];
  const machine = props.machines.find(
    (item) => item.id === props.project.printerId,
  );
  return (
    <div className="panel">
      <div className="row">
        <h2>Prepare</h2>
        <label>
          Printer
          <select
            value={props.project.printerId}
            onChange={(event) => {
              const id = event.target.value;
              const machine = props.machines.find((item) => item.id === id);
              props.onEdit((current) => ({
                ...current,
                printerId: id,
                plate: machine
                  ? {
                      ...current.plate,
                      width: machine.bedWidthMm,
                      depth: machine.bedDepthMm,
                      height: machine.bedHeightMm,
                    }
                  : current.plate,
              }));
            }}
          >
            <option value="bambu-x2d">Bambu Lab X2D</option>
            {props.machines
              .filter((machine) => machine.id !== "bambu-x2d")
              .map((machine) => (
                <option key={machine.id} value={machine.id}>
                  {machine.vendor} · {machine.name}
                </option>
              ))}
          </select>
        </label>
        <button type="button" onClick={props.onSearch}>
          Find
        </button>
      </div>
      {machine ? (
        <p>
          {machine.filamentCount} filament presets and {machine.processCount}{" "}
          process presets from the {machine.vendor} OrcaSlicer library. The
          plate is {machine.bedWidthMm}×{machine.bedDepthMm}×
          {machine.bedHeightMm} mm.
        </p>
      ) : null}
      <div className="row">
        <button type="button" onClick={props.onImport}>
          Import
        </button>
        <button type="button" onClick={props.onCube}>
          20 mm cube
        </button>
        <button type="button" onClick={props.onArrange}>
          Arrange
        </button>
      </div>
      {props.selected ? (
        <section>
          <h3>{props.selected.name}</h3>
          {props.overflow ? (
            <p className="warn">This object hangs off the plate.</p>
          ) : null}
          <VectorFields
            label="Position"
            value={props.selected.position}
            onChange={(position) =>
              props.onEdit((project) => ({
                ...project,
                objects: project.objects.map((object) =>
                  object.id === props.selected?.id
                    ? { ...object, position }
                    : object,
                ),
              }))
            }
          />
          <VectorFields
            label="Rotation"
            value={props.selected.rotationDeg}
            onChange={(rotationDeg) =>
              props.onEdit((project) => ({
                ...project,
                objects: project.objects.map((object) =>
                  object.id === props.selected?.id
                    ? { ...object, rotationDeg }
                    : object,
                ),
              }))
            }
          />
          <div className="row">
            <button type="button" onClick={props.onLayFlat}>
              Lay flat
            </button>
            <button type="button" onClick={props.onSeat}>
              On bed
            </button>
            <button type="button" onClick={props.onDelete}>
              Delete
            </button>
          </div>
          <h3>Paint</h3>
          <p>
            Green enforces support, red blocks it, and blue is the seam.
            Painting support switches the style to painted.
          </p>
          <div className="row">
            <button
              type="button"
              aria-pressed={props.paintMode === "support-enforcer"}
              onClick={() => props.onPaintMode("support-enforcer")}
            >
              Support
            </button>
            <button
              type="button"
              aria-pressed={props.paintMode === "support-blocker"}
              onClick={() => props.onPaintMode("support-blocker")}
            >
              Block
            </button>
            <button
              type="button"
              aria-pressed={props.paintMode === "seam"}
              onClick={() => props.onPaintMode("seam")}
            >
              Seam
            </button>
            <button
              type="button"
              aria-pressed={props.paintMode === "fuzzy"}
              onClick={() => props.onPaintMode("fuzzy")}
            >
              Fuzzy
            </button>
            <button
              type="button"
              aria-pressed={props.paintMode === "color-1"}
              onClick={() => props.onPaintMode("color-1")}
            >
              Color 1
            </button>
            <button
              type="button"
              aria-pressed={props.paintMode === "color-2"}
              onClick={() => props.onPaintMode("color-2")}
            >
              Color 2
            </button>
            <button
              type="button"
              aria-pressed={props.paintMode === "brim-ear"}
              onClick={() => props.onPaintMode("brim-ear")}
            >
              Brim ear
            </button>
            <button type="button" onClick={() => props.onPaintMode("off")}>
              Move
            </button>
            <button type="button" onClick={props.onClearPaint}>
              Clear paint
            </button>
          </div>
          <p>
            {props.selected.supportPaint.length} support,{" "}
            {props.selected.seamPaint.length} seam,{" "}
            {props.selected.fuzzyPaint.length} fuzzy,{" "}
            {props.selected.colorPaint.length} color,{" "}
            {props.selected.brimEars.length} brim ears. Arrow keys move the
            paint cursor and Enter paints it. Green enforces, red blocks, blue
            is the seam, purple is fuzzy skin.
          </p>
          <label className="field">
            <span>Brim ear radius (mm)</span>
            <input
              aria-label="Brim ear radius"
              type="number"
              min={1}
              max={40}
              step={0.5}
              value={props.earRadius}
              onChange={(event) =>
                props.onEarRadius(Number(event.target.value))
              }
            />
          </label>
          <h3>Measure and emboss</h3>
          <div className="row">
            <button type="button" onClick={props.onMeasure}>
              Measure
            </button>
          </div>
          <p>
            Click the plate, then use the arrow keys to nudge. Page Up and Page
            Down change height. [ and ] rotate around Z. Hold Shift for 10 mm.
          </p>
          <label className="field">
            <span>Emboss text</span>
            <input
              aria-label="Emboss text"
              value={embossText}
              maxLength={32}
              onChange={(event) => setEmbossText(event.target.value)}
            />
          </label>
          <label className="field">
            <span>Emboss depth (mm)</span>
            <input
              aria-label="Emboss depth"
              type="number"
              min={0.2}
              max={5}
              step={0.1}
              value={embossDepth}
              onChange={(event) => setEmbossDepth(Number(event.target.value))}
            />
          </label>
          <button
            type="button"
            onClick={() => props.onEmboss(embossText, embossDepth)}
          >
            Emboss on top
          </button>
          <h3>Cut</h3>
          <label className="field">
            <span>Height on the bed (mm)</span>
            <input
              type="number"
              step="0.1"
              value={cutZ}
              onChange={(event) => setCutZ(Number(event.target.value))}
            />
          </label>
          <button type="button" onClick={() => props.onCut(cutZ)}>
            Cut at this height
          </button>
          <h3>Boolean</h3>
          {others.length === 0 ? (
            <p>
              Add a second solid, such as the 20 mm cube, to combine or
              subtract.
            </p>
          ) : (
            <>
              <label className="field">
                <span>With</span>
                <select
                  value={booleanTarget || others[0].id}
                  onChange={(event) => setBooleanTarget(event.target.value)}
                >
                  {others.map((object) => (
                    <option key={object.id} value={object.id}>
                      {object.name}
                    </option>
                  ))}
                </select>
              </label>
              <div className="row">
                {(
                  [
                    ["union", "Union"],
                    ["difference", "Subtract"],
                    ["intersection", "Intersect"],
                  ] as const
                ).map(([operation, label]) => (
                  <button
                    key={operation}
                    type="button"
                    onClick={() =>
                      props.onBoolean(operation, booleanTarget || others[0].id)
                    }
                  >
                    {label}
                  </button>
                ))}
              </div>
              <p>
                Union and intersect replace both solids. Subtract keeps the
                tool.
              </p>
            </>
          )}
          <h3>Layer height bands</h3>
          <div className="row">
            <label>
              From
              <input
                aria-label="Band from"
                type="number"
                step="0.1"
                value={band.zLow}
                onChange={(event) =>
                  setBand((current) => ({
                    ...current,
                    zLow: Number(event.target.value),
                  }))
                }
              />
            </label>
            <label>
              To
              <input
                aria-label="Band to"
                type="number"
                step="0.1"
                value={band.zHigh}
                onChange={(event) =>
                  setBand((current) => ({
                    ...current,
                    zHigh: Number(event.target.value),
                  }))
                }
              />
            </label>
            <label>
              Height
              <input
                aria-label="Band layer height"
                type="number"
                step="0.01"
                value={band.height}
                onChange={(event) =>
                  setBand((current) => ({
                    ...current,
                    height: Number(event.target.value),
                  }))
                }
              />
            </label>
          </div>
          <button
            type="button"
            onClick={() =>
              props.onEdit((project) => ({
                ...project,
                objects: project.objects.map((object) =>
                  object.id === props.selected?.id
                    ? { ...object, layerBands: [...object.layerBands, band] }
                    : object,
                ),
              }))
            }
          >
            Add band
          </button>
          {props.selected.layerBands.length > 0 ? (
            <ul>
              {props.selected.layerBands.map((item, index) => (
                <li key={`${item.zLow}-${item.zHigh}-${index}`}>
                  {item.zLow}–{item.zHigh} mm at {item.height} mm
                  <button
                    type="button"
                    onClick={() =>
                      props.onEdit((project) => ({
                        ...project,
                        objects: project.objects.map((object) =>
                          object.id === props.selected?.id
                            ? {
                                ...object,
                                layerBands: object.layerBands.filter(
                                  (_, bandIndex) => bandIndex !== index,
                                ),
                              }
                            : object,
                        ),
                      }))
                    }
                  >
                    Remove
                  </button>
                </li>
              ))}
            </ul>
          ) : (
            <p>
              One layer height is used until you add a band. Heights are from
              the bed.
            </p>
          )}
        </section>
      ) : (
        <p>
          Import an STL, 3MF, or STEP file, or drop a 20 mm cube on the plate.
          Drag a part to move it. Orbit with the right mouse button or trackpad.
        </p>
      )}
      <h3>Calibration</h3>
      <div className="row">
        {(
          [
            ["temperature", "Temperature"],
            ["flow", "Flow"],
            ["retraction", "Retraction"],
            ["pressure-advance", "Pressure advance"],
            ["volumetric", "Volumetric"],
            ["cornering", "Cornering"],
            ["input-shaping", "Input shaping"],
            ["vfa", "VFA"],
            ["tolerance", "Tolerance"],
          ] as const
        ).map(([kind, label]) => (
          <button
            key={kind}
            type="button"
            onClick={() => props.onCalibration(kind)}
          >
            {label}
          </button>
        ))}
      </div>
      <div className="row">
        <button
          type="button"
          aria-pressed={props.showAdvanced}
          onClick={props.onToggleAdvanced}
        >
          {props.showAdvanced ? "Hide advanced" : "Show advanced"}
        </button>
      </div>
      {props.groups.map(([group, settings]) => (
        <section key={group}>
          <h3>{group}</h3>
          {settings.map((setting) => (
            <SettingControl
              key={setting.id}
              setting={setting}
              value={
                setting.scope === "filament"
                  ? props.project.filaments[0]?.settings[setting.id]
                  : props.project.process[setting.id]
              }
              onChange={(value) =>
                props.onEdit((project) => {
                  if (setting.scope === "filament") {
                    return {
                      ...project,
                      filaments: project.filaments.map((filament, index) =>
                        index === 0
                          ? {
                              ...filament,
                              settings: {
                                ...filament.settings,
                                [setting.id]: value,
                              },
                            }
                          : filament,
                      ),
                    };
                  }
                  return {
                    ...project,
                    process: { ...project.process, [setting.id]: value },
                  };
                })
              }
            />
          ))}
        </section>
      ))}
    </div>
  );
}

function SettingControl({
  setting,
  value,
  onChange,
}: {
  setting: Setting;
  value: number | boolean | string | undefined;
  onChange: (value: number | boolean | string) => void;
}) {
  const id = `setting-${setting.id}`;
  return (
    <label className="field" htmlFor={id}>
      <span>
        {setting.label}
        {setting.unit ? ` (${setting.unit})` : ""}
      </span>
      {setting.kind === "bool" ? (
        <input
          id={id}
          type="checkbox"
          checked={value === true}
          onChange={(event) => onChange(event.target.checked)}
        />
      ) : null}
      {setting.kind === "enum" ? (
        <select
          id={id}
          value={String(value ?? setting.default)}
          onChange={(event) => onChange(event.target.value)}
        >
          {setting.options?.map((option) => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </select>
      ) : null}
      {setting.kind === "text" ? (
        <input
          id={id}
          type="text"
          value={typeof value === "string" ? value : String(setting.default)}
          onChange={(event) => onChange(event.target.value)}
        />
      ) : null}
      {setting.kind === "number" ? (
        <input
          id={id}
          type="number"
          min={setting.min}
          max={setting.max}
          step={setting.step}
          value={typeof value === "number" ? value : Number(setting.default)}
          onChange={(event) => onChange(Number(event.target.value))}
        />
      ) : null}
      <small>{setting.description}</small>
    </label>
  );
}

function VectorFields({
  label,
  value,
  onChange,
}: {
  label: string;
  value: Vec3;
  onChange: (value: Vec3) => void;
}) {
  return (
    <fieldset>
      <legend>{label}</legend>
      {(["X", "Y", "Z"] as const).map((axis, index) => (
        <label key={axis}>
          {axis}
          <input
            aria-label={`${label} ${axis}`}
            type="number"
            step="0.1"
            value={Number(value[index].toFixed(3))}
            onChange={(event) => {
              const next: Vec3 = [...value];
              next[index] = Number(event.target.value);
              onChange(next);
            }}
          />
        </label>
      ))}
    </fieldset>
  );
}

function Preview({
  report,
  text,
  layer,
  onLayer,
}: {
  report: SliceReport | null;
  text: string;
  layer: number;
  onLayer: (index: number) => void;
}) {
  return (
    <section className="page">
      <h2>Preview</h2>
      {report ? (
        <>
          <p>
            {report.predictionSeconds !== null
              ? `${Math.round(report.predictionSeconds / 60)} min`
              : "Time unknown"}
            {report.filamentGrams !== null
              ? ` · ${report.filamentGrams.toFixed(1)} g`
              : ""}
          </p>
          <label>
            Layer
            <input
              type="number"
              min={0}
              value={layer}
              onChange={(event) => onLayer(Number(event.target.value))}
            />
          </label>
        </>
      ) : (
        <p>Slice the plate to preview toolpaths.</p>
      )}
      <pre>{text}</pre>
    </section>
  );
}

function Printers(props: {
  printers: SavedPrinter[];
  status: PrinterStatus | null;
  connected: boolean;
  connector: {
    vendor: string;
    discover: boolean;
    cloud: boolean;
    camera: boolean;
    ams: boolean;
  } | null;
  slicePath: string | null;
  onChange: () => void;
  onError: (message: string) => void;
  onNotice: (message: string) => void;
  onConnected: (value: boolean) => void;
}) {
  const [form, setForm] = useState({
    name: "",
    host: "",
    serial: "",
    code: "",
  });
  const [account, setAccount] = useState({
    region: "us",
    email: "",
    password: "",
    code: "",
    tfaKey: "",
    authenticatorCode: "",
  });
  const [watching, setWatching] = useState(false);
  const [frame, setFrame] = useState<string | null>(null);
  const [liveUrl, setLiveUrl] = useState<string | null>(null);
  useEffect(() => {
    const serial = props.printers[0]?.serial;
    if (!watching || !serial) {
      return;
    }
    let stop = false;
    const tick = () => {
      void api
        .camera(serial)
        .then((encoded) => {
          if (!stop) {
            setFrame(`data:image/jpeg;base64,${encoded}`);
          }
        })
        .catch((reason: unknown) => {
          if (!stop) {
            props.onError(messageOf(reason));
          }
        });
    };
    tick();
    const timer = window.setInterval(tick, 4000);
    return () => {
      stop = true;
      window.clearInterval(timer);
    };
  }, [watching, props]);
  const [devices, setDevices] = useState<
    Array<{
      serial: string;
      name: string;
      model: string;
      online: boolean;
      hasAccessCode: boolean;
    }>
  >([]);
  return (
    <section className="page">
      <h2>Printers</h2>
      <p>
        {props.connector
          ? `${props.connector.vendor} is the connected vendor.`
          : "Printer commands use the vendor connector."}
      </p>
      {props.connector?.discover !== false ? (
        <div className="row">
          <button
            type="button"
            onClick={() =>
              void api
                .discover(4000)
                .then((found) => {
                  props.onNotice(
                    found.printers.length === 0
                      ? `No printers answered.${found.rejected ? ` ${found.rejected} other UDP packets were ignored.` : ""}`
                      : `Found ${found.printers.map((printer) => printer.name).join(", ")}.`,
                  );
                  if (found.printers[0]) {
                    setForm({
                      name: found.printers[0].name,
                      host: found.printers[0].host,
                      serial: found.printers[0].serial,
                      code: "",
                    });
                  }
                })
                .catch((reason: unknown) => props.onError(messageOf(reason)))
            }
          >
            Discover on LAN
          </button>
        </div>
      ) : null}
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void api
            .savePrinter({
              ...form,
              model: props.connector?.vendor ?? "Printer",
              accessCode: form.code,
              connection: "lan",
            })
            .then(() => {
              props.onChange();
              props.onNotice(`Saved ${form.name}.`);
            })
            .catch((reason: unknown) => props.onError(messageOf(reason)));
        }}
      >
        <h3>Add by IP</h3>
        <label>
          Name
          <input
            value={form.name}
            onChange={(event) => setForm({ ...form, name: event.target.value })}
          />
        </label>
        <label>
          Address
          <input
            value={form.host}
            onChange={(event) => setForm({ ...form, host: event.target.value })}
          />
        </label>
        <label>
          Serial
          <input
            value={form.serial}
            onChange={(event) =>
              setForm({ ...form, serial: event.target.value })
            }
          />
        </label>
        <label>
          Access code
          <input
            type="password"
            value={form.code}
            onChange={(event) => setForm({ ...form, code: event.target.value })}
            autoComplete="off"
          />
        </label>
        <button type="submit">Save printer</button>
      </form>
      <ul>
        {props.printers.map((printer) => (
          <li key={printer.id}>
            <strong>{printer.name}</strong> {printer.host} · {printer.serial}
            <div className="row">
              <button
                type="button"
                onClick={() =>
                  void api
                    .connect(printer.serial)
                    .then(() => {
                      props.onConnected(true);
                      props.onNotice(`Connected to ${printer.name}.`);
                    })
                    .catch((reason: unknown) =>
                      props.onError(messageOf(reason)),
                    )
                }
              >
                Connect
              </button>
              <button
                type="button"
                onClick={() =>
                  void api.disconnect().then(() => props.onConnected(false))
                }
              >
                Disconnect
              </button>
              <button
                type="button"
                onClick={() =>
                  void api
                    .forgetPrinter(printer.serial)
                    .then(props.onChange)
                    .catch((reason: unknown) =>
                      props.onError(messageOf(reason)),
                    )
                }
              >
                Remove
              </button>
            </div>
          </li>
        ))}
      </ul>
      {props.connected && props.status ? (
        <section>
          <h3>
            {props.status.gcodeState} {props.status.percent ?? 0}%
          </h3>
          <p>
            {props.status.subtaskName || "No job name"} · nozzle{" "}
            {props.status.nozzleTemp ?? "–"}° / bed{" "}
            {props.status.bedTemp ?? "–"}°
          </p>
          <div className="row">
            <button
              type="button"
              onClick={() =>
                void api
                  .control("pause")
                  .catch((reason: unknown) => props.onError(messageOf(reason)))
              }
            >
              Pause
            </button>
            <button
              type="button"
              onClick={() =>
                void api
                  .control("resume")
                  .catch((reason: unknown) => props.onError(messageOf(reason)))
              }
            >
              Resume
            </button>
            <button
              type="button"
              onClick={() =>
                void api
                  .control("stop")
                  .catch((reason: unknown) => props.onError(messageOf(reason)))
              }
            >
              Stop
            </button>
            <button
              type="button"
              disabled={!props.slicePath}
              onClick={() => {
                const serial = props.printers[0]?.serial;
                if (!serial || !props.slicePath) return;
                void api
                  .sendPrint(serial, props.slicePath, 1, [])
                  .then(() =>
                    props.onNotice("Sent the sliced file to the printer."),
                  )
                  .catch((reason: unknown) => props.onError(messageOf(reason)));
              }}
            >
              Send sliced file
            </button>
          </div>
        </section>
      ) : (
        <p>
          Connect to see progress, temperatures, and pause, resume, or stop.
        </p>
      )}
      {props.connector?.camera !== false ? (
        <section>
          <h3>Chamber camera</h3>
          <p>
            Live view is a decoded MJPEG stream from the printer. Still frames
            refresh every few seconds if the stream is unavailable. Install
            ffmpeg for either view.
          </p>
          <div className="row">
            <button
              type="button"
              onClick={() => setWatching((value) => !value)}
            >
              {watching ? "Stop stills" : "Show stills"}
            </button>
            <button
              type="button"
              onClick={() => {
                const serial = props.printers[0]?.serial;
                if (!serial) return;
                if (liveUrl) {
                  setLiveUrl(null);
                  void api
                    .stopCamera()
                    .catch((reason: unknown) =>
                      props.onError(messageOf(reason)),
                    );
                  return;
                }
                void api
                  .startCamera(serial)
                  .then((url) => setLiveUrl(url))
                  .catch((reason: unknown) => props.onError(messageOf(reason)));
              }}
            >
              {liveUrl ? "Stop live view" : "Live view"}
            </button>
          </div>
          {liveUrl ? (
            <img
              className="camera-still"
              alt="Live chamber camera"
              src={liveUrl}
              onError={() =>
                props.onError(
                  "The live view did not start. Check ffmpeg and the printer camera, or use still frames.",
                )
              }
            />
          ) : null}
          {frame && !liveUrl ? (
            <img className="camera-still" alt="Chamber camera" src={frame} />
          ) : null}
        </section>
      ) : null}
      {props.connector?.cloud !== false ? (
        <>
          <form
            onSubmit={(event) => {
              event.preventDefault();
              void api
                .cloudLogin(account.region, account.email, account.password)
                .then((result) => {
                  props.onNotice(result.message);
                  if (result.authenticator) {
                    setAccount((current) => ({
                      ...current,
                      tfaKey: result.tfaKey,
                      password: "",
                    }));
                  } else if (result.signedIn) {
                    setAccount((current) => ({ ...current, password: "" }));
                  }
                })
                .catch((reason: unknown) => props.onError(messageOf(reason)));
            }}
          >
            <h3>{props.connector?.vendor ?? "Printer"} cloud</h3>
            <label>
              Region
              <select
                value={account.region}
                onChange={(event) =>
                  setAccount({ ...account, region: event.target.value })
                }
              >
                <option value="us">United States</option>
                <option value="eu">Europe</option>
                <option value="cn">China</option>
              </select>
            </label>
            <label>
              Email
              <input
                value={account.email}
                onChange={(event) =>
                  setAccount({ ...account, email: event.target.value })
                }
              />
            </label>
            <label>
              Password
              <input
                type="password"
                value={account.password}
                onChange={(event) =>
                  setAccount({ ...account, password: event.target.value })
                }
                autoComplete="current-password"
              />
            </label>
            <button type="submit">Sign in</button>
            <label>
              Email code
              <input
                value={account.code}
                onChange={(event) =>
                  setAccount({ ...account, code: event.target.value })
                }
              />
            </label>
            <button
              type="button"
              onClick={() =>
                void api
                  .cloudCode(account.region, account.email, account.code)
                  .then((result) => props.onNotice(result.message))
                  .catch((reason: unknown) => props.onError(messageOf(reason)))
              }
            >
              Submit code
            </button>
            {account.tfaKey ? (
              <>
                <label>
                  Authenticator code
                  <input
                    value={account.authenticatorCode}
                    onChange={(event) =>
                      setAccount({
                        ...account,
                        authenticatorCode: event.target.value,
                      })
                    }
                    autoComplete="one-time-code"
                  />
                </label>
                <button
                  type="button"
                  onClick={() =>
                    void api
                      .cloudTfa(
                        account.region,
                        account.tfaKey,
                        account.authenticatorCode,
                      )
                      .then((result) => props.onNotice(result.message))
                      .catch((reason: unknown) =>
                        props.onError(messageOf(reason)),
                      )
                  }
                >
                  Submit authenticator code
                </button>
              </>
            ) : null}
            <button
              type="button"
              onClick={() =>
                void api
                  .cloudDevices(account.region)
                  .then(setDevices)
                  .catch((reason: unknown) => props.onError(messageOf(reason)))
              }
            >
              List printers
            </button>
          </form>
          <ul>
            {devices.map((device) => (
              <li key={device.serial}>
                {device.name} ({device.model}){" "}
                {device.online ? "online" : "offline"}
                <button
                  type="button"
                  onClick={() =>
                    void api
                      .savePrinter({
                        name: device.name,
                        host: account.region,
                        serial: device.serial,
                        model: device.model,
                        accessCode: "",
                        connection: `cloud:${account.region}`,
                      })
                      .then(() => {
                        props.onChange();
                        props.onNotice(`Added ${device.name}.`);
                      })
                      .catch((reason: unknown) =>
                        props.onError(messageOf(reason)),
                      )
                  }
                >
                  Add
                </button>
              </li>
            ))}
          </ul>
        </>
      ) : null}
    </section>
  );
}

function Filaments(props: {
  config: AppConfig;
  showAms: boolean;
  onConfig: (config: AppConfig) => void;
  onError: (message: string) => void;
  onNotice: (message: string) => void;
}) {
  const [draft, setDraft] = useState<Spool>({
    id: "",
    name: "",
    material: "PLA",
    color: "#F4F4F0",
    remainingGrams: 1000,
  });
  const printer = props.config.printers[0];
  const layout = props.config.ams.find(
    (item) => item.printerSerial === printer?.serial,
  ) ?? {
    printerSerial: printer?.serial ?? "",
    slots: [null, null, null, null],
  };
  return (
    <section className="page">
      <h2>Filament</h2>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void api
            .saveSpool(draft)
            .then(async (saved) => {
              const start = await api.startup();
              props.onConfig(start.config);
              props.onNotice(`Saved spool ${saved.name}.`);
              setDraft({
                id: "",
                name: "",
                material: "PLA",
                color: "#F4F4F0",
                remainingGrams: 1000,
              });
            })
            .catch((reason: unknown) => props.onError(messageOf(reason)));
        }}
      >
        <label>
          Name
          <input
            value={draft.name}
            onChange={(event) =>
              setDraft({ ...draft, name: event.target.value })
            }
          />
        </label>
        <label>
          Material
          <select
            value={draft.material}
            onChange={(event) =>
              setDraft({ ...draft, material: event.target.value })
            }
          >
            {["PLA", "PETG", "ABS", "ASA", "TPU"].map((material) => (
              <option key={material}>{material}</option>
            ))}
          </select>
        </label>
        <label>
          Color
          <input
            value={draft.color}
            onChange={(event) =>
              setDraft({ ...draft, color: event.target.value })
            }
          />
        </label>
        <label>
          Grams left
          <input
            type="number"
            min={0}
            value={draft.remainingGrams}
            onChange={(event) =>
              setDraft({ ...draft, remainingGrams: Number(event.target.value) })
            }
          />
        </label>
        <button type="submit">Save spool</button>
      </form>
      <ul>
        {props.config.spools.map((spool) => (
          <li key={spool.id}>
            <span className="swatch" style={{ background: spool.color }} />
            {spool.name} · {spool.material} · {spool.remainingGrams} g
            <button
              type="button"
              onClick={() =>
                void api
                  .deleteSpool(spool.id)
                  .then(async () =>
                    props.onConfig((await api.startup()).config),
                  )
                  .catch((reason: unknown) => props.onError(messageOf(reason)))
              }
            >
              Delete
            </button>
          </li>
        ))}
      </ul>
      {props.showAms && printer ? (
        <section>
          <h3>AMS slots for {printer.name}</h3>
          {layout.slots.map((slot, index) => (
            <label key={`${printer.serial}-slot-${index + 1}`}>
              Slot {index + 1}
              <select
                value={slot ?? ""}
                onChange={(event) => {
                  const slots = [...layout.slots];
                  slots[index] = event.target.value || null;
                  void api
                    .setAms(printer.serial, slots)
                    .then(async () =>
                      props.onConfig((await api.startup()).config),
                    )
                    .catch((reason: unknown) =>
                      props.onError(messageOf(reason)),
                    );
                }}
              >
                <option value="">Empty</option>
                {props.config.spools.map((spool) => (
                  <option key={spool.id} value={spool.id}>
                    {spool.name}
                  </option>
                ))}
              </select>
            </label>
          ))}
        </section>
      ) : props.showAms ? (
        <p>Save a printer before mapping AMS slots.</p>
      ) : null}
    </section>
  );
}

function EngineForm({
  engine,
  onEngine,
  onError,
}: {
  engine: EngineStatus | null;
  onEngine: (engine: EngineStatus) => void;
  onError: (message: string) => void;
}) {
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        const data = new FormData(event.currentTarget);
        void api
          .setEnginePath(String(data.get("engine") ?? ""))
          .then(onEngine)
          .catch((reason: unknown) => onError(messageOf(reason)));
      }}
    >
      <h3>OrcaSlicer</h3>
      <p>{engine?.message}</p>
      <label>
        Executable
        <input name="engine" defaultValue={engine?.path ?? ""} />
      </label>
      <button type="submit">Save path</button>
    </form>
  );
}

function CommandPalette(props: {
  query: string;
  onQuery: (query: string) => void;
  matches: Setting[];
  onClose: () => void;
  onPick: (setting: Setting) => void;
}) {
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    input.current?.focus();
  }, []);
  return (
    <div
      className="modal"
      role="dialog"
      aria-modal="true"
      aria-label="Find a setting"
    >
      <input
        ref={input}
        placeholder="Search settings"
        value={props.query}
        onChange={(event) => props.onQuery(event.target.value)}
      />
      <ul>
        {props.matches.slice(0, 12).map((setting) => (
          <li key={setting.id}>
            <button type="button" onClick={() => props.onPick(setting)}>
              <strong>{setting.label}</strong>
              <span>
                {setting.group} · {setting.level}
              </span>
            </button>
          </li>
        ))}
      </ul>
      <button type="button" onClick={props.onClose}>
        Close
      </button>
    </div>
  );
}

function Shortcuts({ onClose }: { onClose: () => void }) {
  return (
    <div
      className="modal"
      role="dialog"
      aria-modal="true"
      aria-label="Keyboard shortcuts"
    >
      <h2>Shortcuts</h2>
      <ul>
        <li>Command or Ctrl K, find a setting</li>
        <li>Command or Ctrl J, show or hide advanced settings</li>
        <li>Command or Ctrl Enter, slice</li>
        <li>Command or Ctrl Z, undo. Add Shift to redo.</li>
        <li>Delete, remove the selected object</li>
      </ul>
      <button type="button" onClick={onClose}>
        Close
      </button>
    </div>
  );
}

function demoProject(): Project {
  return {
    version: 1,
    name: "Untitled",
    printerId: "bambu-x2d",
    plate: { width: 256, depth: 256, height: 260, origin: "front-left" },
    plates: [{ id: "plate-1", name: "Plate 1" }],
    objects: [],
    process: {
      layer_height: 0.2,
      wall_loops: 2,
      sparse_infill_density: 15,
      enable_support: false,
      support_type: "tree(auto)",
      support_threshold_angle: 30,
      brim_type: "auto_brim",
    },
    filaments: [
      {
        id: "filament-1",
        material: "PLA",
        color: "#F4F4F0",
        spoolId: null,
        settings: { nozzle_temperature: 220, bed_temperature: 55 },
      },
    ],
  };
}

async function notifyJob(stateName: string, job: string) {
  const { isPermissionGranted, requestPermission, sendNotification } =
    await import("@tauri-apps/plugin-notification");
  let allowed = await isPermissionGranted();
  if (!allowed) {
    allowed = (await requestPermission()) === "granted";
  }
  if (!allowed) {
    return;
  }
  const title = stateName === "FINISH" ? "Print finished" : "Print failed";
  await sendNotification({ title, body: job || title });
}

function placementOf(object: ModelObject) {
  return {
    path: object.sourcePath,
    center: object.center,
    rotationDeg: object.rotationDeg,
    scale: object.scale,
    position: object.position,
  };
}

function messageOf(reason: unknown): string {
  if (reason instanceof Error) return reason.message;
  if (typeof reason === "string") return reason;
  return "Something failed, and MySlicer did not get an error message.";
}
