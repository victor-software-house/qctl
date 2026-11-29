---
qctl: patch
---

The served `q` task and `examples/mise.toml` install qctl through mise's `packslip:victor-software-house/qctl` backend instead of `github:`, so the install verifies the signed manifest, links the skill and serves completions.
