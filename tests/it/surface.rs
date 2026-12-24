//! Full CLI surface snapshot suite (`--help`, `skill`, and `describe`) for
//! `qctl`.

use ctl_core::fixture::{SurfaceRunner, surface_snapshot_tests};
use qctl::cli::app;

surface_snapshot_tests! {
    app: app(),
    runner: SurfaceRunner::builder()
        .binary(env!("CARGO_BIN_EXE_qctl"))
        .redact_version(env!("CARGO_PKG_VERSION"))
        .build(),
    snapshot_dir: "../snapshots/surface",
}
