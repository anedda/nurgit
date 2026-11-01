import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { availableLanguages, catalogs, describeError, FALLBACK_LANGUAGE, resolveLanguage, translate } from "./index";

const PLURAL = /_(zero|one|two|few|many|other)$/;
const base = (key: string) => key.replace(PLURAL, "");
const placeholders = (text: string) => [...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort().join(",");

describe("catalogo", () => {
  const en = catalogs[FALLBACK_LANGUAGE];
  const enBases = new Set(Object.keys(en).map(base));

  it("esistono inglese e italiano", () => {
    expect(availableLanguages().map((l) => l.code)).toEqual(expect.arrayContaining(["en", "it"]));
  });

  for (const [code, catalog] of Object.entries(catalogs)) {
    it(`${code}: ha le stesse voci dell'inglese e nessuna in più`, () => {
      const bases = new Set(Object.keys(catalog).map(base));
      expect([...enBases].filter((k) => !bases.has(k))).toEqual([]);
      expect([...bases].filter((k) => !enBases.has(k))).toEqual([]);
    });
    it(`${code}: stessi segnaposto dell'inglese e nessun testo vuoto`, () => {
      const problems: string[] = [];
      for (const [key, text] of Object.entries(catalog)) {
        if (!text.trim()) problems.push(`${key}: vuoto`);
        const ref = en[key] ?? en[`${base(key)}_other`] ?? en[base(key)];
        if (ref !== undefined && placeholders(ref) !== placeholders(text)) problems.push(`${key}: segnaposto diversi`);
      }
      expect(problems).toEqual([]);
    });
  }
});

describe("chiavi usate nel codice", () => {
  // Every t("key") in src must exist in English, so a typo does not show up as a raw key in the window.
  const files: string[] = [];
  const walk = (dir: string) => {
    for (const e of readdirSync(dir, { withFileTypes: true })) {
      const p = join(dir, e.name);
      if (e.isDirectory()) walk(p);
      // index.ts only mentions `t("key")` in its documentation comment.
      else if (/\.tsx?$/.test(e.name) && !/\.test\.ts$/.test(e.name) && e.name !== "index.ts") files.push(p);
    }
  };
  walk(join(__dirname, ".."));
  it("sono tutte nel catalogo inglese", () => {
    const en = catalogs[FALLBACK_LANGUAGE];
    const missing: string[] = [];
    for (const f of files) {
      const text = readFileSync(f, "utf8");
      for (const m of text.matchAll(/\bt\(\s*"([\w.]+)"/g)) {
        const key = m[1];
        if (!(key in en) && !(`${key}_other` in en)) missing.push(`${f.split("src/")[1]}: ${key}`);
      }
    }
    expect(missing).toEqual([]);
  });
});

describe("translate", () => {
  it("riempie i segnaposto", () => {
    expect(translate("en", "git.found", { version: "2.43.0" })).toBe("Git 2.43.0 found");
    expect(translate("it", "git.found", { version: "2.43.0" })).toBe("Trovato Git 2.43.0");
  });
  it("una chiave mancante in una lingua si legge in inglese", () => {
    catalogs.zz = { "lang.name": "Zed" };
    expect(translate("zz", "win.close")).toBe("Close");
    delete catalogs.zz;
  });
  it("una chiave sconosciuta si mostra com'è", () => {
    expect(translate("en", "no.such.key")).toBe("no.such.key");
  });
});

describe("resolveLanguage", () => {
  it("segue la lingua del sistema, con ripiego sull'inglese", () => {
    expect(resolveLanguage("auto", ["it-IT"])).toBe("it");
    expect(resolveLanguage("auto", ["fr-FR", "it"])).toBe("it");
    expect(resolveLanguage("auto", ["fr-FR"])).toBe("en");
    expect(resolveLanguage("it", ["en-US"])).toBe("it");
  });
});

describe("describeError", () => {
  it("traduce un errore codificato di Rust", () => {
    const e = { code: "err.git.notFound", params: { program: "git" } };
    expect(describeError(e, (k, p) => translate("en", k, p))).toContain("Git was not found (git)");
    expect(describeError(e, (k, p) => translate("it", k, p))).toContain("Git non è stato trovato (git)");
  });
  it("lascia com'è un errore che non è codificato", () => {
    expect(describeError(new Error("boom"), (k) => k)).toBe("Error: boom");
    expect(describeError({ code: "err.unknown" }, (k) => k)).toBe("err.unknown");
  });
});
