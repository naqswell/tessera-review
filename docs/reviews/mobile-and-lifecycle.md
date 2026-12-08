# Mobile and lifecycle review — 2026-12-08

## Product decision

The user clarified that reviews should open when changes are ready; a permanent window is not required. Native Inbox in Rex is an optional overview. Manual Reload is not part of either intended workflow. This introduces no Tessera UI, queue, service or agent runtime.

The user also requested an iPhone choice between Rex and an external browser. The existing iOS browser-sheet external-opening control is visible. Inspected Rex CLI/client action metadata exposes only a URL, without a force-external parameter. The documented choice therefore uses native controls and independent HTTPS for external ordinary review; it is not a new remembered automatic preference or a claim that external Inbox access already fits the ACL.

## Observed results

| Check | Result and boundary |
| --- | --- |
| Real iPhone Safari feedback to OpenCode | Passed: global comment, native annotated result, source changed from after to reviewed, one native session, unchanged HEAD and index |
| Real iPhone Safari feedback to Codex | Passed with the same checks in a separate disposable task/session |
| Optional Inbox in real iPhone Rex | Opened through native localhost forwarding; no Serve mapping or ACL changes |
| Third Inbox revision on that iPhone | User screenshot showed the new list preview; opening the discussion confirmed Revision three without refreshing |
| Live UI updates in headless Chromium | Two distinct retained snapshots in one thread, unchanged browser document in desktop and mobile-emulated contexts |
| Ordinary review across isolated Rex restart | Did not survive; terminal/layout restored to a shell, review listener gone, launch count remained one |
| Background Inbox across isolated Rex restart | Same native server-session nonce remained live while Rex was stopped and after it restarted |

The phone comments were global, not line annotations. Original reviewer language was retained in native feedback. Both mobile provider fixtures explicitly selected the English review-fix preset in private test data; unmodified native prompts are not asserted to perform immediate corrections. Tests did not create task commits or stage the requested fixes; baseline commits were created only while preparing disposable Git fixtures.

Closing Safari and reopening the still-waiting review was observed. The user clarified that no comment had been created before the first close. This is not draft-recovery evidence, and the requested VPN-disconnect/draft experiment was not completed. No controlled in-flight Rex client disconnect was performed. The shared working Rex server and its sessions were never restarted.

## Separate manual self-review

This is a local self-review of the added test helpers, data/identity boundaries, process cleanup and claims; not an independent agent audit.

- Ordinary review publication used only a currently free, already permitted port after inspecting live rules and existing Serve configuration. All publication was temporary and native. Existing listeners/mappings were not replaced and no broad ACL grant was added. The host's system MagicDNS lookup was unavailable during an initial readiness attempt; the real phone's native URL subsequently worked. A host DNS probe is not proof of phone reachability or a reason to change global DNS.
- Real phone feedback was never synthesized by the test driver. The test waited for the user's Send, checked the native result/session marker, source contents, commit and index, and compared the final Serve configuration to its baseline. Both native publications were removed on completion. The source retains explicit mobile versus synthetic-approval branches to prevent accidental cross-mode Send.
- `rex_restart.py` uses its own Unix socket, state directory, empty config and foreground child server, with tsnet disabled. Every control command targets that endpoint with autostart disabled. Native Inbox uses separate test data and first-run connection/note changes disabled. No system daemon or actual working-server restart is involved. The negative ordinary-review result is an observed limitation, not a transparent-recovery success.
- Initial restart-helper parsing assumed every CLI command printed JSON; server stop prints text. Corrected the helper's parsing without retrying any real task operation. Fresh Inbox setup also required its explicit native open operation; background start alone did not turn it on. All of this affected only disposable test instances.
- The native shell call refuses spoofed agent_session JSON fields. The preview test now uses its documented caller identity, an explicit reply anchor, and no native model/harness launch. It does not manufacture an assigned session.
- Initial browser-navigation counts included startup navigation. The final update check records its baseline only after the first card is rendered, then verifies both an unchanged document token and unchanged navigation count after publication. Screenshots and retained snapshot hashes support the result. The real phone initially showed the Inbox list, not the discussion; its preview already displayed the third update, and the user confirmed the card after normal navigation. No forced reload or new preview publication was used to mask a missing update.
- No conclusions about immutable Git protection, exactly-once processing, stopped-session delivery or native Inbox restart recovery were added. The deferred Codex regression remains unchanged.
- Cleanup of the disposable Rex probe is nested so failure to stop its private Inbox still triggers cleanup of the private server and recording of evidence. Its shared-server endpoint is never substituted as a fallback. Mobile and synthetic-approval branches are explicitly separated, and final session/acknowledgment parsing remains native-event based.

## Current scope

Production changes remain limited to the previously installed Rex browser alias/environment block, documentation, and optional native configuration choices. The new code is opt-in acceptance tooling. Native integration defaults, credentials and unrelated user configuration were preserved. Phone public-preview data, provider rollouts and screenshots remain outside the repository.

Remaining independent checks include real phone line-selection UX, actual draft recovery after network loss, suspended-app behavior, resuming a stopped foreground agent, and stable standalone Safari Inbox publication under the host ACL. The current Rex mobile route avoids requiring that publication change.

Final verification passed the active crate's formatting, clippy with warnings denied and three regular tests; four Python installation tests; Python/Node syntax checks; local documentation link checks; and a final isolated background-Inbox restart probe. Both actual mobile Send-to-fix results retained one native session and unchanged task commit/index. The manual test Inbox and its owned forward/listeners were stopped; native Serve status returned to its empty baseline. The working Rex server retained its original PID/instance and three sessions. The installed browser alias/environment block remains available.
