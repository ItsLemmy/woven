import { existsSync, readFileSync, readdirSync } from "node:fs";
import { describe, expect, it } from "vite-plus/test";

const SRC = new URL("./", import.meta.url);
const ROUTES = new URL("./routes/", import.meta.url);
const FAVICON = new URL("../public/favicon.svg", import.meta.url);

function walk(dir: URL, prefix = ""): string[] {
  const out: string[] = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const rel = prefix ? `${prefix}/${entry.name}` : entry.name;
    if (entry.isDirectory()) out.push(...walk(new URL(`${entry.name}/`, dir), rel));
    else out.push(rel);
  }
  return out;
}

describe("site invariants", () => {
  it("keeps /privacy and /terms at their paths with Google's required privacy disclosures", () => {
    expect(existsSync(new URL("privacy.tsx", ROUTES))).toBe(true);
    expect(existsSync(new URL("terms.tsx", ROUTES))).toBe(true);
    const privacy = readFileSync(new URL("privacy.tsx", ROUTES), "utf8");
    expect(privacy).toContain("Signing in with Google");
    expect(privacy).toContain("Limited Use");
  });

  it("keeps favicon.svg strokes inside <g> with a dark-scheme rule", () => {
    const svg = readFileSync(FAVICON, "utf8");
    expect(svg).toContain("prefers-color-scheme:dark");
    expect(svg).toMatch(/<g[^>]*><path\b/);
  });

  it("writes woven lowercase everywhere in site copy", () => {
    const hits: string[] = [];
    for (const rel of walk(SRC)) {
      if (rel.endsWith("routeTree.gen.ts") || rel.includes(".test.") || !rel.match(/\.(tsx?|md)$/))
        continue;
      const text = readFileSync(new URL(rel, SRC), "utf8");
      if (/\bWoven\b/.test(text)) hits.push(rel);
    }
    expect(hits).toEqual([]);
  });

  it("gives every static Knot its own unique mask id across components and routes", () => {
    const seen = new Map<string, string>();
    const dupes: string[] = [];
    for (const rel of walk(SRC)) {
      if (!rel.endsWith(".tsx") || rel.includes(".test.")) continue;
      const text = readFileSync(new URL(rel, SRC), "utf8");
      for (const match of text.matchAll(/<Knot\b[^>]*\bid="([^"]+)"/g)) {
        const id = match[1];
        if (seen.has(id)) dupes.push(`${id} (${seen.get(id)} and ${rel})`);
        else seen.set(id, rel);
      }
    }
    expect(dupes).toEqual([]);
  });

  it("suppresses CSS transitions globally under prefers-reduced-motion: reduce", () => {
    const css = readFileSync(new URL("./styles.css", SRC), "utf8");
    expect(css).toMatch(
      /@media\s*\(prefers-reduced-motion:\s*reduce\)\s*\{[\s\S]*transition-duration:\s*0\.01ms\s*!important/,
    );
  });
});
