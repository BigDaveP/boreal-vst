# Knob

Real knob types, chosen by the gear they sit on: never a flat software dial.

| style | looks like | used on |
|---|---|---|
| `chrome` | knurled chrome, black line | American amps (on the diamond-plate panel) |
| `chicken` | black pointer head | vintage clean amps, rack units with a few big controls |
| `gold` | black knurled skirt, gold cap | British amps (on the brushed gold panel) |
| `cream` | cream plastic, black line | warm pedals (EMBER) |
| `black` | small black knurled | most pedals and rack units |

## Rules
- **No value at rest.** The value appears in a small bubble (style `value`, `ember-300` on `bg-000`) under the knob only while hovering or turning it, then fades after 1 s.
- Labels are silkscreened on the gear (style `silk-label`), above the knob on amps and racks, below on pedals, as on real hardware.
- Amp knobs get a ring of 11 tick marks (0 to 10). Pedals do not.
- Rotation: 300°, from 7 o'clock to 5 o'clock.
- Vertical drag, **Shift** for fine control, **double-click** to reset, mouse wheel steps 1 %. Automatable in the host, right-click for MIDI learn.
- In the plugin, each style is a pre-rendered filmstrip (128 frames) so light and shadows stay fixed while the knob turns.
