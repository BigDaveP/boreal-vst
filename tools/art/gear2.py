"""Boréal gear kit v3: more realistic pedals, plugs, cables, mics, amps, VFD and VU meters."""
import math
import gear as _gear
from textpath import text_path
import kit
from gear import f, pt, ang, ticks, silk, seg7, display, toggle, jewel, knob as knob1, DEFS as DEFS1

EXTRA_DEFS = '''
<filter id="cableShadow" x="-10%" y="-10%" width="120%" height="140%"><feGaussianBlur stdDeviation="3"/></filter>
<filter id="vfdGlow" x="-20%" y="-50%" width="140%" height="200%"><feGaussianBlur stdDeviation="1.6" result="b"/><feMerge><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge></filter>
<filter id="hammer" x="0" y="0" width="100%" height="100%"><feTurbulence type="fractalNoise" baseFrequency="0.09" numOctaves="2" seed="11" result="n"/>
<feDiffuseLighting in="n" surfaceScale="2.4" lighting-color="#ffffff" result="l"><feDistantLight azimuth="225" elevation="50"/></feDiffuseLighting>
<feComposite in="SourceGraphic" in2="l" operator="arithmetic" k1="1.15" k2="0" k3="0" k4="0" result="lit"/><feComposite in="lit" in2="SourceGraphic" operator="in"/></filter>
<filter id="tubeGlow" x="-30%" y="-60%" width="160%" height="220%"><feGaussianBlur stdDeviation="14"/></filter>
<linearGradient id="bevel" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".28"/><stop offset=".25" stop-color="#fff" stop-opacity=".04"/><stop offset=".7" stop-color="#000" stop-opacity=".05"/><stop offset="1" stop-color="#000" stop-opacity=".38"/></linearGradient>
<linearGradient id="plateBlack" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#1d2026"/><stop offset="1" stop-color="#0d0f12"/></linearGradient>
<linearGradient id="leather" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#3a3532"/><stop offset=".5" stop-color="#1a1817"/><stop offset="1" stop-color="#0b0a0a"/></linearGradient>
<linearGradient id="chromeV" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#f6f7f8"/><stop offset=".45" stop-color="#9aa0a7"/><stop offset=".55" stop-color="#5e646b"/><stop offset="1" stop-color="#d8dce0"/></linearGradient>
<linearGradient id="micBody" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#4a4f57"/><stop offset=".35" stop-color="#22252a"/><stop offset="1" stop-color="#0c0d0f"/></linearGradient>
<pattern id="mesh" width="3" height="3" patternUnits="userSpaceOnUse"><rect width="3" height="3" fill="#2b2f35"/><circle cx="1.5" cy="1.5" r=".8" fill="#0c0d0f"/></pattern>
<pattern id="rubberDots" width="7" height="7" patternUnits="userSpaceOnUse"><rect width="7" height="7" fill="#17181a"/><circle cx="3.5" cy="3.5" r="1.8" fill="#26282b"/><circle cx="3" cy="3" r=".8" fill="#34373b"/></pattern>
<pattern id="saltpepper" width="28.8" height="28.8" patternUnits="userSpaceOnUse"><rect width="28.8" height="28.8" fill="#3b3833"/><rect x="0.00" y="0.00" width="1.2" height="1.2" fill="#3a3631"/><rect x="1.20" y="0.00" width="1.2" height="1.2" fill="#3a3631"/><rect x="2.40" y="0.00" width="1.2" height="1.2" fill="#3a3631"/><rect x="3.60" y="0.00" width="1.2" height="1.2" fill="#3a3631"/><rect x="4.80" y="0.00" width="1.2" height="1.2" fill="#57534a"/><rect x="6.00" y="0.00" width="1.2" height="1.2" fill="#403c36"/><rect x="7.20" y="0.00" width="1.2" height="1.2" fill="#403c36"/><rect x="8.40" y="0.00" width="1.2" height="1.2" fill="#57534a"/><rect x="9.60" y="0.00" width="1.2" height="1.2" fill="#4a453e"/><rect x="10.80" y="0.00" width="1.2" height="1.2" fill="#3a3631"/><rect x="12.00" y="0.00" width="1.2" height="1.2" fill="#666053"/><rect x="13.20" y="0.00" width="1.2" height="1.2" fill="#57534a"/><rect x="14.40" y="0.00" width="1.2" height="1.2" fill="#57534a"/><rect x="15.60" y="0.00" width="1.2" height="1.2" fill="#5f5a50"/><rect x="16.80" y="0.00" width="1.2" height="1.2" fill="#666053"/><rect x="18.00" y="0.00" width="1.2" height="1.2" fill="#403c36"/><rect x="19.20" y="0.00" width="1.2" height="1.2" fill="#5f5a50"/><rect x="20.40" y="0.00" width="1.2" height="1.2" fill="#5f5a50"/><rect x="21.60" y="0.00" width="1.2" height="1.2" fill="#403c36"/><rect x="22.80" y="0.00" width="1.2" height="1.2" fill="#4a453e"/><rect x="24.00" y="0.00" width="1.2" height="1.2" fill="#5f5a50"/><rect x="25.20" y="0.00" width="1.2" height="1.2" fill="#3a3631"/><rect x="26.40" y="0.00" width="1.2" height="1.2" fill="#403c36"/><rect x="27.60" y="0.00" width="1.2" height="1.2" fill="#3a3631"/><rect x="0.00" y="1.20" width="1.2" height="1.2" fill="#57534a"/><rect x="1.20" y="1.20" width="1.2" height="1.2" fill="#57534a"/><rect x="2.40" y="1.20" width="1.2" height="1.2" fill="#403c36"/><rect x="3.60" y="1.20" width="1.2" height="1.2" fill="#57534a"/><rect x="4.80" y="1.20" width="1.2" height="1.2" fill="#3a3631"/><rect x="6.00" y="1.20" width="1.2" height="1.2" fill="#3a3631"/><rect x="7.20" y="1.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="8.40" y="1.20" width="1.2" height="1.2" fill="#57534a"/><rect x="9.60" y="1.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="10.80" y="1.20" width="1.2" height="1.2" fill="#403c36"/><rect x="12.00" y="1.20" width="1.2" height="1.2" fill="#3a3631"/><rect x="13.20" y="1.20" width="1.2" height="1.2" fill="#57534a"/><rect x="14.40" y="1.20" width="1.2" height="1.2" fill="#403c36"/><rect x="15.60" y="1.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="16.80" y="1.20" width="1.2" height="1.2" fill="#403c36"/><rect x="18.00" y="1.20" width="1.2" height="1.2" fill="#57534a"/><rect x="19.20" y="1.20" width="1.2" height="1.2" fill="#3a3631"/><rect x="20.40" y="1.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="21.60" y="1.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="22.80" y="1.20" width="1.2" height="1.2" fill="#403c36"/><rect x="24.00" y="1.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="25.20" y="1.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="26.40" y="1.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="27.60" y="1.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="0.00" y="2.40" width="1.2" height="1.2" fill="#403c36"/><rect x="1.20" y="2.40" width="1.2" height="1.2" fill="#4a453e"/><rect x="2.40" y="2.40" width="1.2" height="1.2" fill="#403c36"/><rect x="3.60" y="2.40" width="1.2" height="1.2" fill="#403c36"/><rect x="4.80" y="2.40" width="1.2" height="1.2" fill="#666053"/><rect x="6.00" y="2.40" width="1.2" height="1.2" fill="#403c36"/><rect x="7.20" y="2.40" width="1.2" height="1.2" fill="#666053"/><rect x="8.40" y="2.40" width="1.2" height="1.2" fill="#4a453e"/><rect x="9.60" y="2.40" width="1.2" height="1.2" fill="#4a453e"/><rect x="10.80" y="2.40" width="1.2" height="1.2" fill="#5f5a50"/><rect x="12.00" y="2.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="13.20" y="2.40" width="1.2" height="1.2" fill="#4a453e"/><rect x="14.40" y="2.40" width="1.2" height="1.2" fill="#5f5a50"/><rect x="15.60" y="2.40" width="1.2" height="1.2" fill="#666053"/><rect x="16.80" y="2.40" width="1.2" height="1.2" fill="#57534a"/><rect x="18.00" y="2.40" width="1.2" height="1.2" fill="#666053"/><rect x="19.20" y="2.40" width="1.2" height="1.2" fill="#4a453e"/><rect x="20.40" y="2.40" width="1.2" height="1.2" fill="#4a453e"/><rect x="21.60" y="2.40" width="1.2" height="1.2" fill="#666053"/><rect x="22.80" y="2.40" width="1.2" height="1.2" fill="#57534a"/><rect x="24.00" y="2.40" width="1.2" height="1.2" fill="#5f5a50"/><rect x="25.20" y="2.40" width="1.2" height="1.2" fill="#666053"/><rect x="26.40" y="2.40" width="1.2" height="1.2" fill="#403c36"/><rect x="27.60" y="2.40" width="1.2" height="1.2" fill="#4a453e"/><rect x="0.00" y="3.60" width="1.2" height="1.2" fill="#57534a"/><rect x="1.20" y="3.60" width="1.2" height="1.2" fill="#5f5a50"/><rect x="2.40" y="3.60" width="1.2" height="1.2" fill="#4a453e"/><rect x="3.60" y="3.60" width="1.2" height="1.2" fill="#666053"/><rect x="4.80" y="3.60" width="1.2" height="1.2" fill="#3a3631"/><rect x="6.00" y="3.60" width="1.2" height="1.2" fill="#57534a"/><rect x="7.20" y="3.60" width="1.2" height="1.2" fill="#4a453e"/><rect x="8.40" y="3.60" width="1.2" height="1.2" fill="#57534a"/><rect x="9.60" y="3.60" width="1.2" height="1.2" fill="#403c36"/><rect x="10.80" y="3.60" width="1.2" height="1.2" fill="#666053"/><rect x="12.00" y="3.60" width="1.2" height="1.2" fill="#3a3631"/><rect x="13.20" y="3.60" width="1.2" height="1.2" fill="#4a453e"/><rect x="14.40" y="3.60" width="1.2" height="1.2" fill="#57534a"/><rect x="15.60" y="3.60" width="1.2" height="1.2" fill="#666053"/><rect x="16.80" y="3.60" width="1.2" height="1.2" fill="#4a453e"/><rect x="18.00" y="3.60" width="1.2" height="1.2" fill="#57534a"/><rect x="19.20" y="3.60" width="1.2" height="1.2" fill="#3a3631"/><rect x="20.40" y="3.60" width="1.2" height="1.2" fill="#57534a"/><rect x="21.60" y="3.60" width="1.2" height="1.2" fill="#3a3631"/><rect x="22.80" y="3.60" width="1.2" height="1.2" fill="#4a453e"/><rect x="24.00" y="3.60" width="1.2" height="1.2" fill="#666053"/><rect x="25.20" y="3.60" width="1.2" height="1.2" fill="#4a453e"/><rect x="26.40" y="3.60" width="1.2" height="1.2" fill="#3a3631"/><rect x="27.60" y="3.60" width="1.2" height="1.2" fill="#4a453e"/><rect x="0.00" y="4.80" width="1.2" height="1.2" fill="#57534a"/><rect x="1.20" y="4.80" width="1.2" height="1.2" fill="#4a453e"/><rect x="2.40" y="4.80" width="1.2" height="1.2" fill="#666053"/><rect x="3.60" y="4.80" width="1.2" height="1.2" fill="#4a453e"/><rect x="4.80" y="4.80" width="1.2" height="1.2" fill="#666053"/><rect x="6.00" y="4.80" width="1.2" height="1.2" fill="#4a453e"/><rect x="7.20" y="4.80" width="1.2" height="1.2" fill="#5f5a50"/><rect x="8.40" y="4.80" width="1.2" height="1.2" fill="#3a3631"/><rect x="9.60" y="4.80" width="1.2" height="1.2" fill="#57534a"/><rect x="10.80" y="4.80" width="1.2" height="1.2" fill="#3a3631"/><rect x="12.00" y="4.80" width="1.2" height="1.2" fill="#5f5a50"/><rect x="13.20" y="4.80" width="1.2" height="1.2" fill="#57534a"/><rect x="14.40" y="4.80" width="1.2" height="1.2" fill="#4a453e"/><rect x="15.60" y="4.80" width="1.2" height="1.2" fill="#5f5a50"/><rect x="16.80" y="4.80" width="1.2" height="1.2" fill="#3a3631"/><rect x="18.00" y="4.80" width="1.2" height="1.2" fill="#3a3631"/><rect x="19.20" y="4.80" width="1.2" height="1.2" fill="#3a3631"/><rect x="20.40" y="4.80" width="1.2" height="1.2" fill="#4a453e"/><rect x="21.60" y="4.80" width="1.2" height="1.2" fill="#666053"/><rect x="22.80" y="4.80" width="1.2" height="1.2" fill="#3a3631"/><rect x="24.00" y="4.80" width="1.2" height="1.2" fill="#5f5a50"/><rect x="25.20" y="4.80" width="1.2" height="1.2" fill="#666053"/><rect x="26.40" y="4.80" width="1.2" height="1.2" fill="#666053"/><rect x="27.60" y="4.80" width="1.2" height="1.2" fill="#666053"/><rect x="0.00" y="6.00" width="1.2" height="1.2" fill="#666053"/><rect x="1.20" y="6.00" width="1.2" height="1.2" fill="#57534a"/><rect x="2.40" y="6.00" width="1.2" height="1.2" fill="#403c36"/><rect x="3.60" y="6.00" width="1.2" height="1.2" fill="#5f5a50"/><rect x="4.80" y="6.00" width="1.2" height="1.2" fill="#5f5a50"/><rect x="6.00" y="6.00" width="1.2" height="1.2" fill="#666053"/><rect x="7.20" y="6.00" width="1.2" height="1.2" fill="#57534a"/><rect x="8.40" y="6.00" width="1.2" height="1.2" fill="#666053"/><rect x="9.60" y="6.00" width="1.2" height="1.2" fill="#3a3631"/><rect x="10.80" y="6.00" width="1.2" height="1.2" fill="#666053"/><rect x="12.00" y="6.00" width="1.2" height="1.2" fill="#403c36"/><rect x="13.20" y="6.00" width="1.2" height="1.2" fill="#57534a"/><rect x="14.40" y="6.00" width="1.2" height="1.2" fill="#403c36"/><rect x="15.60" y="6.00" width="1.2" height="1.2" fill="#3a3631"/><rect x="16.80" y="6.00" width="1.2" height="1.2" fill="#403c36"/><rect x="18.00" y="6.00" width="1.2" height="1.2" fill="#57534a"/><rect x="19.20" y="6.00" width="1.2" height="1.2" fill="#666053"/><rect x="20.40" y="6.00" width="1.2" height="1.2" fill="#666053"/><rect x="21.60" y="6.00" width="1.2" height="1.2" fill="#57534a"/><rect x="22.80" y="6.00" width="1.2" height="1.2" fill="#4a453e"/><rect x="24.00" y="6.00" width="1.2" height="1.2" fill="#3a3631"/><rect x="25.20" y="6.00" width="1.2" height="1.2" fill="#4a453e"/><rect x="26.40" y="6.00" width="1.2" height="1.2" fill="#403c36"/><rect x="27.60" y="6.00" width="1.2" height="1.2" fill="#3a3631"/><rect x="0.00" y="7.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="1.20" y="7.20" width="1.2" height="1.2" fill="#3a3631"/><rect x="2.40" y="7.20" width="1.2" height="1.2" fill="#666053"/><rect x="3.60" y="7.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="4.80" y="7.20" width="1.2" height="1.2" fill="#666053"/><rect x="6.00" y="7.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="7.20" y="7.20" width="1.2" height="1.2" fill="#3a3631"/><rect x="8.40" y="7.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="9.60" y="7.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="10.80" y="7.20" width="1.2" height="1.2" fill="#666053"/><rect x="12.00" y="7.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="13.20" y="7.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="14.40" y="7.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="15.60" y="7.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="16.80" y="7.20" width="1.2" height="1.2" fill="#57534a"/><rect x="18.00" y="7.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="19.20" y="7.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="20.40" y="7.20" width="1.2" height="1.2" fill="#666053"/><rect x="21.60" y="7.20" width="1.2" height="1.2" fill="#403c36"/><rect x="22.80" y="7.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="24.00" y="7.20" width="1.2" height="1.2" fill="#403c36"/><rect x="25.20" y="7.20" width="1.2" height="1.2" fill="#3a3631"/><rect x="26.40" y="7.20" width="1.2" height="1.2" fill="#57534a"/><rect x="27.60" y="7.20" width="1.2" height="1.2" fill="#403c36"/><rect x="0.00" y="8.40" width="1.2" height="1.2" fill="#403c36"/><rect x="1.20" y="8.40" width="1.2" height="1.2" fill="#4a453e"/><rect x="2.40" y="8.40" width="1.2" height="1.2" fill="#666053"/><rect x="3.60" y="8.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="4.80" y="8.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="6.00" y="8.40" width="1.2" height="1.2" fill="#403c36"/><rect x="7.20" y="8.40" width="1.2" height="1.2" fill="#5f5a50"/><rect x="8.40" y="8.40" width="1.2" height="1.2" fill="#666053"/><rect x="9.60" y="8.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="10.80" y="8.40" width="1.2" height="1.2" fill="#666053"/><rect x="12.00" y="8.40" width="1.2" height="1.2" fill="#57534a"/><rect x="13.20" y="8.40" width="1.2" height="1.2" fill="#666053"/><rect x="14.40" y="8.40" width="1.2" height="1.2" fill="#403c36"/><rect x="15.60" y="8.40" width="1.2" height="1.2" fill="#57534a"/><rect x="16.80" y="8.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="18.00" y="8.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="19.20" y="8.40" width="1.2" height="1.2" fill="#403c36"/><rect x="20.40" y="8.40" width="1.2" height="1.2" fill="#57534a"/><rect x="21.60" y="8.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="22.80" y="8.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="24.00" y="8.40" width="1.2" height="1.2" fill="#4a453e"/><rect x="25.20" y="8.40" width="1.2" height="1.2" fill="#666053"/><rect x="26.40" y="8.40" width="1.2" height="1.2" fill="#403c36"/><rect x="27.60" y="8.40" width="1.2" height="1.2" fill="#4a453e"/><rect x="0.00" y="9.60" width="1.2" height="1.2" fill="#403c36"/><rect x="1.20" y="9.60" width="1.2" height="1.2" fill="#403c36"/><rect x="2.40" y="9.60" width="1.2" height="1.2" fill="#4a453e"/><rect x="3.60" y="9.60" width="1.2" height="1.2" fill="#3a3631"/><rect x="4.80" y="9.60" width="1.2" height="1.2" fill="#4a453e"/><rect x="6.00" y="9.60" width="1.2" height="1.2" fill="#57534a"/><rect x="7.20" y="9.60" width="1.2" height="1.2" fill="#4a453e"/><rect x="8.40" y="9.60" width="1.2" height="1.2" fill="#3a3631"/><rect x="9.60" y="9.60" width="1.2" height="1.2" fill="#666053"/><rect x="10.80" y="9.60" width="1.2" height="1.2" fill="#403c36"/><rect x="12.00" y="9.60" width="1.2" height="1.2" fill="#5f5a50"/><rect x="13.20" y="9.60" width="1.2" height="1.2" fill="#5f5a50"/><rect x="14.40" y="9.60" width="1.2" height="1.2" fill="#3a3631"/><rect x="15.60" y="9.60" width="1.2" height="1.2" fill="#4a453e"/><rect x="16.80" y="9.60" width="1.2" height="1.2" fill="#403c36"/><rect x="18.00" y="9.60" width="1.2" height="1.2" fill="#3a3631"/><rect x="19.20" y="9.60" width="1.2" height="1.2" fill="#5f5a50"/><rect x="20.40" y="9.60" width="1.2" height="1.2" fill="#403c36"/><rect x="21.60" y="9.60" width="1.2" height="1.2" fill="#403c36"/><rect x="22.80" y="9.60" width="1.2" height="1.2" fill="#403c36"/><rect x="24.00" y="9.60" width="1.2" height="1.2" fill="#3a3631"/><rect x="25.20" y="9.60" width="1.2" height="1.2" fill="#403c36"/><rect x="26.40" y="9.60" width="1.2" height="1.2" fill="#5f5a50"/><rect x="27.60" y="9.60" width="1.2" height="1.2" fill="#403c36"/><rect x="0.00" y="10.80" width="1.2" height="1.2" fill="#5f5a50"/><rect x="1.20" y="10.80" width="1.2" height="1.2" fill="#5f5a50"/><rect x="2.40" y="10.80" width="1.2" height="1.2" fill="#3a3631"/><rect x="3.60" y="10.80" width="1.2" height="1.2" fill="#5f5a50"/><rect x="4.80" y="10.80" width="1.2" height="1.2" fill="#403c36"/><rect x="6.00" y="10.80" width="1.2" height="1.2" fill="#3a3631"/><rect x="7.20" y="10.80" width="1.2" height="1.2" fill="#57534a"/><rect x="8.40" y="10.80" width="1.2" height="1.2" fill="#666053"/><rect x="9.60" y="10.80" width="1.2" height="1.2" fill="#4a453e"/><rect x="10.80" y="10.80" width="1.2" height="1.2" fill="#666053"/><rect x="12.00" y="10.80" width="1.2" height="1.2" fill="#403c36"/><rect x="13.20" y="10.80" width="1.2" height="1.2" fill="#57534a"/><rect x="14.40" y="10.80" width="1.2" height="1.2" fill="#666053"/><rect x="15.60" y="10.80" width="1.2" height="1.2" fill="#4a453e"/><rect x="16.80" y="10.80" width="1.2" height="1.2" fill="#3a3631"/><rect x="18.00" y="10.80" width="1.2" height="1.2" fill="#5f5a50"/><rect x="19.20" y="10.80" width="1.2" height="1.2" fill="#666053"/><rect x="20.40" y="10.80" width="1.2" height="1.2" fill="#57534a"/><rect x="21.60" y="10.80" width="1.2" height="1.2" fill="#403c36"/><rect x="22.80" y="10.80" width="1.2" height="1.2" fill="#4a453e"/><rect x="24.00" y="10.80" width="1.2" height="1.2" fill="#4a453e"/><rect x="25.20" y="10.80" width="1.2" height="1.2" fill="#666053"/><rect x="26.40" y="10.80" width="1.2" height="1.2" fill="#57534a"/><rect x="27.60" y="10.80" width="1.2" height="1.2" fill="#666053"/><rect x="0.00" y="12.00" width="1.2" height="1.2" fill="#5f5a50"/><rect x="1.20" y="12.00" width="1.2" height="1.2" fill="#4a453e"/><rect x="2.40" y="12.00" width="1.2" height="1.2" fill="#57534a"/><rect x="3.60" y="12.00" width="1.2" height="1.2" fill="#4a453e"/><rect x="4.80" y="12.00" width="1.2" height="1.2" fill="#666053"/><rect x="6.00" y="12.00" width="1.2" height="1.2" fill="#666053"/><rect x="7.20" y="12.00" width="1.2" height="1.2" fill="#5f5a50"/><rect x="8.40" y="12.00" width="1.2" height="1.2" fill="#4a453e"/><rect x="9.60" y="12.00" width="1.2" height="1.2" fill="#403c36"/><rect x="10.80" y="12.00" width="1.2" height="1.2" fill="#403c36"/><rect x="12.00" y="12.00" width="1.2" height="1.2" fill="#3a3631"/><rect x="13.20" y="12.00" width="1.2" height="1.2" fill="#403c36"/><rect x="14.40" y="12.00" width="1.2" height="1.2" fill="#666053"/><rect x="15.60" y="12.00" width="1.2" height="1.2" fill="#403c36"/><rect x="16.80" y="12.00" width="1.2" height="1.2" fill="#666053"/><rect x="18.00" y="12.00" width="1.2" height="1.2" fill="#4a453e"/><rect x="19.20" y="12.00" width="1.2" height="1.2" fill="#666053"/><rect x="20.40" y="12.00" width="1.2" height="1.2" fill="#3a3631"/><rect x="21.60" y="12.00" width="1.2" height="1.2" fill="#666053"/><rect x="22.80" y="12.00" width="1.2" height="1.2" fill="#4a453e"/><rect x="24.00" y="12.00" width="1.2" height="1.2" fill="#666053"/><rect x="25.20" y="12.00" width="1.2" height="1.2" fill="#403c36"/><rect x="26.40" y="12.00" width="1.2" height="1.2" fill="#4a453e"/><rect x="27.60" y="12.00" width="1.2" height="1.2" fill="#5f5a50"/><rect x="0.00" y="13.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="1.20" y="13.20" width="1.2" height="1.2" fill="#57534a"/><rect x="2.40" y="13.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="3.60" y="13.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="4.80" y="13.20" width="1.2" height="1.2" fill="#57534a"/><rect x="6.00" y="13.20" width="1.2" height="1.2" fill="#666053"/><rect x="7.20" y="13.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="8.40" y="13.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="9.60" y="13.20" width="1.2" height="1.2" fill="#666053"/><rect x="10.80" y="13.20" width="1.2" height="1.2" fill="#57534a"/><rect x="12.00" y="13.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="13.20" y="13.20" width="1.2" height="1.2" fill="#57534a"/><rect x="14.40" y="13.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="15.60" y="13.20" width="1.2" height="1.2" fill="#3a3631"/><rect x="16.80" y="13.20" width="1.2" height="1.2" fill="#57534a"/><rect x="18.00" y="13.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="19.20" y="13.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="20.40" y="13.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="21.60" y="13.20" width="1.2" height="1.2" fill="#3a3631"/><rect x="22.80" y="13.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="24.00" y="13.20" width="1.2" height="1.2" fill="#666053"/><rect x="25.20" y="13.20" width="1.2" height="1.2" fill="#57534a"/><rect x="26.40" y="13.20" width="1.2" height="1.2" fill="#3a3631"/><rect x="27.60" y="13.20" width="1.2" height="1.2" fill="#403c36"/><rect x="0.00" y="14.40" width="1.2" height="1.2" fill="#5f5a50"/><rect x="1.20" y="14.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="2.40" y="14.40" width="1.2" height="1.2" fill="#57534a"/><rect x="3.60" y="14.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="4.80" y="14.40" width="1.2" height="1.2" fill="#57534a"/><rect x="6.00" y="14.40" width="1.2" height="1.2" fill="#57534a"/><rect x="7.20" y="14.40" width="1.2" height="1.2" fill="#666053"/><rect x="8.40" y="14.40" width="1.2" height="1.2" fill="#4a453e"/><rect x="9.60" y="14.40" width="1.2" height="1.2" fill="#5f5a50"/><rect x="10.80" y="14.40" width="1.2" height="1.2" fill="#5f5a50"/><rect x="12.00" y="14.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="13.20" y="14.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="14.40" y="14.40" width="1.2" height="1.2" fill="#403c36"/><rect x="15.60" y="14.40" width="1.2" height="1.2" fill="#4a453e"/><rect x="16.80" y="14.40" width="1.2" height="1.2" fill="#4a453e"/><rect x="18.00" y="14.40" width="1.2" height="1.2" fill="#5f5a50"/><rect x="19.20" y="14.40" width="1.2" height="1.2" fill="#666053"/><rect x="20.40" y="14.40" width="1.2" height="1.2" fill="#403c36"/><rect x="21.60" y="14.40" width="1.2" height="1.2" fill="#403c36"/><rect x="22.80" y="14.40" width="1.2" height="1.2" fill="#4a453e"/><rect x="24.00" y="14.40" width="1.2" height="1.2" fill="#57534a"/><rect x="25.20" y="14.40" width="1.2" height="1.2" fill="#5f5a50"/><rect x="26.40" y="14.40" width="1.2" height="1.2" fill="#4a453e"/><rect x="27.60" y="14.40" width="1.2" height="1.2" fill="#403c36"/><rect x="0.00" y="15.60" width="1.2" height="1.2" fill="#57534a"/><rect x="1.20" y="15.60" width="1.2" height="1.2" fill="#666053"/><rect x="2.40" y="15.60" width="1.2" height="1.2" fill="#5f5a50"/><rect x="3.60" y="15.60" width="1.2" height="1.2" fill="#403c36"/><rect x="4.80" y="15.60" width="1.2" height="1.2" fill="#666053"/><rect x="6.00" y="15.60" width="1.2" height="1.2" fill="#403c36"/><rect x="7.20" y="15.60" width="1.2" height="1.2" fill="#403c36"/><rect x="8.40" y="15.60" width="1.2" height="1.2" fill="#403c36"/><rect x="9.60" y="15.60" width="1.2" height="1.2" fill="#5f5a50"/><rect x="10.80" y="15.60" width="1.2" height="1.2" fill="#3a3631"/><rect x="12.00" y="15.60" width="1.2" height="1.2" fill="#5f5a50"/><rect x="13.20" y="15.60" width="1.2" height="1.2" fill="#57534a"/><rect x="14.40" y="15.60" width="1.2" height="1.2" fill="#3a3631"/><rect x="15.60" y="15.60" width="1.2" height="1.2" fill="#3a3631"/><rect x="16.80" y="15.60" width="1.2" height="1.2" fill="#3a3631"/><rect x="18.00" y="15.60" width="1.2" height="1.2" fill="#57534a"/><rect x="19.20" y="15.60" width="1.2" height="1.2" fill="#403c36"/><rect x="20.40" y="15.60" width="1.2" height="1.2" fill="#403c36"/><rect x="21.60" y="15.60" width="1.2" height="1.2" fill="#403c36"/><rect x="22.80" y="15.60" width="1.2" height="1.2" fill="#4a453e"/><rect x="24.00" y="15.60" width="1.2" height="1.2" fill="#4a453e"/><rect x="25.20" y="15.60" width="1.2" height="1.2" fill="#666053"/><rect x="26.40" y="15.60" width="1.2" height="1.2" fill="#5f5a50"/><rect x="27.60" y="15.60" width="1.2" height="1.2" fill="#4a453e"/><rect x="0.00" y="16.80" width="1.2" height="1.2" fill="#3a3631"/><rect x="1.20" y="16.80" width="1.2" height="1.2" fill="#5f5a50"/><rect x="2.40" y="16.80" width="1.2" height="1.2" fill="#5f5a50"/><rect x="3.60" y="16.80" width="1.2" height="1.2" fill="#5f5a50"/><rect x="4.80" y="16.80" width="1.2" height="1.2" fill="#4a453e"/><rect x="6.00" y="16.80" width="1.2" height="1.2" fill="#403c36"/><rect x="7.20" y="16.80" width="1.2" height="1.2" fill="#57534a"/><rect x="8.40" y="16.80" width="1.2" height="1.2" fill="#3a3631"/><rect x="9.60" y="16.80" width="1.2" height="1.2" fill="#57534a"/><rect x="10.80" y="16.80" width="1.2" height="1.2" fill="#403c36"/><rect x="12.00" y="16.80" width="1.2" height="1.2" fill="#4a453e"/><rect x="13.20" y="16.80" width="1.2" height="1.2" fill="#666053"/><rect x="14.40" y="16.80" width="1.2" height="1.2" fill="#403c36"/><rect x="15.60" y="16.80" width="1.2" height="1.2" fill="#3a3631"/><rect x="16.80" y="16.80" width="1.2" height="1.2" fill="#5f5a50"/><rect x="18.00" y="16.80" width="1.2" height="1.2" fill="#4a453e"/><rect x="19.20" y="16.80" width="1.2" height="1.2" fill="#4a453e"/><rect x="20.40" y="16.80" width="1.2" height="1.2" fill="#5f5a50"/><rect x="21.60" y="16.80" width="1.2" height="1.2" fill="#57534a"/><rect x="22.80" y="16.80" width="1.2" height="1.2" fill="#4a453e"/><rect x="24.00" y="16.80" width="1.2" height="1.2" fill="#666053"/><rect x="25.20" y="16.80" width="1.2" height="1.2" fill="#3a3631"/><rect x="26.40" y="16.80" width="1.2" height="1.2" fill="#5f5a50"/><rect x="27.60" y="16.80" width="1.2" height="1.2" fill="#5f5a50"/><rect x="0.00" y="18.00" width="1.2" height="1.2" fill="#4a453e"/><rect x="1.20" y="18.00" width="1.2" height="1.2" fill="#3a3631"/><rect x="2.40" y="18.00" width="1.2" height="1.2" fill="#666053"/><rect x="3.60" y="18.00" width="1.2" height="1.2" fill="#57534a"/><rect x="4.80" y="18.00" width="1.2" height="1.2" fill="#57534a"/><rect x="6.00" y="18.00" width="1.2" height="1.2" fill="#666053"/><rect x="7.20" y="18.00" width="1.2" height="1.2" fill="#403c36"/><rect x="8.40" y="18.00" width="1.2" height="1.2" fill="#403c36"/><rect x="9.60" y="18.00" width="1.2" height="1.2" fill="#666053"/><rect x="10.80" y="18.00" width="1.2" height="1.2" fill="#666053"/><rect x="12.00" y="18.00" width="1.2" height="1.2" fill="#57534a"/><rect x="13.20" y="18.00" width="1.2" height="1.2" fill="#403c36"/><rect x="14.40" y="18.00" width="1.2" height="1.2" fill="#4a453e"/><rect x="15.60" y="18.00" width="1.2" height="1.2" fill="#4a453e"/><rect x="16.80" y="18.00" width="1.2" height="1.2" fill="#403c36"/><rect x="18.00" y="18.00" width="1.2" height="1.2" fill="#666053"/><rect x="19.20" y="18.00" width="1.2" height="1.2" fill="#3a3631"/><rect x="20.40" y="18.00" width="1.2" height="1.2" fill="#57534a"/><rect x="21.60" y="18.00" width="1.2" height="1.2" fill="#403c36"/><rect x="22.80" y="18.00" width="1.2" height="1.2" fill="#57534a"/><rect x="24.00" y="18.00" width="1.2" height="1.2" fill="#403c36"/><rect x="25.20" y="18.00" width="1.2" height="1.2" fill="#403c36"/><rect x="26.40" y="18.00" width="1.2" height="1.2" fill="#403c36"/><rect x="27.60" y="18.00" width="1.2" height="1.2" fill="#57534a"/><rect x="0.00" y="19.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="1.20" y="19.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="2.40" y="19.20" width="1.2" height="1.2" fill="#666053"/><rect x="3.60" y="19.20" width="1.2" height="1.2" fill="#403c36"/><rect x="4.80" y="19.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="6.00" y="19.20" width="1.2" height="1.2" fill="#3a3631"/><rect x="7.20" y="19.20" width="1.2" height="1.2" fill="#403c36"/><rect x="8.40" y="19.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="9.60" y="19.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="10.80" y="19.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="12.00" y="19.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="13.20" y="19.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="14.40" y="19.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="15.60" y="19.20" width="1.2" height="1.2" fill="#403c36"/><rect x="16.80" y="19.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="18.00" y="19.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="19.20" y="19.20" width="1.2" height="1.2" fill="#3a3631"/><rect x="20.40" y="19.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="21.60" y="19.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="22.80" y="19.20" width="1.2" height="1.2" fill="#666053"/><rect x="24.00" y="19.20" width="1.2" height="1.2" fill="#403c36"/><rect x="25.20" y="19.20" width="1.2" height="1.2" fill="#403c36"/><rect x="26.40" y="19.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="27.60" y="19.20" width="1.2" height="1.2" fill="#3a3631"/><rect x="0.00" y="20.40" width="1.2" height="1.2" fill="#4a453e"/><rect x="1.20" y="20.40" width="1.2" height="1.2" fill="#666053"/><rect x="2.40" y="20.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="3.60" y="20.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="4.80" y="20.40" width="1.2" height="1.2" fill="#403c36"/><rect x="6.00" y="20.40" width="1.2" height="1.2" fill="#57534a"/><rect x="7.20" y="20.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="8.40" y="20.40" width="1.2" height="1.2" fill="#666053"/><rect x="9.60" y="20.40" width="1.2" height="1.2" fill="#57534a"/><rect x="10.80" y="20.40" width="1.2" height="1.2" fill="#5f5a50"/><rect x="12.00" y="20.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="13.20" y="20.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="14.40" y="20.40" width="1.2" height="1.2" fill="#403c36"/><rect x="15.60" y="20.40" width="1.2" height="1.2" fill="#666053"/><rect x="16.80" y="20.40" width="1.2" height="1.2" fill="#5f5a50"/><rect x="18.00" y="20.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="19.20" y="20.40" width="1.2" height="1.2" fill="#4a453e"/><rect x="20.40" y="20.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="21.60" y="20.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="22.80" y="20.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="24.00" y="20.40" width="1.2" height="1.2" fill="#666053"/><rect x="25.20" y="20.40" width="1.2" height="1.2" fill="#5f5a50"/><rect x="26.40" y="20.40" width="1.2" height="1.2" fill="#666053"/><rect x="27.60" y="20.40" width="1.2" height="1.2" fill="#5f5a50"/><rect x="0.00" y="21.60" width="1.2" height="1.2" fill="#4a453e"/><rect x="1.20" y="21.60" width="1.2" height="1.2" fill="#666053"/><rect x="2.40" y="21.60" width="1.2" height="1.2" fill="#5f5a50"/><rect x="3.60" y="21.60" width="1.2" height="1.2" fill="#3a3631"/><rect x="4.80" y="21.60" width="1.2" height="1.2" fill="#57534a"/><rect x="6.00" y="21.60" width="1.2" height="1.2" fill="#666053"/><rect x="7.20" y="21.60" width="1.2" height="1.2" fill="#3a3631"/><rect x="8.40" y="21.60" width="1.2" height="1.2" fill="#4a453e"/><rect x="9.60" y="21.60" width="1.2" height="1.2" fill="#5f5a50"/><rect x="10.80" y="21.60" width="1.2" height="1.2" fill="#57534a"/><rect x="12.00" y="21.60" width="1.2" height="1.2" fill="#3a3631"/><rect x="13.20" y="21.60" width="1.2" height="1.2" fill="#5f5a50"/><rect x="14.40" y="21.60" width="1.2" height="1.2" fill="#57534a"/><rect x="15.60" y="21.60" width="1.2" height="1.2" fill="#403c36"/><rect x="16.80" y="21.60" width="1.2" height="1.2" fill="#3a3631"/><rect x="18.00" y="21.60" width="1.2" height="1.2" fill="#3a3631"/><rect x="19.20" y="21.60" width="1.2" height="1.2" fill="#3a3631"/><rect x="20.40" y="21.60" width="1.2" height="1.2" fill="#403c36"/><rect x="21.60" y="21.60" width="1.2" height="1.2" fill="#666053"/><rect x="22.80" y="21.60" width="1.2" height="1.2" fill="#403c36"/><rect x="24.00" y="21.60" width="1.2" height="1.2" fill="#57534a"/><rect x="25.20" y="21.60" width="1.2" height="1.2" fill="#57534a"/><rect x="26.40" y="21.60" width="1.2" height="1.2" fill="#5f5a50"/><rect x="27.60" y="21.60" width="1.2" height="1.2" fill="#57534a"/><rect x="0.00" y="22.80" width="1.2" height="1.2" fill="#3a3631"/><rect x="1.20" y="22.80" width="1.2" height="1.2" fill="#4a453e"/><rect x="2.40" y="22.80" width="1.2" height="1.2" fill="#666053"/><rect x="3.60" y="22.80" width="1.2" height="1.2" fill="#666053"/><rect x="4.80" y="22.80" width="1.2" height="1.2" fill="#403c36"/><rect x="6.00" y="22.80" width="1.2" height="1.2" fill="#57534a"/><rect x="7.20" y="22.80" width="1.2" height="1.2" fill="#666053"/><rect x="8.40" y="22.80" width="1.2" height="1.2" fill="#4a453e"/><rect x="9.60" y="22.80" width="1.2" height="1.2" fill="#57534a"/><rect x="10.80" y="22.80" width="1.2" height="1.2" fill="#403c36"/><rect x="12.00" y="22.80" width="1.2" height="1.2" fill="#3a3631"/><rect x="13.20" y="22.80" width="1.2" height="1.2" fill="#4a453e"/><rect x="14.40" y="22.80" width="1.2" height="1.2" fill="#403c36"/><rect x="15.60" y="22.80" width="1.2" height="1.2" fill="#5f5a50"/><rect x="16.80" y="22.80" width="1.2" height="1.2" fill="#57534a"/><rect x="18.00" y="22.80" width="1.2" height="1.2" fill="#666053"/><rect x="19.20" y="22.80" width="1.2" height="1.2" fill="#3a3631"/><rect x="20.40" y="22.80" width="1.2" height="1.2" fill="#3a3631"/><rect x="21.60" y="22.80" width="1.2" height="1.2" fill="#403c36"/><rect x="22.80" y="22.80" width="1.2" height="1.2" fill="#3a3631"/><rect x="24.00" y="22.80" width="1.2" height="1.2" fill="#3a3631"/><rect x="25.20" y="22.80" width="1.2" height="1.2" fill="#403c36"/><rect x="26.40" y="22.80" width="1.2" height="1.2" fill="#403c36"/><rect x="27.60" y="22.80" width="1.2" height="1.2" fill="#57534a"/><rect x="0.00" y="24.00" width="1.2" height="1.2" fill="#57534a"/><rect x="1.20" y="24.00" width="1.2" height="1.2" fill="#3a3631"/><rect x="2.40" y="24.00" width="1.2" height="1.2" fill="#403c36"/><rect x="3.60" y="24.00" width="1.2" height="1.2" fill="#3a3631"/><rect x="4.80" y="24.00" width="1.2" height="1.2" fill="#5f5a50"/><rect x="6.00" y="24.00" width="1.2" height="1.2" fill="#666053"/><rect x="7.20" y="24.00" width="1.2" height="1.2" fill="#403c36"/><rect x="8.40" y="24.00" width="1.2" height="1.2" fill="#4a453e"/><rect x="9.60" y="24.00" width="1.2" height="1.2" fill="#57534a"/><rect x="10.80" y="24.00" width="1.2" height="1.2" fill="#403c36"/><rect x="12.00" y="24.00" width="1.2" height="1.2" fill="#666053"/><rect x="13.20" y="24.00" width="1.2" height="1.2" fill="#403c36"/><rect x="14.40" y="24.00" width="1.2" height="1.2" fill="#57534a"/><rect x="15.60" y="24.00" width="1.2" height="1.2" fill="#3a3631"/><rect x="16.80" y="24.00" width="1.2" height="1.2" fill="#57534a"/><rect x="18.00" y="24.00" width="1.2" height="1.2" fill="#4a453e"/><rect x="19.20" y="24.00" width="1.2" height="1.2" fill="#3a3631"/><rect x="20.40" y="24.00" width="1.2" height="1.2" fill="#403c36"/><rect x="21.60" y="24.00" width="1.2" height="1.2" fill="#4a453e"/><rect x="22.80" y="24.00" width="1.2" height="1.2" fill="#403c36"/><rect x="24.00" y="24.00" width="1.2" height="1.2" fill="#5f5a50"/><rect x="25.20" y="24.00" width="1.2" height="1.2" fill="#5f5a50"/><rect x="26.40" y="24.00" width="1.2" height="1.2" fill="#666053"/><rect x="27.60" y="24.00" width="1.2" height="1.2" fill="#57534a"/><rect x="0.00" y="25.20" width="1.2" height="1.2" fill="#3a3631"/><rect x="1.20" y="25.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="2.40" y="25.20" width="1.2" height="1.2" fill="#4a453e"/><rect x="3.60" y="25.20" width="1.2" height="1.2" fill="#403c36"/><rect x="4.80" y="25.20" width="1.2" height="1.2" fill="#57534a"/><rect x="6.00" y="25.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="7.20" y="25.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="8.40" y="25.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="9.60" y="25.20" width="1.2" height="1.2" fill="#666053"/><rect x="10.80" y="25.20" width="1.2" height="1.2" fill="#57534a"/><rect x="12.00" y="25.20" width="1.2" height="1.2" fill="#403c36"/><rect x="13.20" y="25.20" width="1.2" height="1.2" fill="#5f5a50"/><rect x="14.40" y="25.20" width="1.2" height="1.2" fill="#57534a"/><rect x="15.60" y="25.20" width="1.2" height="1.2" fill="#666053"/><rect x="16.80" y="25.20" width="1.2" height="1.2" fill="#57534a"/><rect x="18.00" y="25.20" width="1.2" height="1.2" fill="#3a3631"/><rect x="19.20" y="25.20" width="1.2" height="1.2" fill="#403c36"/><rect x="20.40" y="25.20" width="1.2" height="1.2" fill="#57534a"/><rect x="21.60" y="25.20" width="1.2" height="1.2" fill="#3a3631"/><rect x="22.80" y="25.20" width="1.2" height="1.2" fill="#666053"/><rect x="24.00" y="25.20" width="1.2" height="1.2" fill="#3a3631"/><rect x="25.20" y="25.20" width="1.2" height="1.2" fill="#3a3631"/><rect x="26.40" y="25.20" width="1.2" height="1.2" fill="#403c36"/><rect x="27.60" y="25.20" width="1.2" height="1.2" fill="#666053"/><rect x="0.00" y="26.40" width="1.2" height="1.2" fill="#57534a"/><rect x="1.20" y="26.40" width="1.2" height="1.2" fill="#4a453e"/><rect x="2.40" y="26.40" width="1.2" height="1.2" fill="#5f5a50"/><rect x="3.60" y="26.40" width="1.2" height="1.2" fill="#403c36"/><rect x="4.80" y="26.40" width="1.2" height="1.2" fill="#5f5a50"/><rect x="6.00" y="26.40" width="1.2" height="1.2" fill="#403c36"/><rect x="7.20" y="26.40" width="1.2" height="1.2" fill="#403c36"/><rect x="8.40" y="26.40" width="1.2" height="1.2" fill="#403c36"/><rect x="9.60" y="26.40" width="1.2" height="1.2" fill="#57534a"/><rect x="10.80" y="26.40" width="1.2" height="1.2" fill="#403c36"/><rect x="12.00" y="26.40" width="1.2" height="1.2" fill="#403c36"/><rect x="13.20" y="26.40" width="1.2" height="1.2" fill="#4a453e"/><rect x="14.40" y="26.40" width="1.2" height="1.2" fill="#666053"/><rect x="15.60" y="26.40" width="1.2" height="1.2" fill="#4a453e"/><rect x="16.80" y="26.40" width="1.2" height="1.2" fill="#403c36"/><rect x="18.00" y="26.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="19.20" y="26.40" width="1.2" height="1.2" fill="#4a453e"/><rect x="20.40" y="26.40" width="1.2" height="1.2" fill="#403c36"/><rect x="21.60" y="26.40" width="1.2" height="1.2" fill="#5f5a50"/><rect x="22.80" y="26.40" width="1.2" height="1.2" fill="#3a3631"/><rect x="24.00" y="26.40" width="1.2" height="1.2" fill="#5f5a50"/><rect x="25.20" y="26.40" width="1.2" height="1.2" fill="#403c36"/><rect x="26.40" y="26.40" width="1.2" height="1.2" fill="#666053"/><rect x="27.60" y="26.40" width="1.2" height="1.2" fill="#403c36"/><rect x="0.00" y="27.60" width="1.2" height="1.2" fill="#666053"/><rect x="1.20" y="27.60" width="1.2" height="1.2" fill="#3a3631"/><rect x="2.40" y="27.60" width="1.2" height="1.2" fill="#4a453e"/><rect x="3.60" y="27.60" width="1.2" height="1.2" fill="#666053"/><rect x="4.80" y="27.60" width="1.2" height="1.2" fill="#4a453e"/><rect x="6.00" y="27.60" width="1.2" height="1.2" fill="#57534a"/><rect x="7.20" y="27.60" width="1.2" height="1.2" fill="#4a453e"/><rect x="8.40" y="27.60" width="1.2" height="1.2" fill="#403c36"/><rect x="9.60" y="27.60" width="1.2" height="1.2" fill="#403c36"/><rect x="10.80" y="27.60" width="1.2" height="1.2" fill="#666053"/><rect x="12.00" y="27.60" width="1.2" height="1.2" fill="#57534a"/><rect x="13.20" y="27.60" width="1.2" height="1.2" fill="#57534a"/><rect x="14.40" y="27.60" width="1.2" height="1.2" fill="#403c36"/><rect x="15.60" y="27.60" width="1.2" height="1.2" fill="#5f5a50"/><rect x="16.80" y="27.60" width="1.2" height="1.2" fill="#3a3631"/><rect x="18.00" y="27.60" width="1.2" height="1.2" fill="#403c36"/><rect x="19.20" y="27.60" width="1.2" height="1.2" fill="#403c36"/><rect x="20.40" y="27.60" width="1.2" height="1.2" fill="#403c36"/><rect x="21.60" y="27.60" width="1.2" height="1.2" fill="#57534a"/><rect x="22.80" y="27.60" width="1.2" height="1.2" fill="#403c36"/><rect x="24.00" y="27.60" width="1.2" height="1.2" fill="#4a453e"/><rect x="25.20" y="27.60" width="1.2" height="1.2" fill="#666053"/><rect x="26.40" y="27.60" width="1.2" height="1.2" fill="#57534a"/><rect x="27.60" y="27.60" width="1.2" height="1.2" fill="#4a453e"/></pattern>
<radialGradient id="ledDome" cx="40%" cy="35%" r="65%"><stop offset="0" stop-color="#fff1dc"/><stop offset=".4" style="stop-color:var(--ember-300)"/><stop offset="1" style="stop-color:var(--ember-500)"/></radialGradient>
<radialGradient id="ledDomeOff" cx="40%" cy="35%" r="65%"><stop offset="0" stop-color="#6b4636"/><stop offset="1" stop-color="#2a140c"/></radialGradient>
</defs>'''
DEFS = DEFS1.replace('</defs>', EXTRA_DEFS)

knob = knob1

def row(x, step, n):
    """The centres of n controls in a row, `step` apart from x on. (The plugin export swaps it for one that puts
    them on whole pixels of the window.)"""
    return [x + i*step for i in range(n)]

# ---------- small hardware ----------
def led(cx, cy, on=True, r=3.2):
    g = []
    if on: g.append(f'<circle cx="{cx}" cy="{cy}" r="{r*3.2}" style="fill:var(--ember-500)" opacity=".55" filter="url(#glow)"/>')
    g.append(f'<circle cx="{cx}" cy="{cy}" r="{r+2.2}" fill="url(#chromeLin)"/><circle cx="{cx}" cy="{cy}" r="{r+0.8}" fill="#060606"/>')
    g.append(f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="url(#{"ledDome" if on else "ledDomeOff"})"/>')
    g.append(f'<circle cx="{f(cx-r*0.35)}" cy="{f(cy-r*0.4)}" r="{f(r*0.3)}" fill="#fff" opacity=".75"/>')
    return ''.join(g)

def footswitch(cx, cy, r=12):
    nut = ' '.join(f"{f(pt(cx,cy,r*1.32,k*60+30)[0])},{f(pt(cx,cy,r*1.32,k*60+30)[1])}" for k in range(6))
    return (f'<g filter="url(#dropsm)"><circle cx="{cx}" cy="{cy}" r="{f(r*1.5)}" fill="#000" opacity=".25"/>'
            f'<polygon points="{nut}" fill="url(#chromeLin)" stroke="#3d4146" stroke-width=".7"/>'
            f'<circle cx="{cx}" cy="{cy}" r="{f(r*1.05)}" fill="none" stroke="#fff" stroke-opacity=".5" stroke-width=".6"/>'
            f'<circle cx="{cx}" cy="{cy}" r="{f(r*0.86)}" fill="url(#chrome)" stroke="#33373b" stroke-width=".8"/>'
            f'<circle cx="{cx}" cy="{cy}" r="{f(r*0.86)}" fill="none" stroke="#1d2024" stroke-width="1.2" stroke-dasharray=".9 1.1" opacity=".8"/>'
            f'<circle cx="{cx}" cy="{cy}" r="{f(r*0.5)}" fill="url(#chrome)"/>'
            f'<circle cx="{f(cx-r*0.2)}" cy="{f(cy-r*0.25)}" r="{f(r*0.18)}" fill="#fff" opacity=".8"/></g>')

def minitoggle(cx, cy, up=True, label=None):
    """A mini toggle that is a control (`label` names it for the plugin export; the silkscreen is drawn apart)."""
    return toggle(cx, cy, up)

def jack_nut(cx, cy):
    return f'<rect x="{cx-3}" y="{cy-6}" width="6" height="12" rx="1.5" fill="url(#chromeV)" stroke="#2a2d31" stroke-width=".5"/>'

def plug(cx, cy, side='r', exit='down'):
    """Right-angle pancake plug seen from above, plugged into a side jack at (cx, cy).
    side: which side of the pedal the jack is on. Returns (svg, cable_start)."""
    dx = 13 if side == 'r' else -13
    px = cx + dx
    g = [f'<g filter="url(#dropsm)">']
    g.append(f'<rect x="{f(min(cx, px)-1)}" y="{cy-4}" width="{f(abs(dx)+2)}" height="8" rx="2" fill="url(#chromeV)"/>')   # sleeve
    g.append(f'<rect x="{f(px-9)}" y="{cy-10}" width="18" height="25" rx="8" fill="#131416"/>')                         # body
    g.append(f'<rect x="{f(px-9)}" y="{cy-10}" width="18" height="25" rx="8" fill="url(#bevel)"/>')
    g.append(f'<circle cx="{px}" cy="{cy}" r="6.5" fill="#1d1f22" stroke="url(#chromeLin)" stroke-width="1.6"/>')        # cap ring
    g.append(f'<circle cx="{px-1.5}" cy="{cy-1.5}" r="2.4" fill="#fff" opacity=".12"/>')
    g.append(f'<rect x="{px-5}" y="{cy+12}" width="10" height="9" rx="3" fill="#0b0c0d"/></g>')                          # strain relief
    return ''.join(g), (px, cy + 20)

def cable(d, w=6.5, color='#0c0d0f'):
    """A real instrument cable: soft shadow on the board, dark jacket, a long highlight."""
    return (f'<path d="{d}" fill="none" stroke="#000" stroke-opacity=".55" stroke-width="{w+2}" stroke-linecap="round" filter="url(#cableShadow)" transform="translate(3,6)"/>'
            f'<path d="{d}" fill="none" stroke="{color}" stroke-width="{w}" stroke-linecap="round"/>'
            f'<path d="{d}" fill="none" stroke="#3f444b" stroke-width="{w*0.35}" stroke-linecap="round" transform="translate(-0.8,-1.4)"/>'
            f'<path d="{d}" fill="none" stroke="#9aa1aa" stroke-opacity=".35" stroke-width=".8" stroke-linecap="round" transform="translate(-1.2,-2)"/>')

def loop(a, b, depth=70):
    """Patch cable hanging between two plug exits a=(x,y) and b=(x,y)."""
    (x1, y1), (x2, y2) = a, b
    yb = max(y1, y2) + depth
    return cable(f'M{f(x1)} {f(y1)} C {f(x1)} {f(yb)}, {f(x2)} {f(yb)}, {f(x2)} {f(y2)}')

def dc_jack(cx, y):
    return (f'<rect x="{cx-6}" y="{y-6}" width="12" height="8" rx="1.5" fill="#0d0e10"/>'
            + cable(f'M{cx} {y-6} C {cx} {y-18}, {cx+4} {y-26}, {cx+4} {y-60}', w=3.2, color='#202226'))

# ---------- enclosures ----------
def box(x, y, w, h, fill, r=10, finish='powder'):
    flt = {'powder': 'grain', 'hammer': 'hammer'}[finish]
    return (f'<g filter="url(#drop)"><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" style="fill:{fill}" filter="url(#{flt})"/></g>'
            f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="url(#bevel)"/>'
            f'<rect x="{x+.6}" y="{y+.6}" width="{w-1.2}" height="{h-1.2}" rx="{r-.6}" fill="none" stroke="#fff" stroke-opacity=".22" stroke-width="1"/>'
            f'<rect x="{x+3}" y="{y+3}" width="{w-6}" height="{h-6}" rx="{r-3}" fill="none" stroke="#000" stroke-opacity=".12" stroke-width="1"/>')

def compact(x, y, w, h, fill, name, knobs, ink, on=True):
    """Compact pedal with a hinged treadle covering the lower half (the switch is the whole front)."""
    g = [box(x, y, w, h, fill, r=8)]
    top = 74
    xs = [x + w*0.27, x + w*0.73] if len(knobs) == 2 else [x + w*(i+1)/(len(knobs)+1) for i in range(len(knobs))]
    for (lab, v), kx in zip(knobs, xs):
        g.append(knob(kx, y+28, 11, v, 'black', label=lab, label_color=ink, label_dy=11))
    g.append(led(x+w/2, y+62, on, 2.6))
    # treadle plate
    tx, ty, tw, th = x+6, y+top, w-12, h-top-6
    g.append(f'<g filter="url(#dropsm)"><rect x="{tx}" y="{ty}" width="{tw}" height="{th}" rx="5" fill="#1b1d20"/></g>')
    g.append(f'<rect x="{tx}" y="{ty}" width="{tw}" height="{th}" rx="5" fill="url(#bevel)"/>')
    g.append(f'<rect x="{tx+8}" y="{ty+26}" width="{tw-16}" height="{th-36}" rx="4" fill="url(#rubberDots)"/>')
    g.append(f'<rect x="{tx}" y="{ty}" width="{tw}" height="20" rx="5" style="fill:{fill}" opacity=".95"/>')
    g.append(silk(x+w/2, ty+14, name, 11, ink, weight=800, stretch=125, spacing=0.06))
    g.append(f'<circle cx="{x+w/2}" cy="{ty+th-6}" r="3" fill="url(#chrome)"/>')   # thumbscrew
    return ''.join(g)

def stomp(x, y, w, h, fill, name, knobs, ink, knob_style='black', on=True, finish='powder', toggles=(), border=True):
    g = [box(x, y, w, h, fill, finish=finish)]
    if border:
        g.append(f'<rect x="{x+7}" y="{y+7}" width="{w-14}" height="{h-52}" rx="5" fill="none" style="stroke:{ink}" stroke-width="1" opacity=".6"/>')
    n = len(knobs)
    if n == 2: pos = [(x+w*0.3, y+30), (x+w*0.7, y+30)]; r = 13
    elif n == 3: pos = [(x+w*0.27, y+28), (x+w*0.73, y+28), (x+w*0.5, y+66)]; r = 11.5
    elif n == 4 and w >= 124: pos = [(x+w*(i+1)/5, y+30) for i in range(4)]; r = 10.5
    else: pos = [(x+w*0.29, y+25), (x+w*0.71, y+25), (x+w*0.29, y+60), (x+w*0.71, y+60)]; r = 10
    for (lab, v), (kx, ky) in zip(knobs, pos):
        g.append(knob(kx, ky, r, v, knob_style, label=lab, label_color=ink, label_dy=11, label_size=6.5 if n == 4 and w >= 124 else 7.5))
    for i, (lab, up) in enumerate(toggles):
        tx = x + w*(0.3 if i == 0 else 0.7); g.append(minitoggle(tx, y+68, up)); g.append(silk(tx, y+88, lab, 6.5, ink))
    ly = y + (102 if n == 3 else 96 if n == 4 and w < 124 else 102 if toggles else 68)
    g.append(led(x+w/2, ly, on))
    g.append(silk(x+w/2, y+h-55, name, 15, ink, weight=800, stretch=125, spacing=0.04))
    g.append(footswitch(x+w/2, y+h-24))
    return ''.join(g)

def treadle(x, y, w, h, body, name, ink, display_text=None, knob_v=None, on=True, chrome_strip=False):
    g = [box(x, y, w, h, body, r=12)]
    tx, ty, tw, th = x+10, y+10, w-20, h*0.64
    # pivot bolts
    for sx in (x+5, x+w-5): g.append(f'<circle cx="{sx}" cy="{f(ty+th*0.55)}" r="4" fill="url(#chrome)" stroke="#222" stroke-width=".5"/>')
    g.append(f'<g filter="url(#drop)"><rect x="{tx}" y="{ty}" width="{tw}" height="{f(th)}" rx="9" style="fill:{body}" filter="url(#grain)"/></g>')
    g.append(f'<rect x="{tx}" y="{ty}" width="{tw}" height="{f(th)}" rx="9" fill="url(#bevel)"/>')
    g.append(f'<rect x="{tx+7}" y="{ty+7}" width="{tw-14}" height="{f(th-30)}" rx="5" fill="url(#rubberDots)"/>')
    g.append(f'<rect x="{tx+7}" y="{ty+7}" width="{tw-14}" height="{f(th-30)}" rx="5" fill="none" stroke="#000" stroke-width="1.2"/>')
    if chrome_strip: g.append(f'<rect x="{tx+4}" y="{f(ty+th-19)}" width="{tw-8}" height="10" rx="4" fill="url(#chromeV)"/>')
    else: g.append(silk(x+w/2, ty+th-11, name, 12, ink, weight=800, stretch=125, spacing=0.06))
    base = ty + th + 8
    if display_text: g.append(display(x+w/2-30, base, 60, 24, display_text, 14)); base += 30
    if knob_v is not None: g.append(knob(x+20, base+10, 9, knob_v, 'black'))
    g.append(led(x+w-20, base+10, on, 2.6))
    if chrome_strip: g.append(silk(x+w/2, y+h-12, name, 13, ink, weight=800, stretch=125, spacing=0.06))
    return ''.join(g)

def splitter(x, y, w, h, fill, ink, a_on=True, b_on=True):
    g = [box(x, y, w, h, fill)]
    g.append(f'<rect x="{x+7}" y="{y+7}" width="{w-14}" height="58" rx="5" fill="none" style="stroke:{ink}" stroke-width="1" opacity=".6"/>')
    g.append(silk(x+w/2, y+30, 'SPLIT', 14, ink, weight=800, stretch=125, spacing=0.04))
    g.append(minitoggle(x+w/2-16, y+48, True)); g.append(silk(x+w/2+4, y+52, '\u00d8 B', 7, ink, anchor='start'))
    for i, (lab, on) in enumerate([('A', a_on), ('B', b_on)]):
        cx = x + w*(0.28 if i == 0 else 0.72)
        g.append(led(cx, y+88, on, 2.6)); g.append(silk(cx, y+108, lab, 12, ink, weight=800))
        g.append(footswitch(cx, y+h-30, 10))
    return ''.join(g)

# ---------- board pedals, drawn with the pedal kit (kit.py, rule R39) ----------
def clamp_pedal(vals=(.35, .4), on=True, parts='all', outside=False):
    """CLAMP, the noise gate, in the compact enclosure (440 x 778): THRESH and DECAY, the CHECK LED;
    the hinged treadle is its switch (`treadle`)."""
    f = kit.Face(kit.W, kit.H, parts)
    w, h = f.w, f.h
    s = kit.PAL['steel']['silk']
    f.add(kit.compact_shell(w, h, 'steel', 'clamp'))
    if outside:
        f.add(kit.jacks(w, 290))
    for (x, label), v in zip(((116, 'THRESH'), (324, 'DECAY')), vals):
        f.text(label, x, 66, 17, 800, 112, fill=s, spacing=.04)
        f.knob(label, x, 150, 50, v, 'black')
    f.lamp('led', 220, 108, kit.led_reach(7), lambda lit: kit.led(220, 108, 7, lit), on)
    f.text('CHECK', 220, 140, 10.5, 800, 112, fill=s, spacing=.06)
    f.text('→ INPUT', 26, 316, 19, 800, 112, anchor='start', fill=s)
    f.text('OUTPUT →', w - 26, 316, 19, 800, 112, anchor='end', fill=s)
    f.text('CLAMP', 25, 390, 58, 800, 125, anchor='start', fill=s, spacing=.01)
    f.text('NOISE GATE', 28, 420, 12, 700, 112, anchor='start', fill=s, spacing=.12)
    f.text('CL-1', w - 26, 420, 22, 700, 100, anchor='end', fill=s)
    kit.rubber_pad(f, 'steel', 'clamp')
    f.hit('treadle', *kit.treadle_rect(w, h))
    if outside:
        f.add(kit.thumbscrew(w, h))
    return f.done()

def ember_pedal(vals=(.12, .85, .6), on=True, parts='all', outside=False):
    """EMBER, the overdrive, in the box with a large switch plate (440 x 778): DRIVE, LEVEL and TONE,
    the LED; the plate is its switch (`footswitch`)."""
    f = kit.Face(kit.W, kit.H, parts)
    w = f.w
    s = kit.PAL['ember']['silk']
    plate = kit.plate_box(f, 'ember', 'ember')
    if outside:
        f.add(kit.jacks(w, 186))
    drive, level, tone = vals
    f.text('DRIVE', 112, 64, 17, 800, 112, fill=s, spacing=.04)
    f.text('LEVEL', w - 112, 64, 17, 800, 112, fill=s, spacing=.04)
    f.knob('DRIVE', 112, 142, 50, drive, 'cream')
    f.knob('LEVEL', w - 112, 142, 50, level, 'cream')
    f.knob('TONE', w / 2, 222, 36, tone, 'cream')
    f.text('TONE', w / 2, 286, 14, 800, 112, fill=s, spacing=.04)
    f.lamp('led', w / 2, 92, kit.led_reach(8), lambda lit: kit.led(w / 2, 92, 8, lit), on)
    f.text('EMBER', w / 2, 372, 66, 800, 125, fill=s, spacing=.02)
    f.text('OVERDRIVE', w / 2, 404, 13, 700, 112, fill=s, spacing=.2)
    f.hit('footswitch', *plate)
    return f.done()

# ---------- VFD dot-matrix display ----------
FONT = {
'A':'01110 10001 10001 11111 10001 10001 10001','B':'11110 10001 10001 11110 10001 10001 11110','C':'01110 10001 10000 10000 10000 10001 01110',
'D':'11100 10010 10001 10001 10001 10010 11100','E':'11111 10000 10000 11110 10000 10000 11111','F':'11111 10000 10000 11110 10000 10000 10000',
'G':'01110 10001 10000 10111 10001 10001 01111','H':'10001 10001 10001 11111 10001 10001 10001','I':'01110 00100 00100 00100 00100 00100 01110',
'J':'00111 00010 00010 00010 00010 10010 01100','K':'10001 10010 10100 11000 10100 10010 10001','L':'10000 10000 10000 10000 10000 10000 11111',
'M':'10001 11011 10101 10101 10001 10001 10001','N':'10001 10001 11001 10101 10011 10001 10001','O':'01110 10001 10001 10001 10001 10001 01110',
'P':'11110 10001 10001 11110 10000 10000 10000','Q':'01110 10001 10001 10001 10101 10010 01101','R':'11110 10001 10001 11110 10100 10010 10001',
'S':'01111 10000 10000 01110 00001 00001 11110','T':'11111 00100 00100 00100 00100 00100 00100','U':'10001 10001 10001 10001 10001 10001 01110',
'V':'10001 10001 10001 10001 10001 01010 00100','W':'10001 10001 10001 10101 10101 10101 01010','X':'10001 10001 01010 00100 01010 10001 10001',
'Y':'10001 10001 10001 01010 00100 00100 00100','Z':'11111 00001 00010 00100 01000 10000 11111',
'0':'01110 10001 10011 10101 11001 10001 01110','1':'00100 01100 00100 00100 00100 00100 01110','2':'01110 10001 00001 00010 00100 01000 11111',
'3':'11111 00010 00100 00010 00001 10001 01110','4':'00010 00110 01010 10010 11111 00010 00010','5':'11111 10000 11110 00001 00001 10001 01110',
'6':'00110 01000 10000 11110 10001 10001 01110','7':'11111 00001 00010 00100 01000 01000 01000','8':'01110 10001 10001 01110 10001 10001 01110',
'9':'01110 10001 10001 01111 00001 00010 01100','-':'00000 00000 00000 11111 00000 00000 00000','.':'00000 00000 00000 00000 00000 01100 01100',
'/':'00000 00001 00010 00100 01000 10000 00000','+':'00000 00100 00100 11111 00100 00100 00000',"'":'01100 00100 01000 00000 00000 00000 00000',
'#':'01010 01010 11111 01010 11111 01010 01010',':':'00000 01100 01100 00000 01100 01100 00000',' ':'00000 00000 00000 00000 00000 00000 00000',
}
FONT['É'] = FONT['E']
def vfd_text(x, y, text, dot=2.0, gap=0.6, color='var(--aurora-400)', dim=0.07):
    pitch = dot + gap; cw = 5*pitch + 2*pitch
    lit, unlit = [], []
    for i, ch in enumerate(text.upper()):
        rows = FONT.get(ch, FONT[' ']).split()
        ox = x + i*cw
        for r, row in enumerate(rows):
            for c, bit in enumerate(row):
                rect = f'<rect x="{f(ox+c*pitch)}" y="{f(y+r*pitch)}" width="{f(dot)}" height="{f(dot)}" rx=".5"/>'
                (lit if bit == '1' else unlit).append(rect)
    return (f'<g style="fill:{color}" opacity="{dim}">{"".join(unlit)}</g>'
            f'<g style="fill:{color}" filter="url(#vfdGlow)">{"".join(lit)}</g>'), len(text)*cw

def vfd(x, y, w, h, text, dot=2.0, parts='all'):
    """`parts`: 'frame' = the dark window without dots, 'glare' = the reflection over the dots, 'all' = with `text`."""
    th = 7*(dot+0.6)
    frame = (f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="4" fill="#050807" stroke="#000" stroke-width="1.5"/>'
             f'<rect x="{x+3}" y="{y+3}" width="{w-6}" height="{h-6}" rx="2" fill="#0a1714"/>')
    glare = f'<rect x="{x+3}" y="{y+3}" width="{w-6}" height="{f((h-6)*0.4)}" rx="2" fill="#fff" opacity=".05"/>'
    if parts == 'frame':
        return frame
    if parts == 'glare':
        return glare
    body, tw = vfd_text(0, 0, text, dot)
    return frame + f'<g transform="translate({f(x+12)},{f(y+(h-th)/2)})">{body}</g>' + glare


def vfd_layout(x, y, w, h, dot=2.0):
    """Where vfd(x, y, w, h, text, dot) puts its dots: origin of the first character and the dot pitch."""
    th = 7*(dot+0.6)
    return {'rect': [x, y, w, h], 'origin': [x+12, y+(h-th)/2], 'dot': dot, 'gap': 0.6, 'cell_w': 7*(dot+0.6),
            'color': 'var(--aurora-400)', 'dim': 0.07}

# ---------- VU meter (needle drawn upright, rotated: animatable) ----------
def vu(x, y, w, h, v, label, cls='vu', parts='all'):
    """`parts` splits the meter for the plugin export: 'bezel' = the chrome frame, 'face' = the lit dial with its
    scale and label, 'lip' = the dark lip over the needle's foot, 'all' = everything with the needle at `v`."""
    cx, cy, r = x+w/2, y+h+6, h*0.98
    g = []
    if parts in ('all', 'bezel'):
        g.append(f'<rect x="{x-3}" y="{y-3}" width="{w+6}" height="{h+6}" rx="4" fill="url(#chromeLin)"/>')
    if parts == 'bezel':
        return ''.join(g)
    if parts in ('all', 'face'):
        g += [f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="2" style="fill:var(--gear-cream)"/>',
              f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="2" fill="url(#vuLight)"/>']
    cid = f'vuc{int(x)}'
    g.append(f'<clipPath id="{cid}"><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="2"/></clipPath><g clip-path="url(#{cid})">')
    if parts in ('all', 'face'):
        g.append(f'<path d="M{f(pt(cx,cy,r*0.86,-48)[0])} {f(pt(cx,cy,r*0.86,-48)[1])} A{f(r*0.86)} {f(r*0.86)} 0 0 1 {f(pt(cx,cy,r*0.86,48)[0])} {f(pt(cx,cy,r*0.86,48)[1])}" fill="none" stroke="#2a241a" stroke-width=".8"/>')
        g.append(f'<path d="M{f(pt(cx,cy,r*0.86,26)[0])} {f(pt(cx,cy,r*0.86,26)[1])} A{f(r*0.86)} {f(r*0.86)} 0 0 1 {f(pt(cx,cy,r*0.86,48)[0])} {f(pt(cx,cy,r*0.86,48)[1])}" fill="none" stroke="#b3261e" stroke-width="2.4"/>')
        for i in range(11):
            a = -48 + i*96/10; x0,y0 = pt(cx,cy,r*0.86,a); x1,y1 = pt(cx,cy,r*(0.97 if i%5==0 else 0.93),a)
            g.append(f'<line x1="{f(x0)}" y1="{f(y0)}" x2="{f(x1)}" y2="{f(y1)}" stroke="{"#b3261e" if a > 26 else "#2a241a"}" stroke-width="{1.2 if i%5==0 else .8}"/>')
    if parts == 'all':
        a = -48 + v*96
        g.append(f'<g class="{cls}" data-cx="{f(cx)}" data-cy="{f(cy)}" transform="rotate({f(a)} {f(cx)} {f(cy)})">'
                 f'<line x1="{f(cx)}" y1="{f(cy)}" x2="{f(cx)}" y2="{f(cy-r*1.02)}" stroke="#14110c" stroke-width="1.1"/></g>')
    if parts in ('all', 'face'):
        g.append(silk(x+w/2, y+h*0.62, label, 7, '#2a241a', weight=700))
    if parts in ('all', 'lip'):
        sh = h*0.2
        g.append(f'<path d="M{f(x)} {f(y+h)} L{f(x)} {f(y+h-sh*0.35)} Q{f(cx)} {f(y+h-sh*1.5)} {f(x+w)} {f(y+h-sh*0.35)} L{f(x+w)} {f(y+h)} Z" fill="#17130e"/>')
        g.append(f'<path d="M{f(x)} {f(y+h-sh*0.35)} Q{f(cx)} {f(y+h-sh*1.5)} {f(x+w)} {f(y+h-sh*0.35)}" fill="none" stroke="#4a4136" stroke-width=".8"/>')
    g.append('</g>')
    return ''.join(g)


def vu_needle(x, y, w, h):
    """Where the needle of vu(x, y, w, h) turns: pivot (cx, cy), length, and its sweep in degrees (0 = up)."""
    r = h*0.98
    return {'cx': x+w/2, 'cy': y+h+6, 'length': r*1.02, 'from_deg': -48, 'to_deg': 48, 'red_from_deg': 26}

VU_DEF = '<radialGradient id="vuLight" cx="50%" cy="100%" r="90%"><stop offset="0" stop-color="#ffcf8a" stop-opacity=".35"/><stop offset="1" stop-color="#ffcf8a" stop-opacity="0"/></radialGradient>'
DEFS = DEFS.replace('</defs>', VU_DEF + '</defs>')

VU_SCRIPT = '''<script>
(() => {
  const needles = [...document.querySelectorAll('.vu')];
  if (!needles.length) return;
  const reduce = matchMedia('(prefers-reduced-motion: reduce)');
  // VU ballistics: a damped spring. ~300 ms rise, ~1.5 % overshoot (zeta 0.8, wn 16.7 rad/s).
  const WN = 16.7, Z = 0.8;
  const st = needles.map((n, i) => ({ n, cx: n.dataset.cx, cy: n.dataset.cy, p: 0.4, v: 0, env: 0.4, next: 0, gain: i % 2 ? 1.08 : 0.92 }));
  const draw = s => s.n.setAttribute('transform', `rotate(${(-48 + Math.min(1.04, Math.max(-0.02, s.p)) * 96).toFixed(2)} ${s.cx} ${s.cy})`);
  let raf = 0, last = 0;
  function frame(t) {
    const dt = Math.min(0.033, (t - (last || t)) / 1000); last = t;
    for (const s of st) {
      if (t > s.next) { s.env = 0.55 + Math.random() * 0.38; s.next = t + 350 + Math.random() * 900; }   // a new strum
      s.env *= Math.exp(-dt / 0.9);                                                                   // ring-out
      const target = Math.min(1, (0.18 + s.env * 0.8) * s.gain + (Math.random() - 0.5) * 0.03);
      const a = WN * WN * (target - s.p) - 2 * Z * WN * s.v;
      s.v += a * dt; s.p += s.v * dt; draw(s);
    }
    raf = requestAnimationFrame(frame);
  }
  function apply() {
    cancelAnimationFrame(raf); last = 0;
    if (reduce.matches) { st.forEach(s => { s.p = 0.62; draw(s); }); } else { raf = requestAnimationFrame(frame); }
  }
  reduce.addEventListener('change', apply); apply();
})();
</script>'''

# ---------- Amps ----------
def corners(x, y, w, h, s=18):
    g = []
    for cx, cy, rot in ((x, y, 0), (x+w, y, 90), (x+w, y+h, 180), (x, y+h, 270)):
        g.append(f'<g transform="rotate({rot} {cx} {cy})"><path d="M{cx} {cy+s} V{cy+5} Q{cx} {cy} {cx+5} {cy} H{cx+s} L{cx+s} {cy+6} H{cx+6} V{cy+s}Z" fill="url(#chromeLin)" stroke="#2b2e32" stroke-width=".6"/>'
                 f'<circle cx="{cx+4}" cy="{cy+4}" r="1.4" fill="#3a3d41"/></g>')
    return ''.join(g)

def handle(cx, y, w=110):
    return (f'<rect x="{cx-w/2-8}" y="{y-5}" width="16" height="9" rx="2" fill="url(#chromeLin)"/><rect x="{cx+w/2-8}" y="{y-5}" width="16" height="9" rx="2" fill="url(#chromeLin)"/>'
            f'<path d="M{cx-w/2} {y-3} Q{cx-w/2+8} {y-14} {cx-w/2+24} {y-14} H{cx+w/2-24} Q{cx+w/2-8} {y-14} {cx+w/2} {y-3}" fill="none" stroke="url(#leather)" stroke-width="7" stroke-linecap="round"/>')

def tube_glow(x, y, w, h, on=True):
    if not on: return ''
    return ''.join(f'<ellipse cx="{f(x+w*k)}" cy="{f(y+h*0.55)}" rx="{f(w*0.05)}" ry="{f(h*0.32)}" style="fill:var(--ember-500)" opacity=".45" filter="url(#tubeGlow)"/>' for k in (0.38, 0.5, 0.62, 0.74))

def slider_cap(sx, cy):
    return (f'<rect x="{sx-5}" y="{f(cy-3)}" width="10" height="6" rx="1.5" fill="url(#chromeV)" stroke="#222" stroke-width=".4"/>'
            f'<line x1="{sx-4}" y1="{f(cy)}" x2="{sx+4}" y2="{f(cy)}" stroke="#111" stroke-width="1"/>')

def eq_sliders(x, y, vals, h=40, ink='var(--ink-100)', parts='all'):
    """`parts='fixed'` leaves out the caps (the plugin export draws them apart)."""
    g = []
    xs = row(x, 13, len(vals))
    for sx, v in zip(xs, vals):
        g.append(f'<rect x="{sx-1.2}" y="{y}" width="2.4" height="{h}" rx="1.2" fill="#000"/>')
        if parts != 'fixed':
            g.append(slider_cap(sx, y + h - v*h))
    for k in range(5):
        yy = y + k*h/4
        g.append(f'<line x1="{xs[0]-9}" y1="{f(yy)}" x2="{xs[0]-6}" y2="{f(yy)}" style="stroke:{ink}" stroke-width=".7" opacity=".7"/>')
    return ''.join(g)

CHAN_COLORS = ['#5ff2c6', '#ffb14a', '#ff5a3d']

def chan_lamp(cx, cy, i, on):
    """The lamp above channel button i (0, 1, 2): aurora, amber, red."""
    col = CHAN_COLORS[i]
    return ((f'<circle cx="{cx}" cy="{cy}" r="5" fill="{col}" opacity=".6" filter="url(#glow)"/>' if on else '')
            + f'<circle cx="{cx}" cy="{cy}" r="2.4" fill="{col if on else "#2a2420"}"/>')

def chan_buttons(x, y, active=2, ink='var(--ink-100)', parts='all'):
    """`parts='fixed'` leaves out the lamps (the plugin export draws them apart)."""
    g = []
    for i, (bx, lab) in enumerate(zip(row(x, 22, 3), ['I', 'II', 'III'])):
        g.append(f'<rect x="{bx-7}" y="{y-6}" width="14" height="12" rx="2" fill="url(#chromeV)" stroke="#222" stroke-width=".5"/>')
        if parts != 'fixed':
            g.append(chan_lamp(bx, y-16, i, i == active))
        g.append(silk(bx, y+17, lab, 7, ink))
    return ''.join(g)

def amp_forge(x, y, w, h, tag='A', on=True, hover=None, res_eq=False):
    """American high-gain head: diamond-plate front, chrome badge, black panel, three channels, 5-band graphic EQ.
    `res_eq` adds the step-3 controls (rule R33): RES, a smaller seventh chrome knob after MASTER, and the EQ
    mini toggle (labelled above, like POWER) at the left of the sliders. To make room the knob row goes from a
    44 to a 39 px pitch with its tick rings 2 px closer to the caps, and the sliders move 9 px right; the left
    cluster (jewel, POWER, channel buttons) and the input jack do not move. Off, the drawing is the
    design-system mockup."""
    g = [f'<g filter="url(#drop)"><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="7" fill="#161514" filter="url(#tolex)"/></g>']
    g.append(handle(x+w/2, y))
    # diamond plate front
    fx, fy, fw, fh = x+12, y+12, w-24, h*0.44
    g.append(f'<rect x="{fx}" y="{fy}" width="{fw}" height="{f(fh)}" rx="2" fill="url(#diamond)"/>')
    g.append(tube_glow(fx, fy, fw, fh, on))
    g.append(f'<rect x="{fx}" y="{fy}" width="{fw}" height="{f(fh)}" rx="2" fill="url(#bevel)" opacity=".7"/>')
    g.append(f'<rect x="{fx}" y="{fy}" width="{fw}" height="{f(fh)}" rx="2" fill="none" stroke="#7a8087" stroke-width="1.2"/>')
    # raised chrome badge
    bx, by = fx+22, fy+fh/2
    if _gear.OUTLINE:
        g.append('<g filter="url(#dropsm)">' + text_path('FORGE', bx, by+11, 32, 900, 125, italic=True, anchor='start', spacing=.02, style='fill:url(#chromeV);stroke:#2a2d31;stroke-width:.8') + '</g>')
    else:
        g.append(f'<g filter="url(#dropsm)"><text x="{bx}" y="{f(by+11)}" style="font-family:var(--font-display);font-size:32px;font-weight:900;font-style:italic;font-stretch:125%;font-variation-settings:\'wdth\' 125;letter-spacing:.02em;fill:url(#chromeV);stroke:#2a2d31;stroke-width:.8">FORGE</text></g>')
    g.append(f'<path d="M{bx+2} {f(by+18)} H{bx+150}" stroke="url(#chromeV)" stroke-width="2.4" stroke-linecap="round"/>')
    g.append(f'<rect x="{x+w-50}" y="{f(by-11)}" width="22" height="22" rx="4" fill="#0b0c0d" stroke="#7a8087"/>' + silk(x+w-39, by+5, tag, 13, 'var(--ink-100)', weight=800))
    # black control panel
    px, py, pw, ph = x+12, y+h*0.44+20, w-24, h*0.56-30
    g.append(f'<rect x="{px}" y="{f(py)}" width="{pw}" height="{f(ph)}" rx="2" fill="url(#plateBlack)"/>')
    g.append(f'<rect x="{px}" y="{f(py)}" width="{pw}" height="{f(ph)}" rx="2" fill="none" stroke="#3a3f46" stroke-width="1"/>')
    ky = py + ph/2 + 8; ink = 'var(--ink-100)'
    g.append(jewel(px+20, ky, 6.5, on)); g.append(toggle(px+48, ky, True)); g.append(silk(px+48, py+13, 'POWER', 6, ink))
    g.append(chan_buttons(px+84, ky+6, 2))
    ks = [('GAIN',.72),('BASS',.55),('MID',.38),('TREBLE',.62),('PRES',.58),('MASTER',.48)]
    pitch, tick_gap, eq_x = (39, 2, px+437) if res_eq else (44, 4, px+pw-96)
    for i, (kx, (lab, v)) in enumerate(zip(row(px + 158, pitch, len(ks)), ks)):
        g.append(knob(kx, ky, 12.5, v, 'chrome', tick='var(--ink-200)', label=lab, label_color=ink, label_above=True, tick_gap=tick_gap))
        if hover and hover[0] == i:
            g.append(f'<rect x="{f(kx-22)}" y="{f(ky+20)}" width="44" height="18" rx="3" fill="#050608" stroke="#000"/>' + vfd_text(kx-15, ky+24, '7.2', 1.4, 0.5)[0].replace('<g ', f'<g transform="translate(0,0)" ', 1))
    g.append(eq_sliders(eq_x, py+12, [0.7, 0.45, 0.25, 0.5, 0.75], ph-26))
    if res_eq:
        # RES after MASTER, same 3 px between tick rings, label on the same baseline as the big knobs
        g.append(knob(px+389, ky, 9, .5, 'chrome', tick='var(--ink-200)', label='RES', label_color=ink,
                      label_above=True, tick_gap=tick_gap, label_y=ky-12.5-9))
        # EQ: 6 px clear of RES's ticks and of the slider scale (toggle body r 5.5)
        g.append(minitoggle(px+416, ky, True, label='EQ')); g.append(silk(px+416, py+13, 'EQ', 6, ink))
    g.append(f'<g>{jack_nut(px+pw-16, ky)}<circle cx="{px+pw-16}" cy="{ky}" r="5" fill="url(#chromeLin)"/><circle cx="{px+pw-16}" cy="{ky}" r="2.3" fill="#050505"/></g>')
    g.append(corners(x, y, w, h))
    return ''.join(g), (px+pw-16, ky)

FORGE_BADGE = (28, 32, 162, 40)     # x, y, w, h in the head: a click there changes the amp

def forge_glow_mask(x, y, w, h, tag='A'):
    """Black silhouettes of what amp_forge draws over its tube glow (plate frame, raised badge with its shadow,
    tag, control panel). The plugin export masks the glow image with them so the glow stays behind.
    The badge's underline is left out: its gradient stroke has a zero-height box, so no renderer paints it."""
    fx, fy, fw, fh = x+12, y+12, w-24, h*0.44
    bx, by = fx+22, fy+fh/2
    px, py, pw, ph = x+12, y+h*0.44+20, w-24, h*0.56-30
    badge = text_path('FORGE', bx, by+11, 32, 900, 125, italic=True, anchor='start', spacing=.02, style='fill:#000;stroke:#000;stroke-width:.8')
    return (f'<rect x="{fx}" y="{fy}" width="{fw}" height="{f(fh)}" rx="2" fill="none" stroke="#000" stroke-width="1.2"/>'
            f'<g filter="url(#dropsm)">{badge}</g>'
            f'<rect x="{x+w-50}" y="{f(by-11)}" width="22" height="22" rx="4" fill="#000" stroke="#000"/>'
            f'<rect x="{px}" y="{f(py)}" width="{pw}" height="{f(ph)}" rx="2" fill="#000"/>')

def amp_sovereign(x, y, w, h, tag='B', on=True):
    """British head: piping, salt-and-pepper grille, cream script logo, brushed gold panel, two inputs, power and standby."""
    g = [f'<g filter="url(#drop)"><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="7" fill="#151413" filter="url(#tolex)"/></g>']
    g.append(handle(x+w/2, y))
    fx, fy, fw, fh = x+12, y+12, w-24, h*0.48
    g.append(f'<rect x="{fx}" y="{fy}" width="{fw}" height="{f(fh)}" rx="3" fill="url(#saltpepper)"/>')
    g.append(tube_glow(fx, fy, fw, fh, on))
    g.append(f'<rect x="{fx-3}" y="{fy-3}" width="{fw+6}" height="{f(fh+6)}" rx="5" fill="none" style="stroke:var(--gear-cream)" stroke-width="2.2"/>')
    # script logo (raised cream plastic)
    lx, ly = fx+30, fy+fh/2+13
    if _gear.OUTLINE:
        g.append('<g filter="url(#dropsm)">' + text_path('Sovereign', lx, ly, 38, 800, 88, italic=True, anchor='start', style='fill:var(--gear-cream);stroke:#5a5040;stroke-width:.6') + '</g>')
    else:
        g.append(f'<g filter="url(#dropsm)"><text x="{lx}" y="{f(ly)}" style="font-family:var(--font-display);font-size:38px;font-weight:800;font-style:italic;font-stretch:88%;font-variation-settings:\'wdth\' 88;fill:var(--gear-cream);stroke:#5a5040;stroke-width:.6">Sovereign</text></g>')
    g.append(f'<path d="M{lx+4} {f(ly+7)} C {lx+60} {f(ly+16)}, {lx+140} {f(ly+2)}, {lx+196} {f(ly+9)}" fill="none" style="stroke:var(--gear-cream)" stroke-width="3" stroke-linecap="round" filter="url(#dropsm)"/>')
    g.append(f'<rect x="{x+w-50}" y="{f(fy+fh/2-11)}" width="22" height="22" rx="4" fill="#0b0c0d" style="stroke:var(--gear-cream)"/>' + silk(x+w-39, fy+fh/2+5, tag, 13, 'var(--gear-cream)', weight=800))
    # gold panel
    px, py, pw, ph = x+12, y+h*0.48+20, w-24, h*0.52-30
    g.append(f'<rect x="{px}" y="{f(py)}" width="{pw}" height="{f(ph)}" rx="2" fill="url(#goldPanel)" filter="url(#brushed)"/>')
    g.append(f'<rect x="{px}" y="{f(py)}" width="{pw}" height="{f(ph)}" rx="2" fill="none" stroke="#6e5626" stroke-width="1"/>')
    ky = py + ph/2 + 7; ink = '#2a1f0c'
    g.append(jewel(px+22, ky, 7.5, on))
    g.append(toggle(px+56, ky, True)); g.append(silk(px+56, py+12, 'POWER', 6, ink))
    g.append(toggle(px+96, ky, True)); g.append(silk(px+96, py+12, 'STANDBY', 6, ink))
    ks = [('PRESENCE',.55),('BASS',.5),('MIDDLE',.7),('TREBLE',.65),('MASTER',.5),('GAIN',.6)]
    for i, (lab, v) in enumerate(ks):
        g.append(knob(px+150 + i*48, ky, 13, v, 'gold', tick=ink, label=lab, label_color=ink, label_above=True))
    for i, lab in enumerate(['I', 'II']):
        jx = px + pw - 52 + i*30
        g.append(f'<circle cx="{jx}" cy="{ky}" r="6" fill="url(#chromeLin)"/><circle cx="{jx}" cy="{ky}" r="2.6" fill="#050505"/>' + silk(jx, py+12, lab, 7, ink))
    g.append(corners(x, y, w, h))
    return ''.join(g), (px+pw-22, ky)

def mic(tx, ty, angle=-18, scale=1.0):
    """Dynamic instrument mic, side view; (tx, ty) is the tip of its grille, body extends to the right."""
    s = scale
    body = (f'<path d="M0 -6 Q-2 0 0 6 L26 9 L26 -9 Z" fill="url(#mesh)" stroke="#0b0c0d" stroke-width="1"/>'
            f'<path d="M2 -5 L24 -8" stroke="#fff" stroke-opacity=".18" stroke-width="1.2"/>'
            f'<rect x="26" y="-9.5" width="5" height="19" rx="1.5" fill="url(#chromeV)"/>'
            f'<rect x="31" y="-7.5" width="66" height="15" rx="3" fill="url(#micBody)"/>'
            f'<rect x="33" y="-6" width="62" height="2" rx="1" fill="#fff" opacity=".14"/>'
            f'<rect x="97" y="-6.5" width="9" height="13" rx="2" fill="url(#chromeV)"/>'
            f'<rect x="58" y="-10" width="12" height="20" rx="2" fill="#1a1b1e" stroke="#000" stroke-width=".6"/>'
            f'<circle cx="64" cy="0" r="3" fill="url(#chrome)"/>')
    stand = f'<path d="M{tx} {ty}" />'
    return (f'<g filter="url(#drop)" transform="translate({tx},{ty}) rotate({angle}) scale({s})">{body}</g>')

def cab(x, y, w, h, kind, mic_at=(0.3, 0.5)):
    g = [f'<g filter="url(#drop)"><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="7" fill="#151413" filter="url(#tolex)"/></g>']
    gx, gy, gw, gh = x+14, y+12, w-28, h-24
    fill = 'url(#saltpepper)' if kind == 'sovereign' else 'url(#grilleBlack)'
    cid = f'cab{int(x)}x{int(y)}'
    g.append(f'<clipPath id="{cid}"><rect x="{gx}" y="{gy}" width="{gw}" height="{gh}" rx="3"/></clipPath><g clip-path="url(#{cid})">')
    g.append(f'<rect x="{gx}" y="{gy}" width="{gw}" height="{gh}" fill="{fill}"/>')
    r = min(gw/4*0.82, 70)
    for i in range(2):
        cx = gx + gw*(2*i+1)/4; cy = gy + r + 10
        g.append(f'<circle cx="{f(cx)}" cy="{f(cy)}" r="{f(r)}" fill="url(#cone)"/>')
    g.append('</g>')
    if kind == 'sovereign':
        g.append(f'<rect x="{gx-3}" y="{gy-3}" width="{gw+6}" height="{gh+6}" rx="5" fill="none" style="stroke:var(--gear-cream)" stroke-width="2.2"/>')
    else:
        g.append(f'<rect x="{gx}" y="{gy}" width="{gw}" height="{gh}" rx="3" fill="none" stroke="#7a8087" stroke-width="1.2"/>')
    g.append(corners(x, y, w, h))
    # mic aimed at the first speaker
    sx = gx + gw/4 + (mic_at[0]-0.5)*r; sy = gy + r + 10 + (mic_at[1]-0.5)*r*0.6
    g.append(f'<circle cx="{f(sx)}" cy="{f(sy)}" r="22" style="fill:var(--ember-500)" opacity=".0"/>')
    g.append(f'<path d="M{f(sx+70)} {f(sy-10)} L{f(sx+150)} {f(y+h+40)}" stroke="#202226" stroke-width="5" stroke-linecap="round"/>')
    g.append(mic(sx, sy, -12))
    return ''.join(g)

# ---------- Rack ----------
def rack_unit(x, y, w, h, name, knobs, disp=None, jewel_on=True, toggles=()):
    g = [f'<g filter="url(#drop)"><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="3" fill="url(#steelPanel)" filter="url(#brushed)"/></g>']
    g.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="3" fill="url(#bevel)" opacity=".6"/>')
    for ex in (x, x+w-26):
        g.append(f'<rect x="{ex}" y="{y}" width="26" height="{h}" rx="3" fill="url(#chromeLin)" opacity=".9"/>')
        for ey in (y+h*0.28, y+h*0.72):
            g.append(f'<rect x="{ex+7}" y="{f(ey-3)}" width="12" height="6" rx="3" fill="#0b0c0d"/>')
    g.append(silk(x+40, y+h/2+5, name, 15, 'var(--ink-100)', weight=800, stretch=125, anchor='start', spacing=0.04))
    if disp: g.append(vfd(x+180, y+h/2-12, 86, 24, disp, 1.8))
    ctrls = [('k', lab, v) for lab, v in knobs] + [('t', lab, up) for lab, up in toggles]
    x0, x1 = x+330, x+w-130; step = (x1-x0)/max(1, len(ctrls)-1)
    for i, (kind, lab, v) in enumerate(ctrls):
        cx = x0 + i*step
        if kind == 'k': g.append(knob(cx, y+h/2+5, 12, v, 'black', label=lab, label_color='var(--ink-200)', label_above=True))
        else: g.append(toggle(cx, y+h/2+5, v)); g.append(silk(cx, y+h/2-12, lab, 7.5, 'var(--ink-200)'))
    g.append(jewel(x+w-52, y+h/2, 6, jewel_on))
    return ''.join(g)

# ---------- Boréal logo pieces ----------
def mark(cx, cy, r, ring='var(--ink-100)', night='var(--bg-200)'):
    """The Boréal mark: an amp knob seen from above. Tick ring = the scale, an aurora arc inside,
    the pointer is a spruce, the pilot light is an ember dot."""
    g = [f'<circle cx="{cx}" cy="{cy}" r="{r}" style="fill:{night}"/>']
    for i in range(11):
        a = ang(i/10); x0,y0 = pt(cx,cy,r*0.86,a); x1,y1 = pt(cx,cy,r*0.98,a)
        g.append(f'<line x1="{f(x0)}" y1="{f(y0)}" x2="{f(x1)}" y2="{f(y1)}" style="stroke:{ring}" stroke-width="{f(max(1,r*0.05))}" stroke-linecap="round"/>')
    a0, a1 = -75, 75; rr = r*0.62
    p0 = pt(cx, cy, rr, a0); p1 = pt(cx, cy, rr, a1)
    g.append(f'<path d="M{f(p0[0])} {f(p0[1])} A{f(rr)} {f(rr)} 0 0 1 {f(p1[0])} {f(p1[1])}" fill="none" style="stroke:var(--aurora-400)" stroke-width="{f(r*0.11)}" stroke-linecap="round"/>')
    # spruce pointer (three stacked tiers), pointing at 1 o'clock
    t = f'M0 {-r*0.72} L{r*0.13} {-r*0.48} L{r*0.07} {-r*0.48} L{r*0.2} {-r*0.24} L{r*0.1} {-r*0.24} L{r*0.26} {0} L{-r*0.26} 0 L{-r*0.1} {-r*0.24} L{-r*0.2} {-r*0.24} L{-r*0.07} {-r*0.48} L{-r*0.13} {-r*0.48}Z'
    g.append(f'<g transform="translate({cx},{f(cy+r*0.28)})"><path d="{t}" style="fill:{ring}"/><rect x="{f(-r*0.04)}" y="0" width="{f(r*0.08)}" height="{f(r*0.12)}" style="fill:{ring}"/></g>')
    g.append(f'<circle cx="{f(cx+r*0.42)}" cy="{f(cy+r*0.42)}" r="{f(r*0.08)}" style="fill:var(--ember-500)"/>')
    return ''.join(g)

def wordmark(x, y, size, color='var(--ink-100)', accent='var(--ember-500)'):
    """BORÉAL in Archivo Expanded Black; the acute accent is replaced by a short ember stroke."""
    label = (text_path('BOREAL', x, y, size, 900, 125, anchor='start', spacing=.04, style=f'fill:{color}') if _gear.OUTLINE else
             f'<text x="{x}" y="{y}" style="font-family:var(--font-display);font-size:{size}px;font-weight:900;font-stretch:125%;font-variation-settings:\'wdth\' 125;letter-spacing:.04em;fill:{color}">BOREAL</text>')
    return (label +
            f'<path d="M{f(x+size*3.30)} {f(y-size*0.86)} L{f(x+size*3.62)} {f(y-size*1.04)}" style="stroke:{accent}" stroke-width="{f(size*0.12)}" stroke-linecap="round"/>')

from logo4 import LOGO_DEFS, logo_script, icon_tree
DEFS = DEFS.replace('</defs>', LOGO_DEFS + '</defs>')

from logo5 import DEFS5, logo_a1, icon5
DEFS = DEFS.replace('</defs>', DEFS5 + '</defs>')

from logo6 import icon6
from logo5 import logo_a2

DEFS = DEFS.replace('</defs>', kit.DEFS + '</defs>')
