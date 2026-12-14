import { execFileSync, spawn } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readdirSync, statSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ENGINE_NAMES = new Set(["OrcaSlicer", "orca-slicer.exe", "orca-slicer"]);
export const MIN_ENGINE_BYTES = 8_000_000;
export const MIN_INSTALLER_BYTES = 80_000_000;

export function findIntegratedEngine(bundleRoot) {
  const hits = [];
  walk(bundleRoot, hits, 0);
  const insideApp = hits.find((file) => file.includes(`${path.sep}MySlicer.app${path.sep}`));
  return insideApp ?? hits.find((file) => file.includes(`${path.sep}engine${path.sep}`)) ?? null;
}

export function assessBundle({ engineBytes, installerBytes }) {
  const errors = [];
  if (installerBytes == null) {
    errors.push("No disk image or installer was found under target/release/bundle.");
  }
  if (engineBytes == null) {
    errors.push("The integrated engine binary was not found in the app bundle.");
  } else if (engineBytes < MIN_ENGINE_BYTES) {
    errors.push(
      `The engine binary is ${engineBytes} bytes. A real OrcaSlicer executable is larger than ${MIN_ENGINE_BYTES} bytes.`,
    );
  }
  if (installerBytes != null && installerBytes < MIN_INSTALLER_BYTES) {
    errors.push(
      `The installer is ${installerBytes} bytes. That is the shell app without the engine. Expected more than ${MIN_INSTALLER_BYTES} bytes.`,
    );
  }
  return errors;
}

function walk(dir, hits, depth) {
  if (!existsSync(dir) || depth > 8) {
    return;
  }
  let entries;
  try {
    entries = readdirSync(dir);
  } catch {
    return;
  }
  for (const entry of entries) {
    if (entry === "OrcaSlicer.app" && !dir.endsWith(`${path.sep}engine`) && depth > 0) {
      continue;
    }
    const full = path.join(dir, entry);
    let info;
    try {
      info = statSync(full);
    } catch {
      continue;
    }
    if (info.isFile() && ENGINE_NAMES.has(entry)) {
      hits.push(full);
      continue;
    }
    if (info.isDirectory()) {
      walk(full, hits, depth + 1);
    }
  }
}

function directoryBytes(dir) {
  let total = 0;
  const stack = [dir];
  while (stack.length > 0) {
    const current = stack.pop();
    let entries;
    try {
      entries = readdirSync(current);
    } catch {
      continue;
    }
    for (const entry of entries) {
      const full = path.join(current, entry);
      let info;
      try {
        info = statSync(full);
      } catch {
        continue;
      }
      if (info.isDirectory()) {
        stack.push(full);
      } else {
        total += info.size;
      }
    }
  }
  return total;
}

function largestInstaller(bundleRoot) {
  const candidates = [];
  const groups = ["dmg", "nsis", "msi"];
  for (const group of groups) {
    const dir = path.join(bundleRoot, group);
    if (!existsSync(dir)) {
      continue;
    }
    for (const entry of readdirSync(dir)) {
      const full = path.join(dir, entry);
      if (statSync(full).isFile()) {
        candidates.push(full);
      }
    }
  }
  candidates.sort((a, b) => statSync(b).size - statSync(a).size);
  return candidates[0] ?? null;
}

function rebuildMacDiskImage(app, bundleRoot) {
  const dmgDir = path.join(bundleRoot, "dmg");
  if (!existsSync(dmgDir)) {
    return null;
  }
  const previous = readdirSync(dmgDir).filter((entry) => entry.endsWith(".dmg"));
  const dmg = path.join(dmgDir, previous[0] ?? "MySlicer.dmg");
  execFileSync(
    "hdiutil",
    ["create", "-volname", "MySlicer", "-srcfolder", app, "-ov", "-format", "UDZO", dmg],
    { stdio: "inherit" },
  );
  return dmg;
}

function runTimed(binary, args, timeoutMs) {
  return new Promise((resolve) => {
    const started = Date.now();
    const child = spawn(binary, args, {
      cwd: path.dirname(binary),
      stdio: "ignore",
    });
    let settled = false;
    const finish = (outcome) => {
      if (settled) {
        return;
      }
      settled = true;
      resolve({ ...outcome, milliseconds: Date.now() - started });
    };
    const timer = setTimeout(() => {
      child.kill();
      finish({ status: "timeout" });
    }, timeoutMs);
    child.on("error", (error) => {
      clearTimeout(timer);
      finish({ status: "error", message: error.message });
    });
    child.on("exit", (code) => {
      clearTimeout(timer);
      finish({ status: "exit", code });
    });
  });
}

async function main() {
  const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
  const bundleRoot = path.join(repo, "target", "release", "bundle");
  const releaseRoot = path.join(repo, "target", "release");
  const engine = findIntegratedEngine(bundleRoot);
  const app = findApp(bundleRoot);
  if (process.platform === "darwin" && app && engine && engine.includes(`${path.sep}MySlicer.app${path.sep}`)) {
    rebuildMacDiskImage(app, bundleRoot);
  }
  const installer = largestInstaller(bundleRoot);
  const engineBytes = engine ? statSync(engine).size : null;
  const installerBytes = installer ? statSync(installer).size : null;
  const errors = assessBundle({ engineBytes, installerBytes });
  let startup = "not run";
  if (engine && errors.length === 0) {
    const timed = await runTimed(engine, ["--help"], 20_000);
    startup =
      timed.status === "exit"
        ? `engine --help exited ${timed.code} in ${timed.milliseconds} ms`
        : timed.status === "timeout"
          ? "engine --help still running after 20000 ms and was stopped"
          : `engine --help failed to start: ${timed.message}`;
  }
  const engineDir = engine ? engineTree(engine) : null;
  const treeBytes = engineDir ? directoryBytes(engineDir) : null;
  const lines = [
    `engine: ${engine ?? "missing"}`,
    `engine_bytes: ${engineBytes ?? "missing"}`,
    `engine_tree_bytes: ${treeBytes ?? "missing"}`,
    `engine_tree: ${engineDir ?? "missing"}`,
    `installer: ${installer ?? "missing"}`,
    `installer_bytes: ${installerBytes ?? "missing"}`,
    `startup: ${startup}`,
    `app: ${app ?? "missing"}`,
  ];
  if (errors.length > 0) {
    lines.push(`errors: ${errors.join(" ")}`);
  }
  stageInstallers(bundleRoot, path.join(releaseRoot, "upload"));
  const report = `${lines.join("\n")}\n`;
  const reportPath = path.join(repo, "target", "bundle-report.txt");
  writeFileSync(reportPath, report);
  process.stdout.write(report);
  const summary = process.env.GITHUB_STEP_SUMMARY;
  if (summary) {
    writeFileSync(summary, `\n### Bundle\n\n\`\`\`\n${report}\`\`\`\n`, { flag: "a" });
  }
  if (errors.length > 0) {
    process.exit(1);
  }
}

function stageInstallers(bundleRoot, upload) {
  mkdirSync(upload, { recursive: true });
  for (const group of ["dmg", "nsis", "msi"]) {
    const dir = path.join(bundleRoot, group);
    if (!existsSync(dir)) {
      continue;
    }
    for (const entry of readdirSync(dir)) {
      const full = path.join(dir, entry);
      if (statSync(full).isFile()) {
        copyFileSync(full, path.join(upload, entry));
      }
    }
  }
}

function engineTree(engine) {
  const parts = engine.split(path.sep);
  const app = parts.lastIndexOf("OrcaSlicer.app");
  if (app >= 0) {
    return parts.slice(0, app + 1).join(path.sep);
  }
  return path.dirname(engine);
}

function findApp(bundleRoot) {
  const macos = path.join(bundleRoot, "macos");
  if (!existsSync(macos)) {
    return null;
  }
  const app = readdirSync(macos).find((entry) => entry.endsWith(".app") && entry !== "OrcaSlicer.app");
  return app ? path.join(macos, app) : null;
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  main();
}
