import { readFileSync, readdirSync } from "node:fs";
import { describe, expect, it } from "vite-plus/test";
import { blogFeed, readPost, readPosts } from "./blog";

const post = (head: string, body = "Words.") => `---\n${head}\n---\n${body}\n`;
const A = post("title: First\ndate: 2 November 2026\nsummary: The first.\nauthor: A");
const B = post("title: Second: a colon\ndate: 20 November 2026\nsummary: The second.\nauthor: A");
const DRAFT = post(
  "title: Soon\ndate: 27 November 2026\nsummary: Not yet.\nauthor: A\ndraft: true",
);

describe("the blog", () => {
  it("reads every post in src/blog", () => {
    const folder = new URL("./blog/", import.meta.url);
    for (const name of readdirSync(folder).filter((one) => one.endsWith(".md")))
      readPost(name.slice(0, -3), readFileSync(new URL(name, folder), "utf8"));
  });

  it("reads a post's head and renders its Markdown, pictures loading lazily", () => {
    const read = readPost(
      "second",
      post(
        "title: A: b\ndate: 1 November 2026\nsummary: S.\nauthor: A",
        "![x](/media/blog/x.webp)",
      ),
    );
    expect(read.title).toBe("A: b");
    expect(read.draft).toBe(false);
    expect(read.html).toContain('<img loading="lazy" decoding="async" src="/media/blog/x.webp"');
  });

  it("refuses a post without its head, its author or with a day the feed can't read", () => {
    expect(() => readPost("x", "No head.")).toThrow();
    expect(() => readPost("x", post("title: T\nsummary: S.\nauthor: A"))).toThrow();
    expect(() => readPost("x", post("title: T\ndate: 1 November 2026\nsummary: S."))).toThrow();
    expect(() =>
      readPost("x", post("title: T\ndate: November 2026\nsummary: S.\nauthor: A")),
    ).toThrow();
  });

  it("lists posts newest first, and drafts only when asked", () => {
    const files = { "./blog/a.md": A, "./blog/b.md": B, "./blog/soon.md": DRAFT };
    expect(readPosts(files, false).map((one) => one.slug)).toEqual(["b", "a"]);
    expect(readPosts(files, true).map((one) => one.slug)).toEqual(["soon", "b", "a"]);
  });

  it("gives the feed each post in full, its links naming the site", () => {
    const feed = blogFeed([
      readPost(
        "a",
        post("title: <A>\ndate: 2 November 2026\nsummary: S.\nauthor: Ann", "[Help](/help)"),
      ),
    ]);
    expect(feed).toContain("<id>https://wovenbrowser.com/blog/a</id>");
    expect(feed).toContain("<title>&lt;A&gt;</title>");
    expect(feed).toContain("<author><name>Ann</name></author>");
    expect(feed).toContain("href=&quot;https://wovenbrowser.com/help&quot;");
  });
});
