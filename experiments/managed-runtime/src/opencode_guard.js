// Supported OpenCode 2 permission hook. Native denies run before this hook.
// Baseline only: arbitrary scripts retain the operating-system user's authority.
import { readFileSync, realpathSync, lstatSync } from "node:fs";
import { dirname, resolve, relative, isAbsolute, sep } from "node:path";
import { spawnSync } from "node:child_process";

const bindingPath = __TESSERA_BINDING__;
const guarded = new Set(["shell", "edit", "execute", "external_directory", "subagent"]);

function git(binding, args) {
  const env = { ...process.env, GIT_OPTIONAL_LOCKS: "0", GIT_TERMINAL_PROMPT: "0" };
  delete env.GIT_DIR;
  delete env.GIT_WORK_TREE;
  delete env.GIT_INDEX_FILE;
  delete env.GIT_COMMON_DIR;
  delete env.GIT_NAMESPACE;
  const result = spawnSync(binding.git, ["-c", "core.fsmonitor=false", "-C", binding.worktree, ...args], {
    env, encoding: "utf8", timeout: 2000, maxBuffer: 65536, stdio: ["ignore", "pipe", "pipe"],
  });
  if (result.error || result.status !== 0) throw new Error("Git identity probe failed");
  return result.stdout.trim();
}

function contained(root, path) {
  const rel = relative(root, path);
  return rel === "" || (!isAbsolute(rel) && rel !== ".." && !rel.startsWith(`..${sep}`));
}

function editAllowed(root, resource) {
  if (typeof resource !== "string" || !resource || resource.includes("\0")) return false;
  const target = resolve(root, resource);
  const metadata = path => relative(root, path).split(sep).some(part => part.toLowerCase() === ".git");
  if (!contained(root, target) || metadata(target)) return false;
  // Resolve the nearest existing ancestor for new files too; a symlink must
  // not turn a location-relative edit into an external write.
  let ancestor = target;
  while (true) {
    try { lstatSync(ancestor); break; }
    catch (error) {
      if (error.code !== "ENOENT") return false;
      const parent = dirname(ancestor);
      if (parent === ancestor) return false;
      ancestor = parent;
    }
  }
  const actual = realpathSync(ancestor);
  return contained(root, actual) && !metadata(actual);
}

export default {
  id: "tessera.task-guard",
  async setup(ctx) {
    await ctx.permission.hook("evaluate", async event => {
      if (!guarded.has(event.action) || event.effect === "deny") return;
      // Set deny before any I/O. A damaged/missing binding or failed Git read
      // never restores the original allow/ask decision.
      const previous = event.effect;
      event.effect = "deny";
      event.message = "Tessera task guard could not validate the active assignment";
      try {
        const binding = JSON.parse(readFileSync(bindingPath, "utf8"));
        if (binding.schema_version !== 1 || binding.active !== true || binding.session !== event.sessionID) return;
        const assignmentArgs = ["--state-dir", binding.state_dir,
          "guard", "check-assignment", "--task", binding.task, "--harness", "opencode",
          "--session", binding.session, "--version", String(binding.assignment_version)];
        if (binding.run) assignmentArgs.push("--run", binding.run);
        const assignment = spawnSync(binding.executable, assignmentArgs, {
          encoding: "utf8", timeout: 2000, maxBuffer: 65536, stdio: ["ignore", "pipe", "pipe"],
        });
        if (assignment.error || assignment.status !== 0) return;
        const root = realpathSync(binding.worktree);
        if (root !== binding.worktree || realpathSync(ctx.location.directory) !== root) return;
        if (git(binding, ["symbolic-ref", "--quiet", "--short", "HEAD"]) !== binding.branch) return;
        if (realpathSync(git(binding, ["rev-parse", "--path-format=absolute", "--git-common-dir"])) !== binding.common_dir) return;
        if (event.action === "edit" && (!event.resources.length || !event.resources.every(path => editAllowed(root, path)))) return;
        // Keep native ask decisions. Approval behavior is never relaxed by the guard.
        event.effect = previous;
        event.message = undefined;
      } catch {
        // The denial above remains in effect.
      }
    });
  },
};
