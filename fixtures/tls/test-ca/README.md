# A throwaway CA for `scripts/check-pinned-intermediate.sh`

![The throwaway certificates of one test. The root signs an intermediate with the serial 0BADC0DE. One revocation list names that serial, and the check must fail. The other names nothing, and the check must pass. A third certificate, valid for one day from 11 December 2026, is the failing case of the expiry check.](../../../docs/assets/diagrams/test-certificates.svg)

This directory holds a certificate authority made on 2026-12-11 with `openssl`, solely so that
`tests/conformance/tests/pinned_intermediate.rs` can show that the script fails on a revoked
intermediate. Sectigo's real CRL lists one serial, which is not the pinned one, so the real CRL
cannot show that.

| File | What it is |
|---|---|
| `root.pem` | Self-signed P-256 root, SHA-256 `0B930ECDB93279DCAC7E19B88C77F5FED8559210C89150B1B0BCE96575593068` |
| `intermediate-0BADC0DE.pem` | An intermediate it signed, serial `0BADC0DE` |
| `revokes-0BADC0DE.crl` | Its CRL, DER, revoking that intermediate |
| `revokes-nothing.crl` | Its CRL, DER, revoking nothing |
| `expires-soon-0E5D1E.pem` | Self-signed, serial `0E5D1E`, valid for one day from 2026-12-11, so it is "within 180 days of expiry" for good: the expiry check's failing case |

No private key is kept, so nothing here can sign anything again. None of it is trusted
anywhere.
