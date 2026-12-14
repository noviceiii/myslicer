import { cpSync, existsSync, mkdirSync, readdirSync, rmSync, statSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const sourceRoot = path.join(repo, "third_party", "OrcaSlicer");
const intoArg = process.argv.indexOf("--into");
const destinations = [
  path.join(repo, "apps", "desktop", "src-tauri"),
];
if (intoArg !== -1 && process.argv[intoArg + 1]) {
  destinations.push(path.resolve(process.argv[intoArg + 1]));
}

const found = findEngine(path.join(sourceRoot, "build"));
if (!found) {
  console.error("No OrcaSlicer build was found under third_party/OrcaSlicer/build.");
  process.exit(1);
}

for (const destination of destinations) {
  const engineDir = path.join(appResources(destination), "engine");
  mkdirSync(engineDir, { recursive: true });
  if (found.endsWith(".app")) {
    const appDest = path.join(engineDir, "OrcaSlicer.app");
    rmSync(appDest, { recursive: true, force: true });
    cpSync(found, appDest, {
      recursive: true,
      verbatimSymlinks: true,
      force: true,
    });
    console.log(`Installed ${found} into ${engineDir}`);
  } else {
    const fromDir = path.dirname(found);
    for (const entry of readdirSync(fromDir)) {
      const dest = path.join(engineDir, entry);
      rmSync(dest, { recursive: true, force: true });
      cpSync(path.join(fromDir, entry), dest, { recursive: true, force: true });
    }
    console.log(`Installed ${fromDir} into ${engineDir}`);
  }
}

function appResources(destination) {
  const apps = [];
  collectApps(destination, apps, 0);
  const mine = apps.find((app) => path.basename(app) === "MySlicer.app");
  if (mine) {
    return path.join(mine, "Contents", "Resources");
  }
  return destination;
}

function collectApps(dir, apps, depth) {
  if (!existsSync(dir) || depth > 5) {
    return;
  }
  for (const entry of readdirSync(dir)) {
    const full = path.join(dir, entry);
    if (entry.endsWith(".app") && entry !== "OrcaSlicer.app") {
      apps.push(full);
      continue;
    }
    if (statSync(full).isDirectory()) {
      collectApps(full, apps, depth + 1);
    }
  }
}

function findEngine(dir, depth = 0) {
  if (!existsSync(dir) || depth > 6) {
    return null;
  }
  for (const entry of readdirSync(dir)) {
    const full = path.join(dir, entry);
    if (entry === "OrcaSlicer.app" || entry === "orca-slicer.exe" || entry === "orca-slicer") {
      return full;
    }
    if (statSync(full).isDirectory()) {
      const nested = findEngine(full, depth + 1);
      if (nested) {
        return nested;
      }
    }
  }
  return null;
}
