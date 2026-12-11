#!/usr/bin/env python3
"""Generate GPhoto app icon assets (full + adaptive foreground) as SVG + 1024px PNG."""
import math, os, subprocess

OUT = "/workspace/GPhoto/assets"
os.makedirs(OUT, exist_ok=True)

CX = CY = 512.0
R = 250.0          # aperture ring radius
SW = 78.0          # ring stroke width
GAP_A = 2.0        # ring gap lower terminal (deg)
ACC_A = 280.0      # accent arc start (deg)
ACC_B = 318.0      # accent arc end (deg) -> gap from 318..362

def pt(r, deg):
    a = math.radians(deg)
    return (CX + r * math.cos(a), CY + r * math.sin(a))

def f(v):
    s = f"{v:.2f}".rstrip("0").rstrip(".")
    return s if s else "0"

def arc(r, a0, a1, stroke, width):
    x0, y0 = pt(r, a0)
    x1, y1 = pt(r, a1)
    span = (a1 - a0) % 360
    large = 1 if span > 180 else 0
    # theta increases -> clockwise on screen (y down) -> svg sweep-flag = 1
    sweep = 1 if ((a1 - a0) % 360) < 180 or a1 > a0 else 0
    sweep = 1 if a1 > a0 else 0
    return (f'  <path d="M {f(x0)} {f(y0)} A {f(r)} {f(r)} 0 {large} {sweep} {f(x1)} {f(y1)}" '
            f'fill="none" stroke="{stroke}" stroke-width="{f(width)}" stroke-linecap="round"/>')

# ---------- aperture blades ----------
BR = 196.0

def build_blades(span_deg):
    out = []
    for k in range(6):
        a0 = k * 60.0
        out.append((pt(BR, a0), pt(BR, a0 + span_deg)))
    return out

def inter(l1, l2):
    (x1, y1), (x2, y2) = l1
    (x3, y3), (x4, y4) = l2
    den = (x1 - x2) * (y3 - y4) - (y1 - y2) * (x3 - x4)
    if abs(den) < 1e-9:
        return None
    t = ((x1 - x3) * (y3 - y4) - (y1 - y3) * (x3 - x4)) / den
    return (x1 + t * (x2 - x1), y1 + t * (y2 - y1))

def apex_radius(blades):
    pts = []
    for k in range(6):
        p = inter(blades[k], blades[(k + 1) % 6])
        if p:
            pts.append(p)
    if not pts:
        return 0.0, pts
    r = sum(math.hypot(x - CX, y - CY) for x, y in pts) / len(pts)
    return r, pts

# tune blade span so the iris opening hexagon lands near radius 118
best = None
for s10 in range(300, 1450, 5):
    s = s10 / 10.0
    b = build_blades(s)
    r, pts = apex_radius(b)
    if best is None or abs(r - 118) < abs(best[0] - 118):
        best = (r, s, b, pts)
APEX_R, SPAN, blades, apex = best

defs = """  <defs>
    <radialGradient id="gIndigo" cx="50%" cy="30%" r="70%">
      <stop offset="0%" stop-color="#6366F1" stop-opacity="0.26"/>
      <stop offset="55%" stop-color="#4F46E5" stop-opacity="0.08"/>
      <stop offset="100%" stop-color="#4F46E5" stop-opacity="0"/>
    </radialGradient>
    <radialGradient id="gCyan" cx="88%" cy="92%" r="58%">
      <stop offset="0%" stop-color="#22D3EE" stop-opacity="0.20"/>
      <stop offset="100%" stop-color="#22D3EE" stop-opacity="0"/>
    </radialGradient>
    <linearGradient id="gBar" x1="0%" y1="50%" x2="100%" y2="50%">
      <stop offset="0%" stop-color="#6366F1"/>
      <stop offset="52%" stop-color="#4EA8F5"/>
      <stop offset="100%" stop-color="#22D3EE"/>
    </linearGradient>
    <linearGradient id="gArc" x1="10%" y1="100%" x2="90%" y2="0%">
      <stop offset="0%" stop-color="#6366F1"/>
      <stop offset="100%" stop-color="#22D3EE"/>
    </linearGradient>
    <radialGradient id="gLens" cx="36%" cy="30%" r="72%">
      <stop offset="0%" stop-color="#22D3EE" stop-opacity="0.60"/>
      <stop offset="50%" stop-color="#4F46E5" stop-opacity="0.26"/>
      <stop offset="100%" stop-color="#0B0D12" stop-opacity="0.95"/>
    </radialGradient>
    <linearGradient id="gBlade" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="#FFFFFF" stop-opacity="0.24"/>
      <stop offset="100%" stop-color="#FFFFFF" stop-opacity="0.06"/>
    </linearGradient>
  </defs>"""

def emblem(scale=None):
    s = []
    s.append(f'  <circle cx="{f(CX)}" cy="{f(CY)}" r="209" fill="#141824"/>')
    for (p, q) in blades:
        s.append(f'  <line x1="{f(p[0])}" y1="{f(p[1])}" x2="{f(q[0])}" y2="{f(q[1])}" '
                 f'stroke="url(#gBlade)" stroke-width="11" stroke-linecap="round"/>')
    if apex:
        pts = " ".join(f"{f(x)},{f(y)}" for x, y in apex)
        s.append(f'  <polygon points="{pts}" fill="#07080C" stroke="#FFFFFF" stroke-opacity="0.18" stroke-width="4"/>')
    s.append(f'  <circle cx="{f(CX)}" cy="{f(CY)}" r="40" fill="url(#gLens)"/>')
    s.append(f'  <circle cx="{f(CX - 12)}" cy="{f(CY - 13)}" r="9" fill="#FFFFFF" fill-opacity="0.62"/>')
    s.append(arc(R, GAP_A, ACC_A, "#FFFFFF", SW))
    s.append(arc(R, ACC_A, ACC_B, "url(#gArc)", SW))
    s.append(f'  <rect x="566" y="{f(CY - SW / 2)}" width="196" height="{f(SW)}" rx="{f(SW / 2)}" fill="url(#gBar)"/>')
    body = "\n".join(s)
    if scale:
        body = (f'  <g transform="translate({f(CX)} {f(CY)}) scale({f(scale)}) translate({f(-CX)} {f(-CY)})">\n'
                + body + "\n  </g>")
    return body

svg_full = f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024" role="img" aria-label="GPhoto">
{defs}
  <rect width="1024" height="1024" fill="#0B0D12"/>
  <rect width="1024" height="1024" fill="url(#gIndigo)"/>
  <rect width="1024" height="1024" fill="url(#gCyan)"/>
{emblem()}
</svg>
"""

svg_fg = f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="1024" height="1024">
{defs}
{emblem(0.64)}
</svg>
"""

open(f"{OUT}/app-icon.svg", "w").write(svg_full)
open(f"{OUT}/app-icon-foreground.svg", "w").write(svg_fg)

for src, dst in ((f"{OUT}/app-icon.svg", f"{OUT}/app-icon.png"),
                 (f"{OUT}/app-icon-foreground.svg", f"{OUT}/app-icon-foreground.png")):
    subprocess.run(["rsvg-convert", "-w", "1024", "-h", "1024", "-o", dst, src], check=True)

from PIL import Image
print("full:", Image.open(f"{OUT}/app-icon.png").size)
print("fg  :", Image.open(f"{OUT}/app-icon-foreground.png").size)
print(f"blade span={SPAN} apex_radius={APEX_R:.1f}")
