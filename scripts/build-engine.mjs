import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "third_party", "OrcaSlicer");

if (!existsSync(path.join(root, "CMakeLists.txt"))) {
  console.error(
    "OrcaSlicer source is missing. Run: git submodule update --init --depth 1 third_party/OrcaSlicer",
  );
  process.exit(1);
}

const jobs = process.env.CMAKE_BUILD_PARALLEL_LEVEL || "4";
let command;
let args;
if (process.platform === "darwin") {
  command = "./build_release_macos.sh";
  args = ["-x", "-j", jobs];
} else if (process.platform === "win32") {
  command = "cmd.exe";
  args = ["/d", "/s", "/c", "build_win.bat", "-dsu", "-j", jobs];
} else {
  command = "./build_linux.sh";
  args = ["-ds", "-j", jobs];
}

const result = spawnSync(command, args, { cwd: root, stdio: "inherit" });
if (result.status !== 0) {
  console.error(`Engine build failed (${result.status ?? "no status"}).`);
  process.exit(result.status || 1);
}
