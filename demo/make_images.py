#!/usr/bin/env python3
"""Draws the demo organization's pictures: avatars, team pictures and the chart shared in a chat.

They are SVG drawn here and rendered to PNG with headless Chrome, so nothing is downloaded and
every picture is ours to publish. Run it after changing the people in org.json:

    python3 demo/make_images.py
"""

import json
import pathlib
import subprocess
import tempfile

DEMO = pathlib.Path(__file__).resolve().parent
CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"

# Per person: background, shirt, skin, hair colour, hair style
LOOKS = {
    "sam":   ("#5B6CF0", "#1F2A44", "#E0AC88", "#2B1B14", "short"),
    "mara":  ("#E0531F", "#2E2E3A", "#C68863", "#1A1110", "long"),
    "jon":   ("#2EC4B6", "#24324A", "#F1C7A5", "#D8B26E", "side"),
    "aiko":  ("#F06A8E", "#3B2F4A", "#F3D2B8", "#111111", "bob"),
    "dev":   ("#F2A93B", "#1E3A34", "#A86E4A", "#15100E", "short"),
    "nia":   ("#B07CF7", "#3A2440", "#7A4A30", "#120C0A", "curly"),
    "tomas": ("#4F9BFF", "#2C2C2C", "#D9A57F", "#3A2618", "beard"),
    "priya": ("#5FBF6F", "#2A2F4F", "#B97F5A", "#1B1210", "bun"),
    "lena":  ("#FFB86B", "#34405A", "#F5D6C0", "#C9853A", "long"),
    "kofi":  ("#3FB8AF", "#2B2B3B", "#6B4229", "#0F0B09", "buzz"),
    "elif":  ("#E86F9A", "#2D3440", "#E2B594", "#4A2A1C", "bob"),
    "ben":   ("#8892A6", "#3A3A3A", "#F0C8A8", "#8A5A35", "side"),
}

HAIR = {
    "short": '<path d="M62 88c0-30 18-46 34-46s36 14 36 44c-6-12-18-20-36-20s-28 8-34 22z" fill="{h}"/>',
    "side":  '<path d="M60 92c-2-32 16-50 38-50 22 0 36 16 34 46-10-18-30-22-46-16-10 4-18 10-26 20z" fill="{h}"/>',
    "buzz":  '<path d="M64 86c2-26 16-40 32-40s32 12 34 40c-8-10-20-16-34-16s-24 6-32 16z" fill="{h}"/>',
    "long":  '<path d="M56 96c-4-36 14-56 40-56s44 20 40 56l4 60h-18l-4-56c-6-16-16-22-22-22s-20 8-24 22l-2 56H52z" fill="{h}"/>',
    "bob":   '<path d="M56 104c-4-40 14-62 40-62s44 22 40 62l-6 14-4-40c-10-10-20-14-30-14s-22 4-30 14l-4 40z" fill="{h}"/>',
    "curly": ''.join(f'<circle cx="{x}" cy="{y}" r="15" fill="{{h}}"/>' for x, y in
                     [(68, 70), (84, 56), (100, 52), (116, 58), (128, 72), (62, 88), (132, 90), (64, 104), (130, 106)]),
    "bun":   '<circle cx="96" cy="34" r="14" fill="{h}"/><path d="M62 92c0-30 16-46 34-46s34 16 34 46c-8-14-20-20-34-20s-26 6-34 20z" fill="{h}"/>',
    "beard": '<path d="M62 88c0-30 18-46 34-46s36 14 36 44c-6-12-18-20-36-20s-28 8-34 22z" fill="{h}"/>'
             '<path d="M70 102c4 22 14 30 26 30s22-8 26-30c-6 8-14 10-26 10s-20-2-26-10z" fill="{h}"/>',
}


def avatar(bg, shirt, skin, hair, style):
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 192 192" width="192" height="192">
  <defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1">
    <stop offset="0" stop-color="{bg}"/><stop offset="1" stop-color="{bg}" stop-opacity=".72"/></linearGradient></defs>
  <rect width="192" height="192" fill="url(#g)"/>
  <path d="M28 192c4-34 30-52 68-52s64 18 68 52z" fill="{shirt}"/>
  <rect x="84" y="112" width="24" height="30" rx="10" fill="{skin}"/>
  <path d="M84 132h24l-12 14z" fill="#000" opacity=".12"/>
  <ellipse cx="96" cy="92" rx="32" ry="38" fill="{skin}"/>
  {HAIR[style].format(h=hair)}
</svg>'''


TEAMS = {
    "platform": ("#5B6CF0", '<path d="M96 52l52 26-52 26-52-26z" fill="#fff"/><path d="M44 100l52 26 52-26" fill="none" stroke="#fff" stroke-width="10" stroke-linejoin="round" opacity=".8"/><path d="M44 122l52 26 52-26" fill="none" stroke="#fff" stroke-width="10" stroke-linejoin="round" opacity=".6"/>'),
    "design":   ("#F06A8E", '<circle cx="96" cy="96" r="44" fill="none" stroke="#fff" stroke-width="12"/><circle cx="96" cy="96" r="14" fill="#fff"/>'),
    "halyard":  ("#E0531F", '<path d="M100 40v100l-56-6z" fill="#fff"/><path d="M108 56l40 76h-40z" fill="#fff" opacity=".75"/><path d="M40 146h112l-14 16H54z" fill="#fff"/>'),
}


def team(bg, glyph):
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 192 192" width="192" height="192">
  <rect width="192" height="192" fill="{bg}"/>{glyph}</svg>'''


def latency_chart():
    # p95 latency in ms over 24 hours; the fix ships at hour 15
    import math, random
    random.seed(7)
    points = []
    for i in range(97):
        t = i / 4
        base = 420 if t < 15 else 140
        if 14 <= t < 15.5:
            base = 420 - (t - 14) / 1.5 * 280
        wobble = 35 * math.sin(i / 3) + random.uniform(-30, 30)
        spike = 260 if i in (22, 38, 51) else 0
        points.append(max(90, base + wobble + spike))
    W, H, L, R, T, B = 1200, 560, 90, 40, 96, 70
    x = lambda i: L + i / 96 * (W - L - R)
    y = lambda v: T + (1 - v / 800) * (H - T - B)
    line = " ".join(f"{'M' if i == 0 else 'L'}{x(i):.1f},{y(v):.1f}" for i, v in enumerate(points))
    area = line + f" L{x(96):.1f},{y(0):.1f} L{x(0):.1f},{y(0):.1f} Z"
    grid = "".join(
        f'<line x1="{L}" x2="{W - R}" y1="{y(v):.1f}" y2="{y(v):.1f}" stroke="#2F3542"/>'
        f'<text x="{L - 14}" y="{y(v) + 7:.1f}" text-anchor="end">{v}</text>' for v in (0, 200, 400, 600, 800))
    hours = "".join(f'<text x="{x(h * 4):.1f}" y="{H - 28}" text-anchor="middle">{h:02d}:00</text>' for h in range(0, 25, 4))
    deploy = x(60)
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}"
  font-family="Inter, -apple-system, Helvetica, sans-serif" font-size="22" fill="#8B93A7">
  <defs><linearGradient id="a" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#4F9BFF" stop-opacity=".45"/><stop offset="1" stop-color="#4F9BFF" stop-opacity="0"/></linearGradient></defs>
  <rect width="{W}" height="{H}" rx="18" fill="#161A22"/>
  <text x="{L - 50}" y="54" font-size="30" font-weight="600" fill="#E8ECF4">Gateway p95 latency</text>
  <text x="{W - R}" y="54" text-anchor="end" fill="#5FBF6F" font-weight="600">−67% since 15:00</text>
  {grid}{hours}
  <path d="{area}" fill="url(#a)"/>
  <path d="{line}" fill="none" stroke="#4F9BFF" stroke-width="4" stroke-linejoin="round"/>
  <line x1="{deploy:.1f}" x2="{deploy:.1f}" y1="{T}" y2="{y(0):.1f}" stroke="#F2A93B" stroke-width="3" stroke-dasharray="8 8"/>
  <rect x="{deploy + 12:.1f}" y="{T}" width="190" height="40" rx="8" fill="#F2A93B"/>
  <text x="{deploy + 26:.1f}" y="{T + 28}" fill="#1B1A1A" font-weight="600">reconnect fix</text>
</svg>'''


def render(svg, out, width, height):
    with tempfile.TemporaryDirectory() as tmp:
        page = pathlib.Path(tmp) / "page.html"
        page.write_text(f'<html><body style="margin:0;background:transparent">{svg}</body></html>')
        subprocess.run([CHROME, "--headless=new", "--hide-scrollbars", "--default-background-color=00000000",
                        f"--window-size={width},{height}", f"--screenshot={out}", page.as_uri()],
                       check=True, capture_output=True)
    print("Drew", out.relative_to(DEMO))


def main():
    org = json.loads((DEMO / "org.json").read_text())
    (DEMO / "avatars").mkdir(exist_ok=True)
    (DEMO / "images").mkdir(exist_ok=True)
    for person in org["people"]:
        render(avatar(*LOOKS[person["id"]]), DEMO / "avatars" / f"{person['id']}.png", 192, 192)
    for key, (bg, glyph) in TEAMS.items():
        render(team(bg, glyph), DEMO / "avatars" / f"team-{key}.png", 192, 192)
    render(latency_chart(), DEMO / "images" / "latency.png", 1200, 560)


if __name__ == "__main__":
    main()
