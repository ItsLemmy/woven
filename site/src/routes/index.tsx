import { createFileRoute } from "@tanstack/react-router";
import { published, titled } from "../changelog";
import { DownloadLink, StandInNote } from "../components/download";
import { GitHubMark } from "../components/github-mark";
import { Knot } from "../components/knot";
import { Shell } from "../components/shell";
import { PLATFORM_LIST, SOURCE, STAGE } from "../downloads";
import { FAQ } from "../faq";
import { CONTRIBUTORS, FACES, FACES_SHOWN, STARS } from "../github";
import { pageHead, structuredData } from "../seo";
import { SITES } from "../sites";

const description = `woven is a free, open-source browser where your own Claude or ChatGPT works in tabs of its own, signed in as you. ${STAGE.charAt(0).toUpperCase()}${STAGE.slice(1)} for ${PLATFORM_LIST}.`;

export const Route = createFileRoute("/")({
  head: () =>
    pageHead({
      path: "/",
      title: "woven: a browser for you, with tabs for your agents",
      description,
      data: structuredData(description),
    }),
  component: Home,
});

const WINDOW = { width: 2480, height: 1560 };

const count = (n: number, one: string) => `${n.toLocaleString("en")} ${n === 1 ? one : `${one}s`}`;

const ASKED = [
  "Is woven free?",
  "Can a thread see my passwords?",
  "Which assistants work with woven?",
  "What is woven built on?",
  "Can my own agent use woven?",
  "Does woven collect my data?",
].map((question) => FAQ.find((entry) => entry.question === question)!);

function Home() {
  const [latest] = published(
    undefined,
    import.meta.env.WOVEN_PUBLISHED ?? import.meta.env.ILO_PUBLISHED,
  );
  return (
    <Shell name="home">
      <section className="hero" style={{ backgroundImage: "url(/media/woven/sky.webp)" }}>
        <h1 className="rise">
          <span>
            A browser for you, <br />
            with tabs for your agents.
          </span>
        </h1>
        <div className="actions rise">
          <DownloadLink className="button" />
          <StandInNote />
        </div>
        <div className="hero-window rise">
          <img
            className="window"
            src="/media/woven/thread-at-work.webp"
            alt="A thread buying A Short Hike on itch.io if it costs under $10: its steps beside the sidebar, and the two pages it’s working in."
            {...WINDOW}
            fetchPriority="high"
          />
        </div>
      </section>

      <section className="any">
        <div className="any-text reveal" id="threads">
          <p className="label">Any site</p>
          <h2 className="say">
            If you can do it in a tab, <span>so can a thread.</span>
          </h2>
          <p>
            No MCP server for each service and no API keys to hand out. A thread uses the same
            dashboards you do, signed in as you, and stops before it pays, orders or sends anything
            unless you’ve given it full access.
          </p>
        </div>
        <div className="deck">
          <ul className="tiles" aria-label="Sites a thread works on, and something to ask there">
            {SITES.map((site, index) => (
              <li
                key={site.name}
                className={site.turn && site.turn <= 2 ? "shown" : undefined}
                data-turn={site.turn}
                style={{ "--i": index % 8 } as React.CSSProperties}
              >
                <img
                  className={site.icon.endsWith(".svg") ? "logo" : undefined}
                  src={site.icon}
                  alt={site.name}
                  width={160}
                  height={160}
                  loading="lazy"
                  decoding="async"
                />
                <i>{site.ask}</i>
              </li>
            ))}
          </ul>
        </div>
      </section>

      <section className="yours">
        <div className="reveal">
          <p className="label">Yours</p>
          <h2 className="say wrap">
            Yours, all the way down.{" "}
            <span>Your assistant, your accounts, your copy of the code.</span>
          </h2>
        </div>
        <div className="cards">
          <article className="reveal">
            <div className="art dusk">
              <div className="glass sign" aria-hidden>
                <small>Assistant</small>
                <div className="sign-row">
                  <b>Claude</b>
                  <span>Signed in</span>
                </div>
                <div className="sign-row">
                  <b>ChatGPT</b>
                  <span className="sign-in">Sign In</span>
                </div>
              </div>
            </div>
            <p>
              <strong>Your own assistant.</strong> Threads run Claude Code or Codex on your Claude
              or ChatGPT plan, with no API key needed and no AI service from woven.
            </p>
          </article>
          <article className="reveal">
            <div className="art tide">
              <div className="ask" aria-hidden>
                <Knot id="knot-ask" className="ask-knot" />
                Check the staging dashboard
              </div>
              <div className="glass login" aria-hidden>
                <b>Sign in</b>
                <div className="field-line">sam@example.com</div>
                <div className="field-line dots">••••••••••</div>
                <div className="manager">
                  <small>Your password manager</small>
                  <div className="account on">Personal · sam@example.com</div>
                  <div className="account">Work · sam@studio.example</div>
                </div>
              </div>
            </div>
            <p>
              <strong>It signs in for you.</strong> A thread signs in through your password manager,
              picking the account by its name. The password goes from the manager into the page, and
              your assistant never reads it.
            </p>
          </article>
          <article className="reveal">
            <a
              className="art moss"
              href={SOURCE}
              aria-label={`woven on GitHub: ${count(STARS, "star")}, ${count(CONTRIBUTORS.length, "contributor")}`}
            >
              <div className="glass repo" aria-hidden>
                <small>
                  <GitHubMark />
                  woven · GPL-3.0
                </small>
                <p className="repo-stars">
                  <b>{STARS.toLocaleString("en")}</b> {STARS === 1 ? "star" : "stars"}
                </p>
                <div className="repo-people">
                  <span className="faces">
                    {CONTRIBUTORS.slice(0, FACES_SHOWN).map(({ login, face }) =>
                      face ? (
                        <img
                          key={login}
                          data-login={login}
                          src={`${FACES}/${face}`}
                          alt=""
                          width={64}
                          height={64}
                          loading="lazy"
                          decoding="async"
                        />
                      ) : (
                        <i key={login} data-login={login} />
                      ),
                    )}
                  </span>
                  <span className="repo-count">{count(CONTRIBUTORS.length, "contributor")}</span>
                </div>
              </div>
            </a>
            <p>
              <strong>Free, and open source.</strong> woven’s own code is GPL-3.0, and woven is free
              to use. Sync is end-to-end encrypted, and woven can sync through a server of your own.
            </p>
          </article>
        </div>
      </section>

      <section className="asked" aria-labelledby="asked-label">
        <div>
          <h2 className="label" id="asked-label">
            Questions
          </h2>
          <a className="more" href="/help">
            More in Help <span aria-hidden>→</span>
          </a>
        </div>
        <div className="asked-list reveal">
          {ASKED.map(({ question, answer }) => (
            <details key={question}>
              <summary>{question}</summary>
              <p>{answer}</p>
            </details>
          ))}
        </div>
      </section>

      <section className="changes">
        <div className="changes-head reveal">
          <h2 className="say">
            Changelog. <span>What changed, release by release.</span>
          </h2>
          <a className="more" href="/changelog">
            All releases <span aria-hidden>→</span>
          </a>
        </div>
        <a className="latest reveal" href="/changelog">
          <b>{titled(latest)}</b>
          <p>{latest.summary}</p>
          <small>{latest.date}</small>
        </a>
      </section>
    </Shell>
  );
}
