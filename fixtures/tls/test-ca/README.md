# A throwaway CA for `scripts/check-pinned-intermediate.sh`

Made on 2026-12-11 with `openssl`, solely so `tests/conformance/tests/pinned_intermediate.rs`
can show that the script fails on a revoked intermediate. Sectigo's real CRL lists one
serial, which is not the pinned one, so it cannot show that.

| File | What it is |
|---|---|
| `root.pem` | Self-signed P-256 root, SHA-256 `0B930ECDB93279DCAC7E19B88C77F5FED8559210C89150B1B0BCE96575593068` |
| `intermediate-0BADC0DE.pem` | An intermediate it signed, serial `0BADC0DE` |
| `revokes-0BADC0DE.crl` | Its CRL, DER, revoking that intermediate |
| `revokes-nothing.crl` | Its CRL, DER, revoking nothing |

No private key is kept; nothing here can sign anything again. None of it is trusted
anywhere.
