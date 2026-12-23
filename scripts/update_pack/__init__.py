"""Update-pack tooling: signing, pack assembly, verification, local source.

UPD-001 (docs/48_动态更新与运行时热更新方案.md) defines the contract this
package implements:

  * one release == one directory (`rt-<id>/`) containing manifest + pack;
  * every artifact byte is signed with Ed25519 over the *raw file bytes*;
  * the index lists absolute URLs and is itself signed;
  * the client verifies index -> manifest -> pack -> per-file hashes.

Nothing here is shipped to users: it is the build-side and dev-side half of the
scheme. The shell-side verifier lands in Rust (see UPD-001 §12 P2).
"""
