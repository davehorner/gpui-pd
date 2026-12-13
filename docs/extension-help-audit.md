# Upstream help compatibility audit

This earlier short load/render audit is retained for comparison. See [the complete three-second native audition audit](help-audition-audit.md) for current audio/console results, including all Vanilla references.

Native load/render/GOP checks, not complete interactive or audio validation.

Bundled help and companions match the pinned upstream bytes; no help-file edits are applied.

## ELSE

363 / 643 help patches load/render without captured Pd errors.

Most frequent missing object classes:

| Object | Affected help patches |
| --- | ---: |
| `else/circle` | 6 |
| `else/slider2d` | 6 |
| `else/osc.parse` | 5 |
| `else/osc.route` | 5 |
| `else/osc.send` | 5 |
| `else/vco.m~` | 5 |
| `else/multi.vsl` | 4 |
| `else/osc.receive` | 4 |
| `else/bl.imp2~` | 3 |
| `else/bl.imp~` | 3 |
| `else/bl.saw2~` | 3 |
| `else/bl.square~` | 3 |
| `else/chorus~` | 3 |
| `else/coeff2pz` | 3 |
| `else/dec2hex` | 3 |
| `else/drunkard` | 3 |
| `else/drunkard~` | 3 |
| `else/dur2beat` | 3 |
| `else/eq~` | 3 |
| `else/fbdelay2~` | 3 |
| `else/flanger~` | 3 |
| `else/glide` | 3 |
| `else/glide2` | 3 |
| `else/grain.live~` | 3 |
| `else/grain.sampler~` | 3 |
| `else/grain.synth~` | 3 |
| `else/gran.player.mc~` | 3 |
| `else/hex2dec` | 3 |
| `else/highshelf~` | 3 |
| `else/histogram` | 3 |

Load/check failures:


## Cyclone

104 / 193 help patches load/render without captured Pd errors.

Most frequent missing object classes:

| Object | Affected help patches |
| --- | ---: |
| `cyclone/coll` | 4 |
| `cyclone/table` | 4 |
| `cyclone/seq` | 3 |
| `cyclone/anal` | 2 |
| `cyclone/capture` | 2 |
| `cyclone/capture~` | 2 |
| `cyclone/curve~` | 2 |
| `cyclone/listfunnel` | 2 |
| `cyclone/pink~` | 2 |
| `cyclone/prob` | 2 |
| `cyclone/record~` | 2 |
| `cyclone/xnoteout` | 2 |
| `Pow~` | 1 |
| `bondo` | 1 |
| `capture` | 1 |
| `cycle~` | 1 |
| `cyclone/Pow~` | 1 |
| `cyclone/append` | 1 |
| `cyclone/bangbang` | 1 |
| `cyclone/buddy` | 1 |
| `cyclone/change~` | 1 |
| `cyclone/clip` | 1 |
| `cyclone/comment` | 1 |
| `cyclone/cross~` | 1 |
| `cyclone/decide` | 1 |
| `cyclone/decode` | 1 |
| `cyclone/degrade~` | 1 |
| `cyclone/downsamp~` | 1 |
| `cyclone/drunk` | 1 |
| `cyclone/edge~` | 1 |

Load/check failures:
