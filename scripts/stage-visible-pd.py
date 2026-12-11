"""Give the vendored Visible Dave checkout a self-contained Pd dependency snapshot."""
from pd_package_stage import ROOT,stage
destination=ROOT/'vendor/1-visible-dave/vendor/pd'
stage(destination)
print(f'Staged self-contained Pd crates: {destination}')
