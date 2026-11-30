import { Marked } from "marked";
import { dayOf, escape } from "./feed";
import { SITE } from "./seo";

export type Post = {
  slug: string;
  title: string;
  date: string;
  summary: string;
  author: string;
  kind: string;
  draft: boolean;
  cover?: string;
  html: string;
  headings: [id: string, text: string][];
  minutes: number;
};

export const KINDS = ["News", "Guides", "Stories"];

export const BLOG_FEED = "/blog.xml";

const idOf = (text: string) =>
  text
    .toLowerCase()
    .replace(/<[^>]+>|&[a-z#0-9]+;/g, "")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");

export function readPost(slug: string, source: string): Post {
  const parts = /^---\n([\s\S]*?)\n---\n([\s\S]*)$/.exec(source.replace(/\r\n/g, "\n"));
  if (!parts) throw new Error(`src/blog/${slug}.md doesn't open with its head between --- lines`);
  const head = Object.fromEntries(
    parts[1]!.split("\n").flatMap((line) => {
      const at = line.indexOf(":");
      return at > 0 ? [[line.slice(0, at).trim(), line.slice(at + 1).trim()]] : [];
    }),
  );
  for (const key of ["title", "date", "summary", "author"])
    if (!head[key]) throw new Error(`src/blog/${slug}.md has no ${key}`);
  dayOf(head.date);
  const kind = head.kind || "News";
  if (!KINDS.includes(kind))
    throw new Error(`src/blog/${slug}.md's kind isn't one of ${KINDS.join(", ")}`);
  const [, cover, body] = /^\s*([\s\S]*?)\n<!-- \/cover -->\n([\s\S]*)$/.exec(parts[2]!) ?? [
    "",
    undefined,
    parts[2]!,
  ];
  const headings: Post["headings"] = [];
  const markdown = new Marked({
    renderer: {
      heading({ tokens, depth, text }) {
        const words = this.parser.parseInline(tokens);
        if (depth !== 2) return `<h${depth}>${words}</h${depth}>\n`;
        const id = idOf(text);
        headings.push([id, words.replace(/<[^>]+>/g, "")]);
        return `<h2 id="${id}"><a href="#${id}">${words}</a></h2>\n`;
      },
    },
  });
  const html = (markdown.parse(body!, { async: false }) as string).replace(
    /<img /g,
    '<img loading="lazy" decoding="async" ',
  );
  const words = body!
    .replace(/<[^>]+>/g, " ")
    .split(/\s+/)
    .filter(Boolean).length;
  return {
    slug,
    title: head.title,
    date: head.date,
    summary: head.summary,
    author: head.author,
    kind,
    draft: head.draft === "true",
    cover: cover?.trim() || undefined,
    html,
    headings,
    minutes: Math.max(1, Math.round(words / 230)),
  };
}

export function readPosts(files: Record<string, string>, drafts: boolean): Post[] {
  return Object.entries(files)
    .map(([path, source]) => readPost(path.replace(/^.*\/|\.md$/g, ""), source))
    .filter((post) => drafts || !post.draft)
    .sort((a, b) => dayOf(b.date).localeCompare(dayOf(a.date)) || a.title.localeCompare(b.title));
}

export function blogFeed(posts: Post[]) {
  const page = `${SITE}/blog`;
  const entries = posts.map((post) => {
    const url = `${page}/${post.slug}`;
    const html = post.html.replace(/(href|src)="\//g, `$1="${SITE}/`);
    return `  <entry>
    <id>${url}</id>
    <title>${escape(post.title)}</title>
    <link href="${url}"/>
    <updated>${dayOf(post.date)}</updated>
    <author><name>${escape(post.author)}</name></author>
    <summary>${escape(post.summary)}</summary>
    <content type="html">${escape(html)}</content>
  </entry>`;
  });
  return `<?xml version="1.0" encoding="utf-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <id>${page}</id>
  <title>woven’s blog</title>
  <subtitle>Notes from the people making woven, the free, open-source browser.</subtitle>
  <link href="${page}"/>
  <link rel="self" href="${SITE}${BLOG_FEED}"/>
  <updated>${posts[0] ? dayOf(posts[0].date) : "1970-01-01T00:00:00Z"}</updated>
  <author><name>woven</name></author>
${entries.join("\n")}
</feed>
`;
}
