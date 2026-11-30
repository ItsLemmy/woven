import { runInNewContext } from "node:vm";
import { describe, expect, it } from "vite-plus/test";
import { cantRun, downloadUrl, PLATFORMS } from "./downloads";
import { PAGE } from "./page";
import { SEND, SEND_LABEL } from "./send";

const WINDOWS = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/141.0.0.0 Safari/537.36";
const MAC = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Chrome/141.0.0.0 Safari/537.36";
const IPHONE = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_6 like Mac OS X) Mobile/15E148 Safari/604.1";

function link(get: string) {
  let pressed: ((event: { preventDefault(): void }) => void) | undefined;
  return {
    dataset: { get },
    href: "first" as string | undefined,
    textContent: "Download for Mac",
    removeAttribute(name: string) {
      if (name === "href") this.href = undefined;
    },
    setAttribute() {},
    classList: { add(this: void) {} },
    addEventListener: (_: string, press: typeof pressed) => (pressed = press),
    press: (event: { preventDefault(): void }) => pressed?.(event),
  };
}

function run(agent: string, navigator: object = {}) {
  const links = [link(""), link("linux")];
  runInNewContext(PAGE, {
    navigator: { userAgent: agent, maxTouchPoints: 0, ...navigator },
    document: {
      querySelector: (selector: string) =>
        selector.startsWith("link") ? { href: "https://wovenbrowser.com/linux" } : null,
      querySelectorAll: (selector: string) => (selector.startsWith("a") ? links : []),
    },
    matchMedia: () => ({ matches: false, addEventListener() {} }),
  });
  return links;
}

describe("the pages' script", () => {
  it("names the top's download for the visitor's computer, and leaves a platform's own alone", () => {
    const [top, own] = run(WINDOWS);
    const windows = PLATFORMS.find((platform) => platform.id === "windows")!;
    expect(top.textContent).toBe("Download for Windows");
    expect(top.href).toBe(downloadUrl(windows));
    expect(own.textContent).toBe("Download for Mac");
    expect(own.href).toBe("first");
  });

  it("sends woven to the visitor's computer from a phone, a platform's page by its own address", () => {
    const [top, own] = run(IPHONE);
    expect(top.textContent).toBe(SEND_LABEL.brief);
    expect(top.href).toContain(encodeURIComponent(SEND.url));
    expect(own.textContent).toBe(SEND_LABEL.full);
    expect(own.href).toMatch(/^mailto:\?subject=woven&body=/);
    expect(own.href).toContain(encodeURIComponent("https://wovenbrowser.com/linux"));
  });

  it("opens the phone's share sheet where there is one, and the mail where there isn't", () => {
    const shared: unknown[] = [];
    let prevented = 0;
    const event = { preventDefault: () => prevented++ };
    const share = (sent: unknown) => (shared.push(sent), Promise.resolve());

    run(IPHONE, { share })[0].press(event);
    expect(shared).toEqual([SEND]);
    expect(prevented).toBe(1);

    run(IPHONE)[0].press(event);
    expect(prevented).toBe(1);
  });

  it("says on the button why a computer its browser describes can't run woven, and offers none", async () => {
    const hints = { platformVersion: "14.6.1", architecture: "arm", bitness: "64" };
    const userAgentData = { getHighEntropyValues: () => Promise.resolve(hints) };
    const [top, own] = run(MAC, { userAgentData });
    await new Promise((settle) => setTimeout(settle));
    expect(top.textContent).toBe("Needs macOS 15 or later");
    expect(top.href).toBeUndefined();
    expect(own.href).toBe("first");
  });
});

describe("what a computer needs", () => {
  it("turns away only what the browser says can't run woven", () => {
    expect(cantRun("mac", { platformVersion: "15.1.0", architecture: "arm" })).toBeUndefined();
    expect(cantRun("mac", { platformVersion: "26.0.0", architecture: "x86" })).toBe(
      "Needs a Mac with Apple silicon",
    );
    expect(cantRun("windows", { platformVersion: "6.0.0", bitness: "64" })).toBe(
      "Needs Windows 10, version 1809, or later",
    );
    expect(cantRun("windows", { platformVersion: "15.0.0", bitness: "64" })).toBeUndefined();
    expect(cantRun("linux", { architecture: "arm" })).toBe("Needs an x64 computer");
    expect(cantRun("mac", {})).toBeUndefined();
  });
});
