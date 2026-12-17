AccessKit 0.34.0 stale-window compatibility patch

Ports the existing ../accesskit_windows (0.35.3) stale-HWND fix and regression test to the AccessKit version used by GPUI 1.0.0. Native accessibility providers return UIA_E_ELEMENTNOTAVAILABLE when ClientToScreen fails instead of panicking across COM.
