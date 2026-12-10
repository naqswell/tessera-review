// Tessera Last Turn adapter for OpenCode.
//
// This file is intentionally not installed by default. Copy or link it into
// OpenCode's plugin directory after reviewing the command below. It spawns the
// installed Tessera runtime synchronously for prompt admission so the baseline
// snapshot is requested before OpenCode continues into the turn.
//
// No session or recipient is guessed: the Rust runtime captures only when the
// event's session matches the worktree's explicit Tessera assignment.

import { spawnSync } from "node:child_process";
import { appendFileSync } from "node:fs";

const runtime = () => process.env.TESSERA_REVIEW_RUNTIME || "tessera-review";

function debug(value) {
  const path = process.env.TESSERA_OPENCODE_DEBUG;
  if (!path) return;
  try {
    appendFileSync(path, JSON.stringify(value) + "\n");
  } catch {
    // Diagnostics are optional.
  }
}

function send(event, properties = {}, extra = {}) {
  const payload = {
    event,
    session_id: properties.sessionID || properties.session ||
      properties.session?.id || properties.sessionId,
    cwd: properties.cwd || process.cwd(),
    turn_id: properties.turnID || properties.turn_id,
    ...extra,
  };
  if (!payload.session_id) return;
  try {
    const capture = Boolean(process.env.TESSERA_OPENCODE_DEBUG);
    const result = spawnSync(runtime(), ["turn", "hook", "opencode"], {
      input: JSON.stringify(payload),
      stdio: capture ? ["pipe", "pipe", "pipe"] : ["pipe", "ignore", "ignore"],
      timeout: 120_000,
      env: process.env,
    });
    if (capture) {
      debug({
        type: "hook-result",
        session: payload.session_id,
        event: payload.event,
        status: result.status,
        signal: result.signal,
        error: result.error?.message,
        stdout: (result.stdout || "").toString().slice(0, 2000),
        stderr: (result.stderr || "").toString().slice(0, 2000),
      });
    }
  } catch (error) {
    debug({
      type: "hook-error",
      session: payload.session_id,
      event: payload.event,
      error: error?.message || String(error),
    });
  }
}

function handle(event) {
  debug({
    type: event?.type,
    session: event?.data?.sessionID || event?.properties?.sessionID,
  });
  const properties = { ...(event?.data || {}), ...(event?.properties || {}) };
  switch (event?.type) {
    case "session.next.prompt.admitted":
    case "session.prompt":
    case "session.inbox.enqueued":
      send("prompt", properties);
      break;
    case "session.idle":
      send("idle", properties);
      break;
    case "session.execution.succeeded":
      send("idle", properties);
      break;
    case "session.execution.failed":
      send("failed", properties, {
        reason: properties.error?.message || properties.error || "OpenCode execution failed",
      });
      break;
    case "session.execution.interrupted":
      send("interrupt", properties);
      break;
    case "session.status": {
      const type = properties.status?.type || properties.status;
      if (type === "idle") send("idle", properties);
      break;
    }
    case "session.interrupt":
      send("interrupt", properties);
      break;
    default:
      break;
  }
}

export const TesseraLastTurnPlugin = async (ctx) => {
  const directory = ctx?.directory || ctx?.cwd || process.cwd();
  return {
    event: async ({ event }) => {
      if (!event?.type) return;
      handle({ ...event, properties: { cwd: directory, ...(event.properties || {}) } });
    },
  };
};

async function setup(ctx) {
  const directory = ctx?.directory || ctx?.cwd || process.cwd();
  if (typeof ctx?.session?.hook === "function") {
    await ctx.session.hook("prompt", async (properties) => {
      send("prompt", { ...properties, cwd: properties?.cwd || directory });
    });
  }
  const controller = new AbortController();
  let disposed = false;
  if (typeof ctx?.event?.subscribe === "function") {
    void (async () => {
      try {
        for await (const event of ctx.event.subscribe({ signal: controller.signal })) {
          if (disposed) break;
          if (!event?.type) continue;
          handle({ ...event, properties: { cwd: directory, ...(event.properties || {}) } });
        }
      } catch {
        // Subscription shutdown is not a capture failure.
      }
    })();
  }
  return () => {
    disposed = true;
    controller.abort();
  };
}

export default {
  id: "tessera-last-turn",
  server: TesseraLastTurnPlugin,
  setup,
};