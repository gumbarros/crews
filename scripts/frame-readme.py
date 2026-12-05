#!/usr/bin/env python3
"""Turns the demo build's raw screenshots into the README's images.

    scripts/frame-readme.py <shots folder> <output folder>

Each picture is an HTML page laid out here and rendered with headless Chrome: the hero banner
(icon, name and the app window), every feature shot in a macOS window frame, and the themes
mosaic.
scripts/shoot-readme.sh takes the screenshots and runs this.
"""

import pathlib
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
SCALE = 2  # Rendered for 2x screens; the README shows them at half their pixel size
SHOT_RATIO = 830 / 1240  # Height to width of the window in the shots, see src/demo/shoot.rs

FONTS = "".join(
    f'@font-face{{font-family:Inter;font-weight:{weight};font-style:{style};'
    f'src:url("{(ROOT / "resources" / f"CrewsInter-{name}.ttf").as_uri()}")}}'
    for name, weight, style in [("Regular", 400, "normal"), ("Bold", 700, "normal")]
)

HERO = {"bg": "#131316", "ink": "#F4F4F6", "mute": "#A4A6B4", "glow": "rgba(91,108,240,.55)",
        "warm": "rgba(224,83,31,.28)", "accent": "#6A78F2", "chip": "rgba(255,255,255,.07)", "edge": "rgba(255,255,255,.12)"}

# macOS draws these over the app's top bar; the screenshot holds only the app's own pixels
WINDOW_CSS = """
.win{position:relative;border-radius:12px;overflow:hidden;box-shadow:0 0 0 1px rgba(0,0,0,.35),
  0 30px 80px rgba(0,0,0,.35),0 10px 24px rgba(0,0,0,.25)}
.win img{display:block;width:100%}
.win .lights{position:absolute;display:flex}
.win .lights i{border-radius:50%;background:#FF5F57;box-shadow:inset 0 0 0 .5px rgba(0,0,0,.2)}
.win .lights i:nth-child(2){background:#FEBC2E}.win .lights i:nth-child(3){background:#28C840}
"""


def window(shot, width):
    # The buttons where macOS puts them, in the window's points (12 wide, 8 apart, centred 16 down)
    k = width / 1240
    light = f"width:{12 * k:.2f}px;height:{12 * k:.2f}px"
    return (f'<div class="win" style="width:{width}px;border-radius:{max(6, 12 * k):.1f}px"><img src="{shot.as_uri()}">'
            f'<div class="lights" style="left:{8 * k:.2f}px;top:{10 * k:.2f}px;gap:{8 * k:.2f}px">'
            f'<i style="{light}"></i><i style="{light}"></i><i style="{light}"></i></div></div>')


def page(body, css, width, height, background="transparent"):
    return (f'<!DOCTYPE html><html><head><meta charset="utf-8"><style>{FONTS}'
            f'*{{box-sizing:border-box}}html,body{{margin:0;width:{width}px;height:{height}px;overflow:hidden;'
            f'background:{background};font-family:Inter,sans-serif}}{WINDOW_CSS}{css}</style></head>'
            f'<body>{body}</body></html>')


def render(html, out, width, height):
    with tempfile.TemporaryDirectory() as tmp:
        source = pathlib.Path(tmp) / "page.html"
        source.write_text(html)
        subprocess.run([CHROME, "--headless=new", "--hide-scrollbars", "--allow-file-access-from-files",
                        "--default-background-color=00000000", f"--force-device-scale-factor={SCALE}",
                        f"--window-size={width},{height}", f"--screenshot={out}", source.as_uri()],
                       check=True, capture_output=True)
    print("Framed", out.name)


# Measured once with both apps open on the same Mac, Crews in demo mode; see the README
def memory_row(app, kind, megabytes, label, longest=1230, width=270):
    bar = max(6, round(width * megabytes / longest))
    return (f'<div class="row {kind}"><span class="app">{app}</span>'
            f'<span class="bar"><i style="width:{bar}px"></i><b>{label}</b></span></div>')


def hero(shots, out):
    t = HERO
    icon = (ROOT / "resources" / "macos" / "icon.svg").as_uri()
    css = f"""
    body{{background:radial-gradient(60% 80% at 82% 18%,{t['glow']},transparent 70%),
      radial-gradient(40% 60% at 60% 110%,{t['warm']},transparent 70%),{t['bg']};color:{t['ink']}}}
    .text{{position:absolute;left:72px;top:0;bottom:0;width:430px;display:flex;flex-direction:column;justify-content:center}}
    .name{{display:flex;align-items:center;gap:20px}}
    .name img{{width:84px;height:84px}}
    h1{{font-size:84px;line-height:1;margin:0;letter-spacing:-.03em;font-weight:700}}
    p{{font-size:23px;line-height:1.4;color:{t['mute']};margin:22px 0 28px}}
    .chips{{display:flex;flex-wrap:wrap;gap:10px}}
    .chips span{{font-size:16px;padding:7px 14px;border-radius:99px;background:{t['chip']};
      box-shadow:inset 0 0 0 1px {t['edge']}}}
    .mem{{margin:0 0 30px;width:430px}}
    .mem h2{{font-size:23px;line-height:1.2;font-weight:700;margin:0 0 14px}}
    .mem h2 em{{font-style:normal;color:{t['accent']}}}
    .mem .row{{display:grid;grid-template-columns:70px 1fr;align-items:center;gap:12px;margin-bottom:10px}}
    .mem .app{{font-size:19px}}
    .mem .bar{{display:flex;align-items:center;gap:12px;font-size:19px;font-weight:700;color:{t['mute']}}}
    .mem .bar i{{height:20px;border-radius:5px;background:rgba(255,255,255,.2)}}
    .mem .crews i{{background:{t['accent']}}}
    .mem .crews b{{color:{t['ink']}}}
    .stage{{position:absolute;left:560px;top:70px;perspective:1800px}}
    .stage .win{{transform:rotateY(-13deg) rotateX(3deg);transform-origin:left center}}
    """
    body = f"""<div class="text"><div class="name"><img src="{icon}"><h1>Crews</h1></div>
      <p>A native, lightweight client for Microsoft Teams, written in Rust.</p>
      <div class="mem"><h2><em>11× less memory</em> than Teams</h2>
        {memory_row("Crews", "crews", 110, "110 MB")}{memory_row("Teams", "teams", 1230, "1.2 GB")}</div>
      <div class="chips"><span>Native, no web view</span><span>Keyboard first</span>
      <span>Eight themes</span></div></div>
      <div class="stage">{window(shots / "chat.png", 900)}</div>"""
    render(page(body, css, 1280, 640), out, 1280, 640)


def framed(shot, out):
    # The window at 760 css px wide, with room around it for its shadow
    width, pad = 760, 36
    height = round(width * SHOT_RATIO) + 2 * pad + 20
    css = f".wrap{{padding:{pad}px {pad}px {pad + 20}px}}"
    render(page(f'<div class="wrap">{window(shot, width)}</div>', css, width + 2 * pad, height), out,
           width + 2 * pad, height)


def mosaic(shots, out):
    names = ["crews-dark", "graphite", "midnight", "nord", "ember", "high-contrast", "paper", "sand"]
    labels = ["Crews Dark", "Graphite", "Midnight", "Nord", "Ember", "High Contrast", "Paper", "Sand"]
    tile = 380
    css = f"""
    .grid{{display:grid;grid-template-columns:repeat(4,{tile}px);gap:28px 24px;padding:28px}}
    figure{{margin:0}}
    figcaption{{font-size:15px;color:#8B8D99;margin-top:10px;text-align:center}}
    """
    figures = "".join(f'<figure>{window(shots / f"theme-{n}.png", tile)}<figcaption>{label}</figcaption></figure>'
                      for n, label in zip(names, labels))
    width = 4 * tile + 3 * 24 + 56
    height = 2 * (round(tile * SHOT_RATIO) + 36) + 28 + 56
    render(page(f'<div class="grid">{figures}</div>', css, width, height), out, width, height)


def main():
    shots, out = (pathlib.Path(arg).resolve() for arg in sys.argv[1:3])
    out.mkdir(parents=True, exist_ok=True)
    hero(shots, out / "hero.png")
    for shot in sorted(shots.glob("*.png")):
        if not shot.name.startswith("theme-"):
            framed(shot, out / shot.name)
    mosaic(shots, out / "themes.png")


if __name__ == "__main__":
    main()
