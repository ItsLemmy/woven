import { createFileRoute } from "@tanstack/react-router";
import { FeaturePage } from "../components/feature-page";
import { pageHead } from "../seo";

export const Route = createFileRoute("/spaces")({
  head: () =>
    pageHead({
      path: "/spaces",
      title: "Spaces · woven",
      description:
        "Spaces keep everything you have open in woven: a name, a colour, pinned tabs and Today tabs that archive themselves, over a profile that holds your logins.",
    }),
  component: Spaces,
});

function Spaces() {
  return (
    <FeaturePage
      label="Spaces"
      title="Everything you have open, in Spaces."
      lede="A Space is a set of tabs with a name and a colour. Switch between them with a shortcut, a swipe or a click."
      sections={[
        {
          say: (
            <>
              A name, a colour, <span>your tabs.</span>
            </>
          ),
          body: (
            <>
              <p>
                A Space holds pinned tabs and Today tabs, and the window takes its colour. ⌘D pins
                or unpins a tab. You can give a Space an emoji or an icon instead of a dot.
              </p>
              <p>
                Switch with ⌃1–⌃9, ⌥⌘←/→, a two-finger swipe on the sidebar or a click on a Space’s
                dot.
              </p>
            </>
          ),
          art: {
            src: "/media/woven/features/spaces.webp",
            alt: "Three Spaces side by side, Home, Work and Reading, each in its own colour with its own pinned and Today tabs.",
          },
        },
        {
          say: (
            <>
              Today tabs tidy themselves. <span>History keeps them.</span>
            </>
          ),
          body: (
            <p>
              A Today tab you haven’t looked at for 12 hours goes to History in the Library, so the
              sidebar stays short. Reopen there puts a page back among Today’s tabs. In Settings ›
              Tabs & Spaces, choose 12 hours, 24 hours, 7 days, 30 days or never. Threads archive on
              the same setting.
            </p>
          ),
          art: {
            src: "/media/woven/features/archive.webp",
            alt: "Tabs & Spaces in Settings: archive Today tabs after 12 hours, 24 hours, 7 days, 30 days or never.",
          },
        },
        {
          say: (
            <>
              Logins belong to the profile. <span>Tabs belong to the Space.</span>
            </>
          ),
          body: (
            <p>
              A profile holds your cookies, history, logins and extensions. Several Spaces can share
              one profile and everything in it.
            </p>
          ),
          art: {
            src: "/media/woven/features/profile.webp",
            alt: "Profiles in Settings: Personal, with three Spaces, and Work, each with Rename, and New Profile under them.",
          },
        },
      ]}
      asked={[
        "What is woven?",
        "Can I move my tabs and bookmarks to woven?",
        "Does woven sync between computers?",
      ]}
    />
  );
}
