# Editor composition and publication review — 2026-12-08

Tessera Neovim is an independent module; it selects none, Difit or Plannotator. Tessera Review provides pln and native installation without becoming an editor dependency for users choosing Difit or none. Repositories use the Tessera prefix and document their own installation/removal, dependencies, contributions, license and evidence limits.

The editor's Plannotator adapter uses supported review --patch-file -, preserving the selected comparison without a branch-name assumption. Standalone feedback returns to the editor. The native Inbox can open an existing agent-published review, but new editor publication to a validated agent remains unfinished.

Inspected upstream v0.29.25 source at c16318b62137991d324a4e0e6f04c71ff068ed25: ordinary thread replies can pass over sessionless script posts, but ReviewPane sends a verdict to the code-review message itself. Therefore a sessionless new review in an existing agent thread is not sufficient evidence of delivery to that thread's agent. Do not impersonate the publisher through --session or infer identity from a worktree. This is source inspection, not a new live agent-delivery test. See the [tagged upstream review component](https://github.com/backnotprop/plannotator/blob/v0.29.25/packages/inbox/components/ReviewPane.tsx).

The public tree contains source, tests and documentation, including explicitly excluded experimental research. Build directories, native history, credentials, generated data and binaries remain ignored. A separate manual publication review checked file inventory, local links, private-path/network/credential patterns and module claims. This is not a comprehensive security audit.

Root Rust formatting, clippy with warnings denied and locked tests passed; four Python Rex installer tests passed. Native editor capture and simulated UI checks are recorded by Tessera Neovim. No new harness restart or mobile-delivery guarantee is claimed by this composition milestone.
