import { createFileRoute, notFound } from "@tanstack/react-router";
import { BLOG_FEED } from "../blog";
import { Shell } from "../components/shell";
import { Side } from "../components/side";
import { POSTS } from "../posts";
import { pageHead } from "../seo";

export const Route = createFileRoute("/blog/$slug")({
  loader: ({ params }) => {
    const post = POSTS.find((one) => one.slug === params.slug);
    if (!post) throw notFound();
    return post;
  },
  head: ({ loaderData: post }) => {
    if (!post) return {};
    const head = pageHead({
      path: `/blog/${post.slug}`,
      title: `${post.title} · woven`,
      description: post.summary,
    });
    return {
      ...head,
      links: [
        ...head.links,
        { rel: "alternate", type: "application/atom+xml", title: "woven’s blog", href: BLOG_FEED },
      ],
    };
  },
  component: Post,
});

function Post() {
  const post = Route.useLoaderData();
  const long = post.headings.length >= 3;
  return (
    <Shell here="/blog">
      <article>
        <div className="top post-top">
          <p className="post-meta">
            <span>
              <a href="/blog">Blog</a> / {post.kind}
            </span>
          </p>
          <h1>{post.title}</h1>
          <p className="lede">{post.summary}</p>
          <p className="post-meta">
            <span>
              {post.author} · <time>{post.date}</time> · {post.minutes} min read
            </span>
          </p>
        </div>
        {post.cover && (
          <div
            className="post-cover wide"
            aria-hidden
            dangerouslySetInnerHTML={{ __html: post.cover }}
          />
        )}
        <div className={long ? "cols wide" : "cols alone"}>
          {long && (
            <Side label="On this page">
              {post.headings.map(([id, text]) => (
                <a key={id} href={`#${id}`}>
                  {text}
                </a>
              ))}
            </Side>
          )}
          <div>
            <div className="text prose" dangerouslySetInnerHTML={{ __html: post.html }} />
            <p className="post-end">
              <a href="/blog">All posts</a> · <a href={BLOG_FEED}>Follow the feed</a>
            </p>
          </div>
        </div>
      </article>
    </Shell>
  );
}
