"""Build only Cargo-listed package contents in an isolated workspace before release.

Local sibling versions stand in for the unpublished crates. This does not upload
anything or replace the registry packaging checks required during publication.
"""
import os,subprocess,time
from pd_package_stage import ROOT as root,stage
destination=root/'target/package-smoke'/str(time.time_ns())
stage(destination)
# Prove the package files build without reusing native source-workspace archives.
environment=dict(os.environ,CARGO_TARGET_DIR=str(destination/'build-target'),
                 GPUI_PD_HELP_CACHE=str(root/'target/pd-help'),GPUI_PD_HELP_OFFLINE='1')
subprocess.run(['cargo','test','--manifest-path',str(destination/'Cargo.toml'),'--workspace','--offline','--features','gpui-pd/web-assets,pd-runtime/native','--','--test-threads=1'],env=environment,check=True)
subprocess.run(['cargo','test','--manifest-path',str(destination/'Cargo.toml'),'--workspace','--offline','--features','gpui-pd/web-assets,gpui-pd/native-host,pd-runtime/native','--','--test-threads=1'],env=environment,check=True)
print(f'Clean package-content smoke test passed: {destination}')
