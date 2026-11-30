import { tanstackStart } from "@tanstack/react-start/plugin/vite";
import viteReact from "@vitejs/plugin-react";
import { defineConfig } from "vite-plus";
import { readFileSync, readdirSync } from "node:fs";
import { BLOG_FEED, blogFeed, readPosts } from "./src/blog";
import { changelogFeed } from "./src/feed";
import { FEED } from "./src/seo";

const PUBLISHED = process.env.WOVEN_PUBLISHED ?? process.env.ILO_PUBLISHED;

const posts = (drafts: boolean) => {
  const folder = new URL("./src/blog/", import.meta.url);
  const files = readdirSync(folder).filter((name) => name.endsWith(".md"));
  return readPosts(
    Object.fromEntries(files.map((name) => [name, readFileSync(new URL(name, folder), "utf8")])),
    drafts,
  );
};

const BLOG = posts(false).length > 0;

export default defineConfig({
  plugins: [
    tanstackStart({
      prerender: { enabled: true, crawlLinks: true },
      pages: [
        { path: "/404", prerender: { outputPath: "/404.html" }, sitemap: { exclude: true } },
        { path: FEED, prerender: { enabled: false }, sitemap: { exclude: true } },
        { path: BLOG_FEED, prerender: { enabled: false }, sitemap: { exclude: true } },
        ...(BLOG
          ? []
          : [{ path: "/blog/", prerender: { enabled: false }, sitemap: { exclude: true } }]),
      ],
      sitemap: { enabled: true, host: "https://wovenbrowser.com" },
    }),
    viteReact(),
    {
      name: "woven:feeds",
      generateBundle() {
        if (this.environment.name !== "client") return;
        this.emitFile({
          type: "asset",
          fileName: FEED.slice(1),
          source: changelogFeed(undefined, PUBLISHED),
        });
        if (BLOG)
          this.emitFile({
            type: "asset",
            fileName: BLOG_FEED.slice(1),
            source: blogFeed(posts(false)),
          });
      },
      configureServer(server) {
        server.middlewares.use(FEED, (_, response) => {
          response.setHeader("content-type", "application/atom+xml; charset=utf-8");
          response.end(changelogFeed(undefined, PUBLISHED));
        });
        server.middlewares.use(BLOG_FEED, (_, response) => {
          response.setHeader("content-type", "application/atom+xml; charset=utf-8");
          response.end(blogFeed(posts(true)));
        });
      },
    },
    {
      name: "woven:reload",
      configureServer(server) {
        server.watcher.on("change", (file) => {
          if (file.includes("/src/")) server.ws.send({ type: "custom", event: "woven:changed" });
        });
      },
    },
  ],
  envPrefix: ["VITE_", "WOVEN_PUBLISHED", "ILO_PUBLISHED"],
  fmt: { ignorePatterns: ["src/routeTree.gen.ts"] },
  lint: {
    ignorePatterns: ["src/routeTree.gen.ts"],
    options: { typeAware: true, typeCheck: true },
  },
});
