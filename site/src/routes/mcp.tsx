import { createFileRoute } from "@tanstack/react-router";
import { FeaturePage } from "../components/feature-page";
import { pageHead } from "../seo";

export const Route = createFileRoute("/mcp")({
  head: () =>
    pageHead({
      path: "/mcp",
      title: "MCP server · woven",
      description:
        "woven has a built-in MCP server: Claude Code, Codex or any MCP client can work in woven from outside, in tabs of its own, with the same limits as a thread.",
    }),
  component: Mcp,
});

function Mcp() {
  return (
    <FeaturePage
      label="MCP server"
      title="Your own agent, working in woven."
      lede="woven has a built-in MCP server, so Claude Code, Codex or any MCP client can work in it from outside, in tabs of its own."
      sections={[
        {
          say: (
            <>
              Turn it on. <span>Your agent connects.</span>
            </>
          ),
          body: (
            <>
              <p>
                In Settings › Other apps, turn on “Let other apps’ agents use woven”. Claude Code,
                Codex or any MCP client can then drive woven through its MCP server or command line.
                An app shows up under Connected the first time it connects.
              </p>
              <p>
                Each app has its own level, chosen from the same three a thread has. ✕ removes an
                app and closes its tabs. The app isn’t blocked: it can ask to connect again.{" "}
                <a href="/help">Help</a> has the short version.
              </p>
            </>
          ),
          art: {
            src: "/media/woven/features/other-apps.webp",
            alt: "Other apps in Settings: the agent switch is on, with two connected apps, one set to Work on pages and the other to Look only.",
          },
        },
        {
          say: (
            <>
              A Space and a card each. <span>The same limits as a thread.</span>
            </>
          ),
          body: (
            <p>
              Each connected client gets its own Space and a card in the sidebar, with the same
              tools, access levels and activity list as a thread. A session ends if the client sits
              idle for 10 minutes.
            </p>
          ),
        },
        {
          say: (
            <>
              Sessions, never secrets. <span>Whichever client it is.</span>
            </>
          ),
          body: (
            <p>
              No tool lets an agent run its own JavaScript in a page, and no agent can open pages
              outside http(s). You can turn outside access off in Settings.
            </p>
          ),
        },
      ]}
      asked={["Can my own agent use woven?", "Can a thread see my passwords?", "Is woven free?"]}
    />
  );
}
