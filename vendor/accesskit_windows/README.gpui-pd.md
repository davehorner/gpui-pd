# Temporary Windows accessibility shutdown fix

Based on crates.io accesskit_windows 0.35.3, MIT OR Apache-2.0.

A UI Automation client can retain a provider or race a query with HWND destruction.
ClientToScreen then fails; upstream unwraps and aborts inside a COM callback.
The patch propagates UIA_E_ELEMENTNOTAVAILABLE through geometry, hit testing,
and text-range geometry instead. No accessibility is disabled. No GPUI node-ID
patch is reintroduced.

Remove this workspace override when an upstream release includes the fix.
Cargo patches do not propagate from published library dependencies: downstream
application workspaces need this override until the upstream dependency is fixed.

Regression: cargo test --manifest-path vendor/accesskit_windows/Cargo.toml closed_window
