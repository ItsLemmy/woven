import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vite-plus/test";
import type { Release } from "../changelog";

vi.mock("../changelog", async (actual) => ({
  ...(await actual<typeof import("../changelog")>()),
  RELEASES: [
    {
      version: "9.9.9",
      summary: "Not out yet.",
      changes: [{ kind: "new", area: "Tabs", text: "Something still to come." }],
    },
    {
      version: "9.9.8",
      date: "2 November 2026",
      summary: "Out.",
      changes: [
        { kind: "fixed", area: "Tabs", text: "Something fixed.", only: ["linux"] },
        { kind: "new", area: "Tabs", text: "Something new." },
      ],
    },
    {
      version: "9.9.8",
      name: "ilo",
      date: "1 November 2026",
      summary: "Out as ilo.",
      changes: [{ kind: "new", area: "Tabs", text: "Something old." }],
    },
  ] satisfies Release[],
}));

describe("the changelog page", () => {
  it("leaves out a release with no date, and lists one that's out by kind", async () => {
    const { Route } = await import("./changelog");
    const component = Route.options.component as NonNullable<typeof Route.options.component> & {
      preload?: () => Promise<void>;
    };
    await component.preload?.();
    const page = renderToStaticMarkup(createElement(component));
    expect(page).toContain('id="9.9.8"');
    expect(page).not.toContain("9.9.9");
    expect(page).not.toContain("Something still to come.");
    expect(page.indexOf("Something new.")).toBeLessThan(page.indexOf("Something fixed."));
    expect(page).toContain('<li data-os="linux" data-area="Tabs">');
    expect(page).toMatch(
      /<details class="kind fixed"><summary><h3>Fixed <span>1<\/span><\/h3><span class="in">in Tabs<\/span>/,
    );
    expect(page).not.toMatch(/<details class="kind new"/);
    expect(page).toContain('id="ilo-9.9.8"');
    expect(page.indexOf('id="9.9.8"')).toBeLessThan(page.indexOf('class="era"'));
    expect(page.indexOf('class="era"')).toBeLessThan(page.indexOf("Something old."));
  });
});
