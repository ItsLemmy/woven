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
                In Settings › Other apps, turn on “Let other apps’ agents use woven”. Under Apps
                that connect, Connect adds woven to Claude Code’s or Codex’s own setup, and Another
                app connects any other MCP client. They then drive woven through its MCP server or
                command line.
              </p>
              <p>
                Access, chosen from the same three levels a thread has, is how far they may go.
                Disconnect takes woven out of an app’s setup, and Connect puts it back.{" "}
                <a href="/help">Help</a> has the short version.
              </p>
            </>
          ),
          art: {
            src: "/media/woven/features/other-apps.webp",
            alt: "Other apps in Settings: the agent switch is on, access is Work on pages, and Claude Code and Codex are connected.",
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
