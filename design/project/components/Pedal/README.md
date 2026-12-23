# Pedal

An effect pedal seen from above, sitting on the pedalboard rails, powered and patched like a real one.

## Builds (each one copies a real construction, never a real product)
| build | proportions | what makes it real | used by |
|---|---|---|---|
| **Compact with treadle** | 100 × 176 | knobs and LED on top, the whole lower half is a hinged plate with a ribbed rubber pad and a thumbscrew | CLAMP (gate) |
| **Small die-cast box** | 104 × 176 | printed border, 3 knobs in a triangle, chrome 3PDT footswitch on its hex nut | EMBER (boost/overdrive) |
| **Wide die-cast box** | 160 × 176 | 4 knobs in a row, two mini toggles, hammertone finish | ANVIL (metal distortion) |
| **Treadle** | 116 to 128 × 214 | rocking plate on two pivot bolts, dotted rubber grip, 7-segment display or chrome toe strip | WARP (pitch shifter), HOWL (wah) |
| **Splitter** | 112 × 176 | one input on the side, A and B outputs on the bottom edge, phase toggle | SPLIT |

The proportions above are design units; the plugin window draws the pedals at 150 %.

## Hardware details (all of them, on every pedal)
- **Bevel**: light from the top left, a bright 1px edge, a darker lower right.
- **Finish**: powder coat with fine grain, or hammertone with lit relief.
- **LED** in a chrome bezel with a domed lens; lit = `ember-300` with a glow.
- **Footswitch**: hex nut, washer, knurled chrome cap.
- **DC jack** on the top edge with its thin power cable running up behind the rail.
- **Jacks** on the sides at the height of real ones, each with a **right-angle pancake plug** (chrome sleeve, black body, metal cap ring, strain relief).
- **Patch cables** hang between pedals in a soft U, with a dark jacket, a long highlight and a shadow on the board.

## Colour = the model
`gear-steel` (CLAMP, SPLIT), `ember-500` (EMBER), `gear-anvil` + `ember-500` print (ANVIL), `gear-brass` (WARP), `gear-anvil` + chrome (HOWL). Silkscreen `gear-ink` on light finishes, `ink-100` / `ember-500` on dark ones.

## Behaviour
Click the footswitch (or the treadle plate on a compact) to toggle. Drag a pedal to move it: the cables re-route. Rock a treadle with the mouse wheel or a MIDI expression pedal. Right-click: *Duplicate, Remove, MIDI learn*.
