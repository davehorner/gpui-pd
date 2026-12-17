GPUI Shell 1.0.0 compatibility patch

Only the quickjs-jit, quickjs-jit-runtime, and quickjs-jit-stdlib version requirements are updated from =0.14.1 to =0.15.1. This keeps the shell and gpui-pd on one QuickJS C engine and prevents duplicate-symbol linker failures. Remove this override when an upstream release supports QuickJS 0.15.1.
