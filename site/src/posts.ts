import { readPosts } from "./blog";

export const POSTS = readPosts(
  import.meta.glob<string>("./blog/*.md", { query: "?raw", import: "default", eager: true }),
  import.meta.env.DEV,
);
