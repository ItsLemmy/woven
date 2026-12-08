import { createFileRoute } from "@tanstack/react-router";
import { TextPage } from "../components/text-page";
import { SOURCE } from "../downloads";
import { pageHead } from "../seo";

export const Route = createFileRoute("/terms")({
  head: () =>
    pageHead({
      path: "/terms",
      title: "Terms · woven",
      description:
        "The terms for woven, its sync service and this site: the browser's licence, your own assistant's terms, and what a woven account asks of you.",
    }),
  component: Terms,
});

const INDEX: [string, string][] = [
  ["browser", "The browser"],
  ["assistant", "Your assistant"],
  ["sync", "Sync and accounts"],
  ["name", "The name and the knot"],
  ["site", "This site"],
  ["changes", "Changes and questions"],
];

function Terms() {
  return (
    <TextPage
      title="Terms"
      index={INDEX}
      lead={
        <>
          The terms for woven, its sync service and this site, in plain words. They’re short because
          woven asks little of you: it’s free software, and most of it runs on your computer alone.
        </>
      }
    >
      <section id="browser">
        <h2>The browser</h2>
        <p>
          woven is free software under the GNU General Public License, version 3 or later. The{" "}
          <a href={`${SOURCE}/blob/main/LICENSE`}>licence</a> is the whole of the terms for using,
          copying, changing and sharing it, and it asks nothing of you to use it. As it says, woven
          comes with no warranty.
        </p>
        <p>
          woven is built from other free software, Chromium first, under their own licences.
          Settings › About opens woven’s licence and the list of the others.
        </p>
      </section>

      <section id="assistant">
        <h2>Your assistant</h2>
        <p>
          Threads run on Claude, through the Claude Code app on your computer, or on ChatGPT,
          through Sign in with ChatGPT, under your own account with Anthropic or OpenAI. That company’s terms cover the account
          and what you ask of it; woven isn’t a party to them.
        </p>
        <p>
          A thread works in your browser, signed in where you are, so what it does on a site is done
          as you, and the site’s own terms apply to it as they do to you.
        </p>
      </section>

      <section id="sync">
        <h2>Sync and accounts</h2>
        <p>
          A woven account is only for sync, and woven works without one. It’s free to use. You sign
          in with a code mailed to you, a passkey or Google, and what you sync is encrypted on your
          devices with recovery words only they have, so the server keeps it without being able to
          read it. <a href="/privacy">Privacy</a> says what the server can see.
        </p>
        <p>
          An account can sync up to 200,000 items and 256 MB; past that, syncing waits. Use it for
          your own browsing, and don’t try to get past its limits or into anyone else’s account.
        </p>
        <p>
          Settings › Sync &amp; Import › Delete Account deletes your account and everything it kept
          on the server, with or without your recovery words. Your devices keep their Spaces,
          bookmarks and passwords.
        </p>
        <p>
          The service is offered as it is, and it may change or stop. What you sync stays on your
          devices either way, and you can run a server of your own from{" "}
          <a href="https://github.com/MartinPTielemans/ilo-server">its source</a>, which is free
          software under the AGPL-3.0.
        </p>
      </section>

      <section id="name">
        <h2>The name and the knot</h2>
        <p>
          The licence covers woven’s code, not its name or its knot. Build and share your own copy
          as you like, under a name and an icon of your own.
        </p>
      </section>

      <section id="site">
        <h2>This site</h2>
        <p>
          wovenbrowser.com sets no cookies and runs no trackers. Its own source is free software
          under the <a href={`${SOURCE}/blob/main/site/LICENSE`}>MIT licence</a>.
        </p>
      </section>

      <section id="changes">
        <h2>Changes and questions</h2>
        <p>
          Ask on <a href={`${SOURCE}/issues`}>GitHub</a>, and report a security problem privately
          through its <a href={`${SOURCE}/security`}>security page</a>. Every change to this page is
          in <a href={`${SOURCE}/commits/main/site/src/routes/terms.tsx`}>the site’s history</a>.
          Last changed 8 December 2026.
        </p>
      </section>
    </TextPage>
  );
}
