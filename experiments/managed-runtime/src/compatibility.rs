//! Tested adapter pins. Matching these strings alone does not certify a workflow.
#[derive(Clone, Copy)]
pub struct Pin {
    pub release: &'static str,
    pub cli: &'static str,
}

pub const PLANNOTATOR: Pin = Pin {
    release: "0.29.25",
    cli: "plannotator 0.29.25",
};
pub const CODEX: Pin = Pin {
    release: "0.174.0",
    cli: "codex-cli 0.174.0",
};
pub const OPENCODE: Pin = Pin {
    release: "2.4.6",
    cli: "opencode v2.4.6",
};
