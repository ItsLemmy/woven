# Contributing

woven is in beta on macOS, Windows and Linux, with one maintainer and limited review capacity. A
pull request obliges no one to review or merge it: we may close or defer it, ask for a smaller one
or build the idea another way later. Meeting this guide makes a PR eligible for review, not certain
of a merge, drafts included.

Focused bug fixes, reliability and performance work are likeliest to land. Unagreed features,
rewrites and unrelated cleanup are not.

## Where things go

| What | Where |
|---|---|
| A bug in woven | An issue, with the **Bug report** form |
| A site that works in Chrome but not in woven | The **Site doesn't work** form |
| A crash or a hang | The **Crash or hang** form, with the crash report or a `sample` |
| An agent or the MCP server misbehaving | The **Agents and MCP** form |
| An idea | The **Feature request** form, after reading [docs/decisions.md](docs/decisions.md) and [docs/ux-principles.md](docs/ux-principles.md) |
| A security vulnerability in woven | [Private vulnerability reporting](https://github.com/MartinPTielemans/woven/security/advisories/new), never an issue. See [SECURITY.md](.github/SECURITY.md) |
| A bug that happens in Chrome too | [Chromium's tracker](https://issues.chromium.org) |

Reproduce on public pages. Never put private URLs, cookies, account data or what a logged-in page
shows in an issue, PR or attachment.

A coding agent can investigate a problem on your machine and draft the issue for you: ask it to
follow [.github/triage/PLAYBOOK.md](.github/triage/PLAYBOOK.md). It files with `via-triage`, showing
you the issue first.

## Vouching

[.github/VOUCHED.td](.github/VOUCHED.td) lists the people woven trusts, using
[vouch](https://github.com/mitchellh/vouch). On a fork's PR, a check labels its author
`vouch:trusted` (listed, or a collaborator with write access), `vouch:unvouched` or
`vouch:denounced`; on any PR, commenting `/recheck-vouch` re-runs it.

The label is context for triage, not a gate: every PR is triaged alike. A denounced author's PRs
and issues are closed without review.

Maintainers vouch in a commit to `main` once you've shown care in issues or a landed PR; you can't
vouch for yourself. Denouncing works the same way, with a reason, for spam or bad faith.

## Before you start

Agree on the problem and scope first:

- **Features and behavior changes** need a maintainer's approval of direction and scope in an issue
  first. Link the approval in your PR. Calling a behavior change a bug fix doesn't exempt it.
- **Substantial bug fixes** link a triaged issue establishing the failure and intended behavior.
- **Very small, focused fixes for obvious bugs** need no prior issue; say why yours qualifies.

Settled architecture decisions in [docs/decisions.md](docs/decisions.md) reopen only with the
evidence their entry names. Off the table: Electron as the product, WebKit or Gecko as the desktop
engine, closed source, paid features, ads and license checks.

## One problem per PR

Split PRs that solve independent problems, even when each fix is useful. Count underlying problems,
not linked issues. Include the engine, core, UI, platform, test and doc changes one problem needs.
Use `closes #N` only for the issue the PR actually fixes. Maintainers may batch related fixes.

## Evidence

Say how you established the problem, how you checked the change and what you saw. Name the checks
you ran and what you couldn't check. "It builds" is not enough. [AGENTS.md](AGENTS.md) says how to
verify each part.

- **Every surface.** Walk "Hit every surface" in AGENTS.md and say which entries applied.
- **UI.** Upload before/after window captures (`tools/window-screenshot.sh`) and a short recording
  (`tools/window-record.sh`) when motion or timing matters; never commit PR-only assets.
- **Hot paths.** Tab switch, new tab, command bar and launch changes need before/after numbers
  against [docs/roadmap.md](docs/roadmap.md).

We judge the problem, scope and evidence, not writing style or whether an agent helped.

## Triage and decisions

Triage checks that the problem is established, required approval is present, scope is one problem
and evidence is enough. Passing triage isn't approval of correctness, security or merge.

New issues get `needs-triage`, replaced by one status, never two: `ready`, `needs-repro` (needs a
reliable reproduction), `needs-mac-repro` (macOS-only repro or verification), `needs-decision` or
`needs-more-info` (closes after 7 quiet days). Don't leave `ready` on a `duplicate` or
`needs-decision` item.

`needs-decision` marks an issue or outside PR blocked on a maintainer call. Whoever adds it states
the **question**, 2–3 **options** and a **recommendation** first. Product and scope decisions are
recorded in place by rewriting the issue body (or in the PR comment) in the same turn, removing
`needs-decision` and setting the next state (`ready`, `superseded` or closed). Architecture
decisions go in [docs/decisions.md](docs/decisions.md). Closing or superseding an item always
removes `needs-decision`.

PRs growing [AGENTS.md](AGENTS.md) and its linked docs fail the agent context check unless a
maintainer adds `agent-context-increase`. CI runs only the jobs a change touches
(`.github/scripts/ci-changes.cjs`). A PR closed for these rules is told which rule, with evidence
and a link here.

## Sign-off

Every commit needs a `Signed-off-by:` line certifying the
[Developer Certificate of Origin](https://developercertificate.org/):

```sh
git commit -s
```

Authorship is human: you sign off and answer for the change, however it was written. Leave out
`Co-Authored-By` trailers for AI tools and "Generated with" lines.

## Code from other projects

`site/` is MIT, the rest GPL-3.0-or-later, so GPL-3.0-compatible code can come in: Chromium and
ungoogled-chromium (BSD-3-Clause), Helium (GPL-3.0), Ardia (Apache-2.0 / GPL-3.0), GPUI
(Apache-2.0), Lucide's icons (ISC, some MIT), T3 Code (MIT).

When copying or adapting a patch or file:

- Keep its original copyright and license header.
- Name the source and upstream commit in the patch header or commit message.
- Add it to `NOTICE` if its license asks for attribution.

Don't bring in assets from other browsers: icons, fonts, sounds, images or names.

## Performance

Speed is the product. A change that regresses a hot path's benchmark in `docs/roadmap.md` needs a
stated reason.

## Portability

No Swift, Objective-C or Metal outside `platform/mac/` and `mobile/ios`. Core code must compile on
Linux.
