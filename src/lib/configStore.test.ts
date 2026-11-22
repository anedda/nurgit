import { beforeEach, describe, expect, it, vi } from "vitest";

const api = vi.hoisted(() => ({
  inTauri: vi.fn(() => true),
  loadConfig: vi.fn(),
  saveConfig: vi.fn(),
  backupConfig: vi.fn(),
  configPath: vi.fn(),
}));
vi.mock("../api", () => api);

import { configProblem, initConfigStore, readStored, resetConfigStore, setLegacy, writeStored, type Legacy } from "./configStore";

const flush = () => new Promise((r) => setTimeout(r, 0));

/** A previous copy of the three files, kept in an object instead of the browser storage. */
function legacySources(old: Partial<Record<"settings" | "recents" | "state", string>>) {
  const cleared: string[] = [];
  const source = (name: "settings" | "recents" | "state"): Legacy => ({
    read: () => old[name] ?? null,
    clear: () => void cleared.push(name),
  });
  setLegacy({ settings: source("settings"), recents: source("recents"), state: source("state") });
  return cleared;
}

beforeEach(() => {
  resetConfigStore();
  vi.clearAllMocks();
  api.inTauri.mockReturnValue(true);
  api.loadConfig.mockResolvedValue(null);
  api.saveConfig.mockResolvedValue(undefined);
  api.backupConfig.mockResolvedValue(undefined);
  api.configPath.mockResolvedValue("/home/ada/.nurgit");
});

describe("configStore", () => {
  it("reads the three files before the window is drawn", async () => {
    api.loadConfig.mockImplementation(async (f: string) => (f === "settings" ? '{"theme":"dark"}' : null));
    await initConfigStore();
    expect(readStored("settings")).toBe('{"theme":"dark"}');
    expect(readStored("recents")).toBeNull();
  });

  it("brings what the window kept before to the files, and drops the old copy only when all are read", async () => {
    const cleared = legacySources({ settings: '{"theme":"light"}', state: '{"panes":{"files":300}}' });
    await initConfigStore();
    expect(api.saveConfig).toHaveBeenCalledWith("settings", '{"theme":"light"}');
    expect(api.saveConfig).toHaveBeenCalledWith("state", '{"panes":{"files":300}}');
    expect(api.saveConfig).not.toHaveBeenCalledWith("recents", expect.anything());
    expect(cleared.sort()).toEqual(["settings", "state"]);
    expect(readStored("settings")).toBe('{"theme":"light"}');
  });

  it("does not drop the old copy if it could not be written", async () => {
    const cleared = legacySources({ settings: '{"theme":"light"}' });
    api.saveConfig.mockRejectedValue({ code: "err.config.io", params: {} });
    await initConfigStore();
    expect(cleared).toEqual([]);
    expect(configProblem()).toEqual({ code: "err.config.io", params: {} });
    expect(readStored("settings")).toBe('{"theme":"light"}');
  });

  it("a file that exists wins over the old copy", async () => {
    const cleared = legacySources({ settings: '{"theme":"light"}' });
    api.loadConfig.mockImplementation(async (f: string) => (f === "settings" ? '{"theme":"dark"}' : null));
    await initConfigStore();
    expect(readStored("settings")).toBe('{"theme":"dark"}');
    expect(cleared).toEqual([]);
  });

  it("a file that is not JSON is copied to .bak and starts again from the defaults", async () => {
    api.loadConfig.mockImplementation(async (f: string) => (f === "state" ? "{cut by hand" : null));
    await initConfigStore();
    expect(api.backupConfig).toHaveBeenCalledWith("state");
    expect(readStored("state")).toBeNull();
    writeStored("state", '{"a":1}');
    await flush();
    expect(api.saveConfig).toHaveBeenCalledWith("state", '{"a":1}');
  });

  it("a file that cannot be read and cannot be copied is not written, so its content is not lost", async () => {
    api.loadConfig.mockImplementation(async (f: string) => {
      if (f === "settings") throw { code: "err.config.io", params: {} };
      return null;
    });
    api.backupConfig.mockRejectedValue({ code: "err.config.io", params: {} });
    await initConfigStore();
    writeStored("settings", '{"theme":"dark"}');
    await flush();
    expect(api.saveConfig).not.toHaveBeenCalled();
    // The reason it was not written replaces the first error: that is what the person has to act on.
    expect((configProblem() as { code: string }).code).toBe("err.config.protected");
    // What the window chose is still there, until it closes.
    expect(readStored("settings")).toBe('{"theme":"dark"}');
  });

  it("an unreadable file that was copied can be written", async () => {
    api.loadConfig.mockImplementation(async (f: string) => {
      if (f === "recents") throw { code: "err.config.io", params: {} };
      return null;
    });
    await initConfigStore();
    writeStored("recents", "[]");
    await flush();
    expect(api.saveConfig).toHaveBeenCalledWith("recents", "[]");
  });

  it("writes one at a time for each file, and the last text wins", async () => {
    await initConfigStore();
    const releases: (() => void)[] = [];
    api.saveConfig.mockImplementation(() => new Promise<void>((r) => releases.push(r)));
    writeStored("state", "1");
    writeStored("state", "2");
    writeStored("state", "3");
    expect(api.saveConfig).toHaveBeenCalledTimes(1);
    releases[0]();
    await flush();
    expect(api.saveConfig).toHaveBeenCalledTimes(2);
    expect(api.saveConfig).toHaveBeenLastCalledWith("state", "3");
    releases[1]();
    await flush();
    expect(readStored("state")).toBe("3");
  });

  it("a file that arrives after the wait is protected", async () => {
    vi.useFakeTimers();
    try {
      api.loadConfig.mockImplementation((f: string) => (f === "state" ? new Promise(() => {}) : Promise.resolve(null)));
      const started = initConfigStore();
      await vi.advanceTimersByTimeAsync(3100);
      await started;
      writeStored("state", '{"a":1}');
      await vi.advanceTimersByTimeAsync(10);
      expect(api.saveConfig).not.toHaveBeenCalledWith("state", expect.anything());
      expect((configProblem() as { code: string }).code).toBe("err.config.protected");
    } finally {
      vi.useRealTimers();
    }
  });

  it("in a plain browser the files are in the browser storage", async () => {
    api.inTauri.mockReturnValue(false);
    const store = new Map<string, string>();
    vi.stubGlobal("localStorage", {
      getItem: (k: string) => store.get(k) ?? null,
      setItem: (k: string, v: string) => void store.set(k, v),
    });
    try {
      await initConfigStore();
      writeStored("settings", '{"theme":"dark"}');
      expect(store.get("nurgit.config.settings")).toBe('{"theme":"dark"}');
      expect(api.saveConfig).not.toHaveBeenCalled();
      resetConfigStore();
      await initConfigStore();
      expect(readStored("settings")).toBe('{"theme":"dark"}');
    } finally {
      vi.unstubAllGlobals();
    }
  });
});
