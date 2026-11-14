# Historical Security Record: Compromised Ed25519 Release Signing Key

## Key Details

**Official upstream public key (compromised private half):** `MU4oiIQcCxkZvbwSjjXs7SySCuM6ywRQ3nGaJYZG0gw=`
**Algorithm:** Ed25519 (RFC 8032), base64-encoded PKCS#8 v1
**Status:** The private key is PERMANENTLY COMPROMISED. The public key remains in the trust store because
the official Horizon project still signs its Nightlies and releases with it.

## Compromise Description

The old private key was exposed in plaintext in a prior assistant report. The full private key material appeared verbatim in the conversation transcript. It is no longer secret and must be treated as permanently compromised.

## Action Taken

- Horizon Offline's own launcher builds are signed with the new key
  `fF8+wQ4GR0oqixQ3MNrdQVS9kmrArVECv37T6qdkUC0=`, which is trusted.
- The official upstream key `MU4oiIQcCxkZvbwSjjXs7SySCuM6ywRQ3nGaJYZG0gw=` is also trusted. It has to be:
  the official Nightlies and releases are still signed with it, and without it the launcher cannot
  verify or install official updates.
- Any release verified with the official key is only as trustworthy as that compromised key. Treat
  official Nightly signatures as an integrity check against accidental corruption, not against an
  attacker who holds the exposed private key.
- Horizon Offline never lets an upstream launcher replace this build: only our own
  `launcher@<version>-offline` releases are eligible for self-update.

## Historical Note Only

This document records the compromise; it does not authorize any installation or rollback
using the old private key, which is not held by this project.

**New key public fingerprint (SHA-256 of raw 32-byte Ed25519 public key):**
`d42bec6a41615a39e7043b2cbbb483b81a81f157335e086c53d859b0ed01fd97`
