---
qctl: patch
---

Releases carry five tarballs, a glibc and a musl build for Linux x64 and arm64 (`qctl_<version>_linux_x64_musl.tar.gz` and `qctl_<version>_linux_arm64_musl.tar.gz` are the musl ones) beside macOS arm64, and a signed `packslip.sigstore.json`, so `mise use packslip:victor-software-house/qctl` installs, locks and completes qctl and links its skill. `completion` also takes `powershell` (alias `pwsh`) and `elvish`.
