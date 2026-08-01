//! Security controls applied at trust boundaries.
//!
//! Every portal response is untrusted input until validated, and security
//! decisions are made here rather than delegated to the model.
//!
//! The host allowlist is subtler than it looks: resource download URLs come
//! from portal metadata and legitimately point at *other* hosts, because the
//! national catalog harvests the sector portals. So the allowlist covers the
//! known family (`catalog.agridata.tn`, `www.openculture.gov.tn`,
//! `data.transport.tn`, `openbaladiati.tn`, …) and refuses everything else —
//! it cannot simply be "the portal we are configured for".
//!
//! `www.agridata.tn` is deliberately excluded: it answers every path with
//! HTTP 200 and an HTML body, so it can never be distinguished from a working
//! API by status code alone.
