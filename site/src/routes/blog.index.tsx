import { createFileRoute } from "@tanstack/react-router";
import { BLOG_FEED } from "../blog";
import { Shell } from "../components/shell";
import { POSTS } from "../posts";
import { pageHead } from "../seo";

const head = pageHead({
  path: "/blog",
  title: "Blog · woven",
  description: "Notes from the people making woven, the free, open-source browser.",
});

export const Route = createFileRoute("/blog/")({
  head: () => ({
    ...head,
    links: [
      ...head.links,
      { rel: "alternate", type: "application/atom+xml", title: "woven’s blog", href: BLOG_FEED },
    ],
  }),
  component: Blog,
});

function Blog() {
  return (
    <Shell here="/blog">
      <div className="top">
        <div>
          <h1>Blog</h1>
          <p className="lede">
            Notes from the people making woven: what we built, how it works, and why.{" "}
            <a href={BLOG_FEED}>Follow the feed</a>.
          </p>
        </div>
      </div>
      <ol className="posts">
        {POSTS.map((post) => (
          <li key={post.slug}>
            <a href={`/blog/${post.slug}`}>
              <div
                className={"post-cover"}
                aria-hidden
                dangerouslySetInnerHTML={{ __html: post.cover ?? '<div class="art moss"></div>' }}
              />
              <div className="post-words">
                <p className="post-meta">
                  <span>
                    {post.kind} · <time>{post.date}</time>
                  </span>
                  {post.draft && <span className="tag">Draft</span>}
                </p>
                <h2>{post.title}</h2>
                <p>{post.summary}</p>
              </div>
            </a>
          </li>
        ))}
      </ol>
    </Shell>
  );
}
