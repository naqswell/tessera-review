# Review workflow

Manual launch is independent of an agent: use [pln from the desired worktree](manual-review.md). Manual feedback returns to its terminal unless a supported native integration already establishes the recipient.

## Open when a change is ready

This is the default workflow. A permanently open review window is not required.

1. Work on one task in its own worktree and selected native agent session.
2. When a change is ready for review, have that agent use its supported Plannotator integration. The native Rex browser handler opens the page on the client displaying the terminal.
3. Read the shown revision, add comments, and press Send Feedback. The waiting native caller receives the result without copying prompts between applications.
4. The agent assesses the findings, applies justified fixes when authorized, runs relevant checks, and reports outcomes. For ordinary reviews, select the optional review-fix preset if immediate assessment/fixes are wanted instead of upstream's discussion-first prompts.
5. Review subsequent changes through the next native review the agent presents. A tab reload is not a workflow step; the earlier displayed revision does not silently become a different diff.

This module does not implement a file watcher or its own review/session controller. The selected harness and native integration own when a review is requested and opened. Existing browser preferences remain effective. An independently opened diff does not establish an agent recipient; use an explicitly associated native session.

On iPhone, ordinary review over native Tailscale publication was tested with an approved free host port and a waiting agent. Both Codex and OpenCode received real global comments, edited the disposable source and acknowledged the result in the same session. These tests used the optional fix preset, not unmodified discussion-first prompts. They do not establish automatic delivery of every subsequent URL to an arbitrary device.

## Optional Inbox window in Rex

Use Inbox when you want a persistent overview and review history. From the Rex terminal displayed on the intended client, invoke the native command:

```sh
plannotator inbox
```

Use the selected local executable path if it is not on PATH. Complete only the chosen native integrations as described in [native setup](native-setup.md); inspect first-run setup rather than allowing unrelated global hooks or instruction changes. The module does not install a new service or custom dashboard for this option.

Keep that browser window open if useful, or reopen it when needed. New revisions/messages appear in their existing native discussion. The Inbox list previews the latest update; open the discussion to see its review cards, scrolling if necessary. Opening a discussion or selecting a new review is navigation, not a page refresh. An already open revision remains the revision being inspected.

This route was verified on a real iPhone Rex client: native localhost forwarding opened Inbox and a third revision appeared without Reload. No Tailscale Serve mapping or ACL change was needed. The independent test publication had no assigned agent and did not exercise feedback delivery; the native provider tests establish delivery separately.

## Lifecycle

| Event | Observed behavior |
| --- | --- |
| Close a Safari tab during ordinary review | The waiting review remained available; this is not the Close review decision |
| Close an Inbox review | No reply or new agent turn was produced in the browser/provider tests |
| Send ordinary review feedback | That waiting native CLI invocation received the result |
| Restart an isolated Rex server during ordinary review | Layout/tab restored, the foreground review stopped; it was not automatically rerun |
| Restart an isolated Rex server after native Inbox started in the background | The same Inbox server session remained available |
| Publish another Inbox revision | Same discussion updated in the existing browser document; real iPhone verification required no Reload |

Rex restoring a tab is not proof that its previous agent/process resumed. Native Inbox UI surviving a Rex restart does not prove delivery to a stopped foreground agent. The known native Codex delivery gap after an Inbox restart remains deferred; no Tessera replay queue or recovery sweep is installed.

## Phone transport

The iPhone workflow allows choosing **inside Rex** or **an external browser**. Prefer the existing native controls rather than a new Tessera browser chooser.

| Choice | Route and current support |
| --- | --- |
| Inside Rex | Native localhost forwarding over the existing Rex connection; ordinary review and optional Inbox are supported by the tested components |
| External browser | A directly reachable HTTPS review URL, as in the real Safari tests; ordinary review uses native --tailscale publication on an approved free port |

The iPhone Rex browser sheet includes the system external-browser button (the compass/Safari icon). The inspected Rex 1.0.1 CLI/client action accepts a URL but exposes no force-external or always-external parameter. Therefore the available native choice is opening the reachable HTTPS URL externally from that sheet. This module does not provide a remembered automatic external-browser preference. A loopback URL forwarded by Rex is not certified as independent of Rex when opened in an external app.

Direct external-browser Inbox publication under the current ACL is not yet supported by this setup; the verified optional Inbox route stays inside Rex. Do not present one universal automatic toggle as implemented for both surfaces.

For a client viewing the task through Rex, prefer its native browser/localhost-forwarding route. The iPhone client uses the existing Rex connection; an arbitrary local review port does not need to be opened in the host's tailnet ACL. Keep machine addresses and transport choices outside shared logic.

For an independent Safari window, use supported native publication and an approved available port. Ordinary review honors PLANNOTATOR_PORT and --tailscale. Inbox's pinned release instead publishes its own dynamically selected/sticky window port; do not assume the ordinary review port setting applies to it. In the tested environment that did not fit the narrow existing Safari ACL, so Inbox was tested through Rex. Do not replace native guarded Inbox publication with an unrestricted raw proxy of its complete local API.

See [live acceptance](live-acceptance.md) and the [mobile/lifecycle review](reviews/mobile-and-lifecycle.md) for evidence and remaining limits. Draft recovery after a network interruption and foreground-agent resumption across Rex restart are not certified by these checks.

## Independent manual comments

For comments you write before choosing an agent, use [native Inbox manual feedback](manual-feedback.md): Reviews → On this computer → local diff → Send to an agent → verify To → Start review. The Codex and OpenCode same-session correction checks passed through the actual native browser controls. This person-authored workflow does not need an agent to publish the first review and does not infer a recipient from the terminal. It remains distinct from a standalone editor patch, whose output returns to Neovim.
