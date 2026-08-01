//! Protocol glue shared by every server in the family.
//!
//! Domain logic must not depend on [`rmcp`] directly — it goes through this
//! crate — so the SDK stays replaceable.
//!
//! Two rules from the 2026-07-28 specification shape this crate:
//!
//! - **Stateless core.** No hidden per-connection business state. Where a
//!   workflow needs continuity, mint an explicit handle with a documented
//!   expiry and require it back on the next call.
//! - **Deterministic catalogs.** `tools/list` must return the same order every
//!   time, so client-side caches and prompt caches stay stable.
