# VUMeter

Analog VU meters for input and output: cream face lit from below, chrome bezel, black needle that moves like a real one.

## Ballistics (the needle has momentum)
- The needle is a **damped spring**, not a bar that jumps: natural frequency 16.7 rad/s, damping ratio 0.8. That gives the standard VU feel: about **300 ms** to reach a new level, about **1.5 % overshoot**, and a smooth fall.
- It follows the RMS level (300 ms window), never the peak. A separate peak lamp can be added for clipping.
- Scale: −20 to +3 VU, the red arc from 0 VU. 0 VU = −18 dBFS by default (settable in settings).
- **Reduce motion** on: the needle jumps to its value without the spring.
- In the plugin: computed on the UI thread at 60 fps from the level the audio thread publishes; the same model drives the tuner needle (slower: 8 rad/s, damping 1.0).

The preview animates with a simulated guitar (a strum, then it rings out).
