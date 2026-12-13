# Complete native Help audition audit

All 982 original help patches were tested in isolated native processes: three seconds of paced stereo rendering at 48 kHz, DSP enabled and output audition gain 0.55. No automatic control clicks. Upstream help and companions were not edited.

Pass means the scoped load/audio/console check succeeded; it does not certify all interactions, hardware, Android or WASM. No sound observed is an initial-run observation, not a claim that a patch cannot make sound.

| Library | Tested | Pass | Fail | Sound on load | No sound in automatic run |
| --- | ---: | ---: | ---: | ---: | ---: |
| Vanilla | 146 | 145 | 1 | 15 | 131 |
| ELSE | 643 | 380 | 263 | 175 | 468 |
| Cyclone | 193 | 104 | 89 | 29 | 164 |

982 WAV recordings and 982 full console/result JSON files were verified on disk in `target/help-auditions`. Counts include repeated console messages. Total captured console errors: 1742.

Metadata in `patches/help-metadata.json` contains every result. Known positive sound after manual interaction is preserved separately in `sound_tests`, even when the automatic baseline is silent. The catalog filters use that combined evidence; the table above reports only this automatic run.

## Most frequent missing classes

| Class | Affected help patches |
| --- | ---: |
| `else/circle` | 6 |
| `else/slider2d` | 6 |
| `else/vco.m~` | 5 |
| `else/osc.parse` | 5 |
| `else/osc.route` | 5 |
| `else/osc.send` | 5 |
| `cyclone/coll` | 4 |
| `cyclone/table` | 4 |
| `else/multi.vsl` | 4 |
| `else/osc.receive` | 4 |
| `cyclone/seq` | 3 |
| `else/dur2beat` | 3 |
| `else/highshelf~` | 3 |
| `else/lowshelf~` | 3 |
| `else/eq~` | 3 |
| `else/imp2~` | 3 |
| `else/bl.imp~` | 3 |
| `else/bl.imp2~` | 3 |
| `else/bl.saw2~` | 3 |
| `else/bl.square~` | 3 |
| `else/drunkard` | 3 |
| `else/drunkard~` | 3 |
| `else/mag` | 3 |
| `else/chorus~` | 3 |
| `else/flanger~` | 3 |
| `else/rec.file~` | 3 |
| `else/coeff2pz` | 3 |
| `else/hex2dec` | 3 |
| `else/dec2hex` | 3 |
| `else/remove` | 3 |
| `else/fbdelay2~` | 3 |
| `else/glide2` | 3 |
| `else/glide` | 3 |
| `else/grain.synth~` | 3 |
| `else/grain.sampler~` | 3 |

## Failed auditions

These are captured failures, including optional or currently unavailable objects. Open a result JSON to inspect every console line and the matching WAV.

| Library | Help ID | Missing classes | First diagnostics |
| --- | --- | --- | --- |
| Cyclone | `cyclone-help-anal-help.pd` | cyclone/anal, cyclone/prob | error: ... couldn't create; error: #C: no such object  |
| Cyclone | `cyclone-help-append-help.pd` | cyclone/append | error: ... couldn't create |
| Cyclone | `cyclone-help-bangbang-help.pd` | cyclone/bangbang | error: ... couldn't create |
| Cyclone | `cyclone-help-bondo-help.pd` | bondo | error: ... couldn't create |
| Cyclone | `cyclone-help-buddy-help.pd` | cyclone/buddy | error: ... couldn't create |
| Cyclone | `cyclone-help-buffer~-help.pd` | cyclone/record~ | error: ... couldn't create |
| Cyclone | `cyclone-help-capture-help.pd` | capture, cyclone/capture, cyclone/capture~ | error: ... couldn't create |
| Cyclone | `cyclone-help-capture~-help.pd` | cyclone/capture, cyclone/capture~ | error: ... couldn't create |
| Cyclone | `cyclone-help-change~-help.pd` | cyclone/change~ | error: ... couldn't create |
| Cyclone | `cyclone-help-clip-help.pd` | cyclone/clip | error: ... couldn't create |
| Cyclone | `cyclone-help-coll-help.pd` | cyclone/coll | error: ... couldn't create; error: #C: no such object  |
| Cyclone | `cyclone-help-comment-help.pd` | cyclone/comment | error: ... couldn't create |
| Cyclone | `cyclone-help-cross~-help.pd` | cyclone/cross~ | error: ... couldn't create |
| Cyclone | `cyclone-help-curve~-help.pd` | cyclone/curve~ | error: ... couldn't create |
| Cyclone | `cyclone-help-cycle~-help.pd` | cycle~ | error: ... couldn't create |
| Cyclone | `cyclone-help-decide-help.pd` | cyclone/decide | error: ... couldn't create |
| Cyclone | `cyclone-help-decode-help.pd` | cyclone/decode | error: ... couldn't create |
| Cyclone | `cyclone-help-degrade~-help.pd` | cyclone/degrade~ | error: ... couldn't create |
| Cyclone | `cyclone-help-downsamp~-help.pd` | cyclone/downsamp~ | error: ... couldn't create |
| Cyclone | `cyclone-help-drunk-help.pd` | cyclone/drunk | error: ... couldn't create |
| Cyclone | `cyclone-help-edge~-help.pd` | cyclone/edge~ | error: ... couldn't create |
| Cyclone | `cyclone-help-equals~-help.pd` | cyclone/equals~ | error: ... couldn't create; error: [cyclone/==~] is deprecated, consider using vanilla's [==~] instead |
| Cyclone | `cyclone-help-flush-help.pd` | cyclone/flush | error: ... couldn't create |
| Cyclone | `cyclone-help-forward-help.pd` | cyclone/forward, forward | error: ... couldn't create |
| Cyclone | `cyclone-help-funbuff-help.pd` | cyclone/coll, cyclone/funbuff, cyclone/table | error: ... couldn't create; error: #C: no such object  |
| Cyclone | `cyclone-help-funnel-help.pd` | cyclone/coll, cyclone/listfunnel | error: ... couldn't create; error: #C: no such object  |
| Cyclone | `cyclone-help-grab-help.pd` | cyclone/grab, cyclone/table | error: ... couldn't create; error: #C: no such object  |
| Cyclone | `cyclone-help-greaterthaneq~-help.pd` | cyclone/greaterthaneq~ | error: ... couldn't create; error: [cyclone/>=~] is deprecated, consider using vanilla's [>=~] instead |
| Cyclone | `cyclone-help-greaterthan~-help.pd` | cyclone/greaterthan~ | error: ... couldn't create; error: [cyclone/>~] is deprecated, consider using vanilla's [>~] instead |
| Cyclone | `cyclone-help-histo-help.pd` | cyclone/histo, cyclone/table | error: ... couldn't create; error: #C: no such object  |
| Cyclone | `cyclone-help-iter-help.pd` | cyclone/iter | error: ... couldn't create |
| Cyclone | `cyclone-help-kink~-help.pd` | cyclone/kink~ | error: ... couldn't create |
| Cyclone | `cyclone-help-lessthaneq~-help.pd` | cyclone/lessthaneq~ | error: ... couldn't create; error: [cyclone/<=~] is deprecated, consider using vanilla's [<=~] instead |
| Cyclone | `cyclone-help-lessthan~-help.pd` | cyclone/lessthan~ | error: ... couldn't create; error: [cyclone/<~] is deprecated, consider using vanilla's [<~] instead |
| Cyclone | `cyclone-help-linedrive-help.pd` | cyclone/linedrive | error: ... couldn't create |
| Cyclone | `cyclone-help-line~-help.pd` | cyclone/curve~ | error: ... couldn't create |
| Cyclone | `cyclone-help-listfunnel-help.pd` | cyclone/coll, cyclone/listfunnel, funnel | error: ... couldn't create; error: #C: no such object  |
| Cyclone | `cyclone-help-match-help.pd` | cyclone/match | error: ... couldn't create |
| Cyclone | `cyclone-help-matrix~-help.pd` | cyclone/matrix~ | error: ... couldn't create |
| Cyclone | `cyclone-help-midiformat-help.pd` | cyclone/seq, cyclone/xnoteout | error: ... couldn't create |
| Cyclone | `cyclone-help-midiparse-help.pd` | cyclone/seq | error: ... couldn't create |
| Cyclone | `cyclone-help-minmax~-help.pd` | cyclone/minmax~ | error: ... couldn't create |
| Cyclone | `cyclone-help-modulo~-help.pd` | cyclone/modulo~ | error: ... couldn't create |
| Cyclone | `cyclone-help-mousefilter-help.pd` | cyclone/mousefilter | error: ... couldn't create |
| Cyclone | `cyclone-help-mousestate-help.pd` | cyclone/mousestate | error: ... couldn't create |
| Cyclone | `cyclone-help-mstosamps~-help.pd` | mstosamps~ | error: ... couldn't create |
| Cyclone | `cyclone-help-mtr-help.pd` | cyclone/mtr | error: ... couldn't create; error: #C: no such object  |
| Cyclone | `cyclone-help-next-help.pd` | cyclone/next | error: ... couldn't create |
| Cyclone | `cyclone-help-notequals~-help.pd` | cyclone/notequals~ | error: ... couldn't create; error: [cyclone/!=~] is deprecated, consider using vanilla's [!=~] instead |
| Cyclone | `cyclone-help-offer-help.pd` | cyclone/offer | error: ... couldn't create |
| Cyclone | `cyclone-help-overdrive~-help.pd` | cyclone/overdrive~ | error: ... couldn't create |
| Cyclone | `cyclone-help-past-help.pd` | cyclone/past | error: ... couldn't create |
| Cyclone | `cyclone-help-phaseshift~-help.pd` | cyclone/phaseshift~ | error: ... couldn't create |
| Cyclone | `cyclone-help-pink~-help.pd` | cyclone/pink~ | error: ... couldn't create |
| Cyclone | `cyclone-help-plusequals~-help.pd` | cyclone/plusequals~ | error: ... couldn't create |
| Cyclone | `cyclone-help-pow~-help.pd` | Pow~, cyclone/Pow~, cyclone/pow~ | error: ... couldn't create |
| Cyclone | `cyclone-help-prob-help.pd` | cyclone/anal, cyclone/prob | error: ... couldn't create; error: #C: no such object  |
| Cyclone | `cyclone-help-pv-help.pd` | cyclone/pv | error: ... couldn't create |
| Cyclone | `cyclone-help-rdiv~-help.pd` | cyclone/rdiv~ | error: ... couldn't create |
| Cyclone | `cyclone-help-record~-help.pd` | cyclone/record~ | error: ... couldn't create |
| Cyclone | `cyclone-help-rminus-help.pd` | cyclone/rminus | error: ... couldn't create |
| Cyclone | `cyclone-help-rminus~-help.pd` | cyclone/rminus~ | error: ... couldn't create |
| Cyclone | `cyclone-help-scope~-help.pd` | cyclone/scope~ | error: ... couldn't create |
| Cyclone | `cyclone-help-selector~-help.pd` | cyclone/pink~ | error: ... couldn't create |
| Cyclone | `cyclone-help-seq-help.pd` | cyclone/seq | error: ... couldn't create |
| Cyclone | `cyclone-help-speedlim-help.pd` | cyclone/speedlim | error: ... couldn't create |
| Cyclone | `cyclone-help-spell-help.pd` | cyclone/spell | error: ... couldn't create |
| Cyclone | `cyclone-help-spike~-help.pd` | cyclone/spike~ | error: ... couldn't create |
| Cyclone | `cyclone-help-sprintf-help.pd` | cyclone/sprintf | error: ... couldn't create |
| Cyclone | `cyclone-help-substitute-help.pd` | cyclone/substitute | error: ... couldn't create |
| Cyclone | `cyclone-help-sustain-help.pd` | cyclone/sustain | error: ... couldn't create |
| Cyclone | `cyclone-help-switch-help.pd` | cyclone/switch | error: ... couldn't create |
| Cyclone | `cyclone-help-table-help.pd` | cyclone/table | error: ... couldn't create; error: #C: no such object  |
| Cyclone | `cyclone-help-teeth~-help.pd` | cyclone/teeth~ | error: ... couldn't create |
| Cyclone | `cyclone-help-thresh-help.pd` | cyclone/thresh | error: ... couldn't create |
| Cyclone | `cyclone-help-thresh~-help.pd` | cyclone/thresh~ | error: ... couldn't create |
| Cyclone | `cyclone-help-trapezoid~-help.pd` | cyclone/trapezoid~ | error: ... couldn't create |
| Cyclone | `cyclone-help-trunc~-help.pd` | cyclone/trunc~ | error: ... couldn't create |
| Cyclone | `cyclone-help-universal-help.pd` | cyclone/universal | error: ... couldn't create |
| Cyclone | `cyclone-help-urn-help.pd` | cyclone/urn | error: ... couldn't create |
| Cyclone | `cyclone-help-vectral~-help.pd` | cyclone/vectral~ | error: ... couldn't create |
| Cyclone | `cyclone-help-xbendin-help.pd` | cyclone/xbendin | error: ... couldn't create |
| Cyclone | `cyclone-help-xbendin2-help.pd` | cyclone/xbendin2 | error: ... couldn't create |
| Cyclone | `cyclone-help-xbendout-help.pd` | cyclone/xbendout | error: ... couldn't create |
| Cyclone | `cyclone-help-xbendout2-help.pd` | cyclone/xbendout2 | error: ... couldn't create |
| Cyclone | `cyclone-help-xnotein-help.pd` | cyclone/xnotein | error: ... couldn't create |
| Cyclone | `cyclone-help-xnoteout-help.pd` | cyclone/xnoteout | error: ... couldn't create |
| Cyclone | `cyclone-help-zerox~-help.pd` | cyclone/zerox~ | error: ... couldn't create |
| Cyclone | `cyclone-help-zl-help.pd` | cyclone/zl, cyclone/zl.change, cyclone/zl.compare, cyclone/zl.delace, cyclone/zl.ecils, cyclone/zl.filter, cyclone/zl.group, cyclone/zl.indexmap, cyclone/zl.iter, cyclone/zl.join, cyclone/zl.lace, cyclone/zl.len, cyclone/zl.lookup, cyclone/zl.median, cyclone/zl.mth, cyclone/zl.nth, cyclone/zl.queue, cyclone/zl.reg, cyclone/zl.rev, cyclone/zl.rot, cyclone/zl.scramble, cyclone/zl.sect, cyclone/zl.slice, cyclone/zl.sort, cyclone/zl.stack, cyclone/zl.stream, cyclone/zl.sub, cyclone/zl.sum, cyclone/zl.swap, cyclone/zl.thin, cyclone/zl.union, cyclone/zl.unique | error: ... couldn't create |
| ELSE | `else-help-allpass.rev~-help.pd` |  | error: inlet: expected 'signal' but got 'bang' |
| ELSE | `else-help-batch.rec~-help.pd` | else/batch.rec~, else/batch.write~ | error: ... couldn't create |
| ELSE | `else-help-batch.write~-help.pd` | else/batch.rec~, else/batch.write~ | error: ... couldn't create |
| ELSE | `else-help-beat2ms-help.pd` | else/dur2beat | error: ... couldn't create |
| ELSE | `else-help-beat~-help.pd` | else/beat~ | error: ... couldn't create |
| ELSE | `else-help-bicoeff-help.pd` | else/bicoeff, else/eq~, else/highshelf~, else/lowshelf~ | error: ... couldn't create |
| ELSE | `else-help-bicoeff2-help.pd` | else/eq~, else/highshelf~, else/lowshelf~ | error: ... couldn't create |
| ELSE | `else-help-bin.shift~-help.pd` | else/bin.shift~ | error: ... couldn't create |
| ELSE | `else-help-bl.imp2~-help.pd` | else/bl.imp2~, else/bl.imp~, else/imp2~ | error: ... couldn't create |
| ELSE | `else-help-bl.imp~-help.pd` | else/bl.imp2~, else/bl.imp~ | error: ... couldn't create |
| ELSE | `else-help-bl.osc~-help.pd` | bl.imp~, bl.square~, else/bl.osc~ | error: ... couldn't create |
| ELSE | `else-help-bl.saw2~-help.pd` | else/bl.saw2~, else/vco.m~ | error: ... couldn't create; error: #A: no such object  |
| ELSE | `else-help-bl.saw~-help.pd` | else/bl.saw2~, else/vco.m~ | error: ... couldn't create; error: #A: no such object  |
| ELSE | `else-help-bl.square~-help.pd` | else/bl.square~, else/vco.m~ | error: ... couldn't create; error: #A: no such object  |
| ELSE | `else-help-bl.tri~-help.pd` | else/vco.m~ | error: ... couldn't create; error: #A: no such object  |
| ELSE | `else-help-bl.vsaw~-help.pd` | else/vco.m~ | error: ... couldn't create; error: #A: no such object  |
| ELSE | `else-help-bl.wavetable~-help.pd` | else/bl.wavetable~ | error: ... couldn't create |
| ELSE | `else-help-blocksize~-help.pd` | else/blocksize~, else/sr~ | error: [blocksize~]: improper args; error: ... couldn't create |
| ELSE | `else-help-brickwall~-help.pd` | else/brickwall~ | error: ... couldn't create |
| ELSE | `else-help-brown-help.pd` | else/drunkard | error: ... couldn't create |
| ELSE | `else-help-brown~-help.pd` | else/drunkard~ | error: ... couldn't create; error: outlet: incompatible signal inputs (1x64 vs. 2x64) |
| ELSE | `else-help-car2pol-help.pd` | else/cartopol, else/circle, else/mag | error: ... couldn't create |
| ELSE | `else-help-car2pol~-help.pd` | else/cartopol~ | error: ... couldn't create |
| ELSE | `else-help-chorus~-help.pd` | else/chorus.m~, else/chorus~, else/flanger~ | error: ... couldn't create; error: inlet: expected 'signal' but got 'bang' |
| ELSE | `else-help-circle-help.pd` | else/circle | error: ... couldn't create |
| ELSE | `else-help-circuit~-help.pd` | capacitor, diode, opamp, potmeter, probe, resistor, triode | error: ... couldn't create |
| ELSE | `else-help-click-help.pd` | else/rec.file~ | error: ... couldn't create |
| ELSE | `else-help-closebang-help.pd` | else/closebang | error: ... couldn't create |
| ELSE | `else-help-coeff2pz-help.pd` | else/coeff2pz, else/pz2coeff | error: ... couldn't create |
| ELSE | `else-help-colors-help.pd` |  | error: $2: argument number out of range; error: glist_scalar : no such template |
| ELSE | `else-help-comb.rev~-help.pd` | else/comb.rev~ | error: ... couldn't create; error: inlet: expected 'signal' but got 'bang' |
| ELSE | `else-help-compress~-help.pd` | else/expand~, else/limit~, else/sidechain~ | error: ... couldn't create; error: mov.rms~: no method for 'n' |
| ELSE | `else-help-conv.filt~-help.pd` | else/conv~ | error: ... couldn't create |
| ELSE | `else-help-conv~-help.pd` | else/conv~ | error: ... couldn't create |
| ELSE | `else-help-cosine~-help.pd` |  | error: outlet: incompatible signal inputs (1x64 vs. 2x64); error: object hip~ can't take multichannel inputs |
| ELSE | `else-help-crush~-help.pd` |  | error: object downsample~ can't take multichannel inputs |
| ELSE | `else-help-cusp~-help.pd` |  | error: outlet: incompatible signal inputs (1x64 vs. 2x64); error: object hip~ can't take multichannel inputs |
| ELSE | `else-help-damp.osc~-help.pd` | else/damp.osc~ | error: ... couldn't create |
| ELSE | `else-help-datetime-help.pd` | else/datetime | error: ... couldn't create |
| ELSE | `else-help-dec2hex-help.pd` | else/dec2hex, else/hex2dec | error: ... couldn't create |
| ELSE | `else-help-delete-help.pd` | else/remove | error: ... couldn't create |
| ELSE | `else-help-detect~-help.pd` |  | error: object detect~ can't take multichannel inputs |
| ELSE | `else-help-dollsym-help.pd` | else/dollsym-example | error: ... couldn't create |
| ELSE | `else-help-downsample~-help.pd` |  | error: object downsample~ can't take multichannel inputs |
| ELSE | `else-help-drive~-help.pd` | else/drive.m~ | error: ... couldn't create; error: #A: no such object  |
| ELSE | `else-help-drum.seq-help.pd` | drum.seq, else/drum.seq | error: ... couldn't create |
| ELSE | `else-help-drunkard-help.pd` | else/drunkard, else/drunkard~ | error: ... couldn't create |
| ELSE | `else-help-drunkard~-help.pd` | else/drunkard, else/drunkard~ | error: ... couldn't create |
| ELSE | `else-help-dur2beat-help.pd` | else/dur2beat | error: ... couldn't create |
| ELSE | `else-help-e-help.pd` | else/e | error: ... couldn't create |
| ELSE | `else-help-echo.rev~-help.pd` | else/echo.rev~ | error: ... couldn't create; error: inlet: expected 'signal' but got 'bang' |
| ELSE | `else-help-elapsed-help.pd` | else/tap | error: ... couldn't create |
| ELSE | `else-help-else-help.pd` |  | the 36 1 25 0 (else->gatom) connection failed; the 36 2 30 0 (else->gatom) connection failed |
| ELSE | `else-help-envelope~-help.pd` |  | error: object expr~ can't take multichannel inputs; error: object table~ can't take multichannel inputs |
| ELSE | `else-help-eq~-help.pd` | else/eq~ | error: ... couldn't create |
| ELSE | `else-help-euclid-help.pd` | else/drum.seq, else/euclid | error: ... couldn't create |
| ELSE | `else-help-expand~-help.pd` | else/expand~, else/noisegate~ | error: ... couldn't create |
| ELSE | `else-help-fbdelay2~-help.pd` | else/fbdelay2~ | error: ... couldn't create |
| ELSE | `else-help-fbdelay~-help.pd` | else/fbdelay2~ | error: ... couldn't create; error: object fbdelay~ can't take multichannel inputs |
| ELSE | `else-help-fbsine2~-help.pd` | else/fbsine2~ | error: ... couldn't create |
| ELSE | `else-help-fdn.rev~-help.pd` |  | editor.pd 45 0 57 1 (nbx->canvas) connection failed; editor.pd 46 0 57 2 (hsl->canvas) connection failed |
| ELSE | `else-help-filterdelay~-help.pd` | else/delay.m~ | error: ... couldn't create |
| ELSE | `else-help-flanger~-help.pd` | else/chorus~, else/fbdelay2~, else/flanger.m~, else/flanger~ | error: ... couldn't create |
| ELSE | `else-help-follow~-help.pd` | else/follow~ | error: ... couldn't create; error: inlet: expected 'signal' but got 'bang' |
| ELSE | `else-help-fonts-help.pd` | else/fonts, else/fontsize | error: ... couldn't create |
| ELSE | `else-help-fontsize-help.pd` | else/fonts, else/fontsize, else/fontsize-example | error: ... couldn't create |
| ELSE | `else-help-formfm~-help.pd` |  | error: object sh~ can't take multichannel inputs |
| ELSE | `else-help-frac.add-help.pd` | else/frac.add, else/frac.mul | error: ... couldn't create |
| ELSE | `else-help-frac.mul-help.pd` | else/frac.add, else/frac.mul | error: ... couldn't create |
| ELSE | `else-help-free.rev~-help.pd` | else/free.rev~ | error: ... couldn't create |
| ELSE | `else-help-freeze~-help.pd` | else/freeze~, else/pvoc.freeze~ | error: ... couldn't create |
| ELSE | `else-help-function-help.pd` | else/phasor | error: ... couldn't create |
| ELSE | `else-help-gaussian~-help.pd` | else/gaussian~ | error: ... couldn't create |
| ELSE | `else-help-gbman~-help.pd` | else/gbman~ | error: ... couldn't create |
| ELSE | `else-help-gendyn~-help.pd` | else/gendyn.m~, else/gendyn~ | error: ... couldn't create |
| ELSE | `else-help-giga.rev~-help.pd` | else/giga.rev~ | error: ... couldn't create |
| ELSE | `else-help-glide-help.pd` | else/glide, else/glide2 | error: ... couldn't create |
| ELSE | `else-help-glide2-help.pd` | else/glide, else/glide2 | error: ... couldn't create |
| ELSE | `else-help-grain.live~-help.pd` | else/grain.live~, else/grain.sampler~, else/grain.synth~ | error: ... couldn't create |
| ELSE | `else-help-grain.sampler~-help.pd` | else/grain.live~, else/grain.sampler~, else/grain.synth~ | error: ... couldn't create |
| ELSE | `else-help-grain.synth~-help.pd` | else/grain.live~, else/grain.sampler~, else/grain.synth~ | error: ... couldn't create |
| ELSE | `else-help-gran.player.mc~-help.pd` | else/gran.player.mc~ | error: ... couldn't create |
| ELSE | `else-help-gran.player~-help.pd` | else/gran.player.mc~ | error: ... couldn't create |
| ELSE | `else-help-henon~-help.pd` | else/henon~ | error: ... couldn't create |
| ELSE | `else-help-hex2dec-help.pd` | else/dec2hex, else/hex2dec | error: ... couldn't create |
| ELSE | `else-help-highshelf~-help.pd` | else/highshelf~ | error: ... couldn't create |
| ELSE | `else-help-hip.bw~-help.pd` | else/hip.bw~ | error: ... couldn't create |
| ELSE | `else-help-ikeda~-help.pd` | else/ikeda~ | error: ... couldn't create |
| ELSE | `else-help-impulse-help.pd` | else/impulse | error: ... couldn't create |
| ELSE | `else-help-impulse2~-help.pd` | else/bl.imp2~, else/imp2~, else/impulse2~ | error: ... couldn't create |
| ELSE | `else-help-impulse~-help.pd` | else/bl.imp~, else/imp2~ | error: ... couldn't create; error: outlet: incompatible signal inputs (1x64 vs. 2x64) |
| ELSE | `else-help-incdec-help.pd` | else/incdec | error: ... couldn't create |
| ELSE | `else-help-interpolate-help.pd` | else/multi.vsl | error: ... couldn't create |
| ELSE | `else-help-keyboard-help.pd` | else/synth~ | error: ... couldn't create |
| ELSE | `else-help-keycode-help.pd` | else/keycode | error: ... couldn't create |
| ELSE | `else-help-keymap-help.pd` | else/keymap | error: ... couldn't create |
| ELSE | `else-help-keytrack-help.pd` | else/keytrack, else/keytrack2, else/keytrack~ | error: ... couldn't create |
| ELSE | `else-help-keytrack2-help.pd` | else/keytrack, else/keytrack2, else/keytrack2~ | error: ... couldn't create |
| ELSE | `else-help-keytrack2~-help.pd` | else/keytrack2, else/keytrack2~, else/keytrack~ | error: ... couldn't create |
| ELSE | `else-help-keytrack~-help.pd` | else/keytrack, else/keytrack2~, else/keytrack~ | error: ... couldn't create |
| ELSE | `else-help-latoocarfian~-help.pd` | else/latoocarfian~ | error: ... couldn't create |
| ELSE | `else-help-lfnoise~-help.pd` |  | error: outlet: incompatible signal inputs (1x64 vs. 2x64); error: object hip~ can't take multichannel inputs |
| ELSE | `else-help-lfo-help.pd` | else/lfo.m~ | error: ... couldn't create |
| ELSE | `else-help-limit~-help.pd` | else/limit~ | error: ... couldn't create |
| ELSE | `else-help-lincong~-help.pd` | else/lincong~ | error: ... couldn't create |
| ELSE | `else-help-loadbanger-help.pd` | else/closebang, else/loadbanger, else/rec.file~ | error: ... couldn't create; error: [loadbanger]: improper args |
| ELSE | `else-help-logistic~-help.pd` | else/logistic~ | error: ... couldn't create |
| ELSE | `else-help-lop.bw~-help.pd` | else/lop.bw~ | error: ... couldn't create |
| ELSE | `else-help-lorenz~-help.pd` | else/lorenz~ | error: ... couldn't create |
| ELSE | `else-help-lowshelf~-help.pd` | else/lowshelf~ | error: ... couldn't create |
| ELSE | `else-help-lsystem-help.pd` | else/lsystem | error: ... couldn't create |
| ELSE | `else-help-lua-help.pd` | else/circle, end, end;, hello, scope3d~ | error: ... couldn't create |
| ELSE | `else-help-mag-help.pd` | else/mag | error: ... couldn't create |
| ELSE | `else-help-mag~-help.pd` | else/mag | error: ... couldn't create |
| ELSE | `else-help-markov-help.pd` | else/markov | error: ... couldn't create |
| ELSE | `else-help-median-help.pd` | else/median | error: ... couldn't create |
| ELSE | `else-help-messbox-help.pd` | else/messbox | error: ... couldn't create |
| ELSE | `else-help-messcoll-help.pd` | else/messcoll | error: ... couldn't create; error: #C: no such object  |
| ELSE | `else-help-meter~-help.pd` |  | error: outlet: incompatible signal inputs (1x64 vs. 2x64); error: object hip~ can't take multichannel inputs |
| ELSE | `else-help-midi-help.pd` | else/midi.clock, else/panic | error: ... couldn't create |
| ELSE | `else-help-midi.clock-help.pd` | else/midi.clock | error: ... couldn't create |
| ELSE | `else-help-mix2~-help.pd` | else/mix2~ | error: ... couldn't create |
| ELSE | `else-help-mix4~-help.pd` | else/mix4~ | error: ... couldn't create |
| ELSE | `else-help-mix~-help.pd` | else/multi.vsl, else/pan2~ | error: ... couldn't create |
| ELSE | `else-help-mono.rev~-help.pd` | f | error: bad arguments for message 'f' to object 'objectmaker'; error: ... couldn't create |
| ELSE | `else-help-mono~-help.pd` | else/keymap, else/voices~ | error: ... couldn't create |
| ELSE | `else-help-moog~-help.pd` | else/vcf.m~ | error: ... couldn't create; error: #A: no such object  |
| ELSE | `else-help-morph~-help.pd` | else/morph~ | error: ... couldn't create; error: inlet: expected 'signal' but got 'bang' |
| ELSE | `else-help-mov.avg-help.pd` | else/mov.avg | error: ... couldn't create |
| ELSE | `else-help-mov.rms~-help.pd` | else/mov.rms~ | error: [mov.rms~]: improper args; error: ... couldn't create |
| ELSE | `else-help-mpe.in-help.pd` | else/mpe.in | error: ... couldn't create |
| ELSE | `else-help-ms.dec~-help.pd` | else/ms.dec~, else/ms.enc~ | error: ... couldn't create |
| ELSE | `else-help-ms.enc~-help.pd` | else/ms.dec~, else/ms.enc~ | error: ... couldn't create |
| ELSE | `else-help-ms2beat-help.pd` | else/dur2beat | error: ... couldn't create |
| ELSE | `else-help-mtx.ctl-help.pd` | else/mtx.ctl | error: ... couldn't create |
| ELSE | `else-help-mtx.mc~-help.pd` | else/mtx.ctl | error: ... couldn't create |
| ELSE | `else-help-mtx~-help.pd` | else/mtx.ctl | error: ... couldn't create |
| ELSE | `else-help-multi.hsl-help.pd` | clone, else/multi.hsl, multi.hsl | error: ... couldn't create; error: clone: can't create subpatch 'else/multi.slider.clone.ex' |
| ELSE | `else-help-multi.vsl-help.pd` | clone, else/multi.vsl, multi.vsl | error: ... couldn't create; error: clone: can't create subpatch 'else/multi.slider.clone.ex' |
| ELSE | `else-help-noisegate~-help.pd` | else/noisegate~ | error: ... couldn't create |
| ELSE | `else-help-nop~-help.pd` | else/nop~ | error: ... couldn't create |
| ELSE | `else-help-norm~-help.pd` | else/norm~ | error: ... couldn't create |
| ELSE | `else-help-noteinfo-help.pd` | else/noteinfo | error: ... couldn't create |
| ELSE | `else-help-notes.on-help.pd` | else/noteinfo, else/notes.on | error: ... couldn't create |
| ELSE | `else-help-nyquist~-help.pd` | else/nyquist~ | error: [nyquist~]: improper args; error: ... couldn't create |
| ELSE | `else-help-op-help.pd` | else/dec2hex, else/hex2dec | error: ... couldn't create |
| ELSE | `else-help-osc.format-help.pd` | else/osc.format, else/osc.parse, else/osc.route, else/osc.send | error: ... couldn't create |
| ELSE | `else-help-osc.parse-help.pd` | else/osc.format, else/osc.parse, else/osc.receive, else/osc.route | error: ... couldn't create |
| ELSE | `else-help-osc.receive-help.pd` | else/osc.parse, else/osc.receive, else/osc.route, else/osc.send | error: ... couldn't create |
| ELSE | `else-help-osc.route-help.pd` | else/osc.parse, else/osc.receive, else/osc.route, else/osc.send, else/slider2d | error: ... couldn't create |
| ELSE | `else-help-osc.send-help.pd` | else/osc.parse, else/osc.receive, else/osc.route, else/osc.send | error: ... couldn't create |
| ELSE | `else-help-oscnoise~-help.pd` | else/oscnoise~ | error: ... couldn't create |
| ELSE | `else-help-out~-help.pd` |  | error: outlet: incompatible signal inputs (1x64 vs. 2x64); error: object hip~ can't take multichannel inputs |
| ELSE | `else-help-pan.mc~-help.pd` | else/circle, else/pan.mc~ | error: ... couldn't create |
| ELSE | `else-help-pan.stereo~-help.pd` | else/pan.stereo~ | error: ... couldn't create |
| ELSE | `else-help-pan2~-help.pd` | else/pan.stereo~, else/pan2~ | error: ... couldn't create |
| ELSE | `else-help-pan4~-help.pd` | else/slider2d | error: ... couldn't create |
| ELSE | `else-help-panic-help.pd` | else/panic | error: ... couldn't create |
| ELSE | `else-help-pan~-help.pd` | else/circle, else/pan.mc~, else/pan2~ | error: ... couldn't create; error: object hip~ can't take multichannel inputs |
| ELSE | `else-help-parabolic~-help.pd` | else/parabolic~ | error: ... couldn't create |
| ELSE | `else-help-pdlink-help.pd` | else/osc.send, else/pdlink, else/pdlink~ | error: ... couldn't create |
| ELSE | `else-help-pdlink~-help.pd` | else/pdlink, else/pdlink~ | error: ... couldn't create |
| ELSE | `else-help-perlin~-help.pd` | else/perlin~ | error: ... couldn't create |
| ELSE | `else-help-phaser~-help.pd` | else/chorus~, else/flanger~, else/phaser.m~ | error: ... couldn't create |
| ELSE | `else-help-phasor-help.pd` | else/phasor | error: ... couldn't create |
| ELSE | `else-help-pic-help.pd` |  | error: [pic]: error opening file 'else/pdlogo.gif'; error: [pic]: error opening file 'else/red.gif' |
| ELSE | `else-help-pimp-help.pd` | else/pimp | error: ... couldn't create |
| ELSE | `else-help-pimpmul~-help.pd` | else/pimpmul~ | error: ... couldn't create |
| ELSE | `else-help-pimp~-help.pd` | else/pimpmul~ | error: ... couldn't create; error: outlet: incompatible signal inputs (1x64 vs. 2x64) |
| ELSE | `else-help-ping.pong.mc~-help.pd` | else/ping.pong.mc~, else/ping.pong~ | error: ... couldn't create |
| ELSE | `else-help-ping.pong~-help.pd` | else/ping.pong.mc~, else/ping.pong~ | error: ... couldn't create |
| ELSE | `else-help-pitch.shift~-help.pd` | else/pitch.shift~ | error: ... couldn't create; error: inlet: expected 'signal' but got 'bang' |
| ELSE | `else-help-plaits~-help.pd` | else/keymap, else/plaits.m~ | error: ... couldn't create; error: #A: no such object  |
| ELSE | `else-help-plate.rev~-help.pd` | else/comb.rev~, else/echo.rev~, else/free.rev~, else/giga.rev~, else/plate.rev.m~ | error: ... couldn't create |
| ELSE | `else-help-play.file~-help.pd` | f | error: bad arguments for message 'f' to object 'objectmaker'; error: ... couldn't create |
| ELSE | `else-help-player.mc~-help.pd` | else/gran.player.mc~, else/pvoc.player.mc~ | error: ... couldn't create |
| ELSE | `else-help-pm2~-help.pd` | else/pm4~, else/pm6~ | error: ... couldn't create |
| ELSE | `else-help-pm4~-help.pd` | else/pm4~, else/pm6~ | error: ... couldn't create |
| ELSE | `else-help-pm6~-help.pd` | else/pm4~, else/pm6.m~, else/pm6~ | error: ... couldn't create; error: #A: no such object  |
| ELSE | `else-help-pol2car-help.pd` | else/circle, else/poltocar | error: ... couldn't create |
| ELSE | `else-help-pol2car~-help.pd` | else/poltocar~ | error: ... couldn't create |
| ELSE | `else-help-polymetro-help.pd` | else/polymetro, else/polymetro~ | error: ... couldn't create |
| ELSE | `else-help-polymetro~-help.pd` | else/polymetro, else/polymetro~ | error: ... couldn't create |
| ELSE | `else-help-presets-help.pd` | else/multi.vsl, else/slider2d | error: ... couldn't create |
| ELSE | `else-help-properties-help.pd` | else/properties | error: ... couldn't create |
| ELSE | `else-help-pulse~-help.pd` |  | error: object pulse~ can't take multichannel inputs |
| ELSE | `else-help-pvoc.freeze~-help.pd` | else/freeze~, else/pvoc.freeze~ | error: ... couldn't create |
| ELSE | `else-help-pvoc.player.mc~-help.pd` | else/pvoc.player.mc~ | error: ... couldn't create |
| ELSE | `else-help-pvoc.player~-help.pd` | else/pvoc.player.mc~ | error: ... couldn't create |
| ELSE | `else-help-pvretune~-help.pd` | else/pvretune~, else/scale2freq | error: ... couldn't create |
| ELSE | `else-help-pz2coeff-help.pd` | else/coeff2pz, else/pz2coeff | error: ... couldn't create |
| ELSE | `else-help-range-help.pd` | else/range | error: ... couldn't create |
| ELSE | `else-help-range.hsl-help.pd` |  | error: gpui/range-state: no method for 'bgcolor' |
| ELSE | `else-help-range.vsl-help.pd` | else/range.vsl, range.vsl | error: ... couldn't create |
| ELSE | `else-help-rec-help.pd` | else/rec, else/rec2 | error: ... couldn't create |
| ELSE | `else-help-rec.file~-help.pd` | else/rec.file~ | error: ... couldn't create |
| ELSE | `else-help-rec2-help.pd` | else/rec, else/rec2 | error: ... couldn't create |
| ELSE | `else-help-remove-help.pd` | else/remove | error: ... couldn't create |
| ELSE | `else-help-resonator2~-help.pd` | else/damp.osc~ | error: ... couldn't create; error: outlet: incompatible signal inputs (1x64 vs. 2x64) |
| ELSE | `else-help-retrieve-help.pd` | else/slider2d | error: ... couldn't create |
| ELSE | `else-help-revdelay~-help.pd` | else/revdelay~ | error: ... couldn't create |
| ELSE | `else-help-reverse-help.pd` | else/reverse | error: ... couldn't create |
| ELSE | `else-help-rm~-help.pd` | else/rm.m~, else/rm~ | error: ... couldn't create |
| ELSE | `else-help-sample~-help.pd` | batch.write~, else/tabwriter~ | error: ... couldn't create |
| ELSE | `else-help-saw2~-help.pd` | else/bl.saw2~ | error: ... couldn't create; error: outlet: incompatible signal inputs (1x64 vs. 2x64) |
| ELSE | `else-help-saw~-help.pd` |  | error: object saw~ can't take multichannel inputs |
| ELSE | `else-help-scale2cents-help.pd` | else/scale2freq | error: ... couldn't create |
| ELSE | `else-help-scale2freq-help.pd` | else/messbox, else/pvretune~, else/scale2freq | error: ... couldn't create |
| ELSE | `else-help-schmitt-help.pd` | else/schmitt | error: ... couldn't create |
| ELSE | `else-help-schmitt~-help.pd` | else/schmitt~ | error: ... couldn't create |
| ELSE | `else-help-scope3d~-help.pd` | else/scope3d~, slider2d | error: ... couldn't create |
| ELSE | `else-help-scope~-help.pd` | else/scope3d~ | error: ... couldn't create |
| ELSE | `else-help-scramble-help.pd` | else/scramble | error: ... couldn't create |
| ELSE | `else-help-sequencer-help.pd` | else/seq.m~ | error: ... couldn't create |
| ELSE | `else-help-sequencer~-help.pd` | else/seq.m~ | error: ... couldn't create |
| ELSE | `else-help-sfont~-help.pd` | else/sfont.m~, else/sfont~, else/sfz~ | error: ... couldn't create |
| ELSE | `else-help-sfz~-help.pd` | else/remove, else/sfont~, else/sfz~ | error: ... couldn't create; error: sfz/synth.sfz: can't open |
| ELSE | `else-help-shark~-help.pd` | else/shark~ | error: ... couldn't create |
| ELSE | `else-help-sh~-help.pd` |  | error: object sh~ can't take multichannel inputs |
| ELSE | `else-help-sidechain~-help.pd` | else/sidechain~ | error: ... couldn't create |
| ELSE | `else-help-sine~-help.pd` |  | error: outlet: incompatible signal inputs (1x64 vs. 2x64); error: object hip~ can't take multichannel inputs |
| ELSE | `else-help-slider2d-help.pd` | else/slider2d | error: ... couldn't create |
| ELSE | `else-help-smooth-help.pd` | else/glide, else/smooth, else/smooth2 | error: ... couldn't create |
| ELSE | `else-help-smooth2-help.pd` | else/glide2, else/smooth, else/smooth2 | error: ... couldn't create |
| ELSE | `else-help-smooth2~-help.pd` | else/smooth2 | error: ... couldn't create |
| ELSE | `else-help-smooth~-help.pd` | else/smooth | error: ... couldn't create |
| ELSE | `else-help-spread.mc~-help.pd` | else/pan.mc~ | error: ... couldn't create |
| ELSE | `else-help-square~-help.pd` | else/bl.square~ | error: ... couldn't create; error: object square~ can't take multichannel inputs |
| ELSE | `else-help-sr~-help.pd` | else/sr~ | error: [sr~]: improper args; error: ... couldn't create |
| ELSE | `else-help-standard~-help.pd` | else/standard~ | error: ... couldn't create |
| ELSE | `else-help-status~-help.pd` |  | error: object status~ can't take multichannel inputs |
| ELSE | `else-help-stepnoise~-help.pd` |  | error: outlet: incompatible signal inputs (1x64 vs. 2x64); error: object hip~ can't take multichannel inputs |
| ELSE | `else-help-store-help.pd` | else/rec, else/store | error: ... couldn't create |
| ELSE | `else-help-stream-help.pd` | else/stream | error: ... couldn't create |
| ELSE | `else-help-streamin~-help.pd` | else/streamin~, else/streamout~ | error: ... couldn't create |
| ELSE | `else-help-streamout~-help.pd` | else/streamin~, else/streamout~ | error: ... couldn't create |
| ELSE | `else-help-superosc~-help.pd` | else/bl.square~, else/superosc.m~, else/superosc~ | error: ... couldn't create; error: #A: no such object  |
| ELSE | `else-help-susloop~-help.pd` | else/susloop~ | error: ... couldn't create |
| ELSE | `else-help-synth~-help.pd` | else/synth~ | error: ... couldn't create |
| ELSE | `else-help-tabplayer~-help.pd` | else/tabwriter~ | error: ... couldn't create |
| ELSE | `else-help-tabreader-help.pd` | phasor | error: ... couldn't create |
| ELSE | `else-help-tabreader~-help.pd` |  | error: no such array '1-stereo_1037'; error: no such array '0-stereo_1037' |
| ELSE | `else-help-tabwriter~-help.pd` | else/tabwriter~ | error: ... couldn't create |
| ELSE | `else-help-tap-help.pd` | else/tap | error: ... couldn't create |
| ELSE | `else-help-timed.gate-help.pd` | else/timed.gate | error: ... couldn't create |
| ELSE | `else-help-tremolo~-help.pd` | else/tremolo~, else/vibrato~ | error: ... couldn't create |
| ELSE | `else-help-trig2bang-help.pd` | else/trig2bang | error: ... couldn't create |
| ELSE | `else-help-tri~-help.pd` |  | error: object tri~ can't take multichannel inputs |
| ELSE | `else-help-unique-help.pd` | else/unique | error: ... couldn't create |
| ELSE | `else-help-velvet~-help.pd` | else/impulse2~ | error: ... couldn't create |
| ELSE | `else-help-vibrato~-help.pd` | else/tremolo~, else/vibrato~ | error: ... couldn't create |
| ELSE | `else-help-vocoder~-help.pd` | else/vocoder~, multi.vsl | error: ... couldn't create |
| ELSE | `else-help-voices-help.pd` | else/synth~ | error: ... couldn't create |
| ELSE | `else-help-vsaw~-help.pd` |  | error: object vsaw~ can't take multichannel inputs |
| ELSE | `else-help-wavetable~-help.pd` | else/bl.wavetable~, else/wt2d~, else/wt~ | error: ... couldn't create; error: outlet: incompatible signal inputs (1x64 vs. 2x64) |
| ELSE | `else-help-white~-help.pd` |  | error: outlet: incompatible signal inputs (1x64 vs. 2x64); error: object hip~ can't take multichannel inputs |
| ELSE | `else-help-width~-help.pd` | else/ms.dec~, else/ms.enc~, else/width~ | error: ... couldn't create |
| ELSE | `else-help-wrap2~-help.pd` |  | error: object wrap2~ can't take multichannel inputs |
| ELSE | `else-help-wt2d~-help.pd` | else/slider2d, else/wt2d~, else/wt~ | error: ... couldn't create |
| ELSE | `else-help-xselect2.mc~-help.pd` | else/perlin~ | error: ... couldn't create |
| ELSE | `else-help-xselect2~-help.pd` | else/perlin~ | error: ... couldn't create |
| ELSE | `else-help-xselect~-help.pd` |  | error: object xselect~ can't take multichannel inputs |
| ELSE | `else-help-zbiplot-help.pd` | else/coeff2pz, else/zbiplot | error: ... couldn't create |
| Vanilla | `pd-help-help-intro.pd` | bonk~, choice, fiddle~, loop~, pique | error: ... couldn't create |
