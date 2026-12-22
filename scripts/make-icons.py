"""Draw Zpeak's source icons: the Console's name-plate Z with speed lines.
Run from the repo root, then `pnpm tauri icon src-tauri/icons/app-icon.png`."""
from PIL import Image, ImageDraw

SCALE = 8  # draw large, then downsample for smooth edges

# The Z and its speed lines in the Console's 120×64 plate artwork (console.html).
Z = [(34, 6), (100, 6), (96, 16), (50, 48), (94, 48), (90, 58), (22, 58), (26, 48), (72, 16), (30, 16)]
LINES = [((6, 18), (26, 18)), ((2, 26), (20, 26)), ((10, 34), (24, 34)), ((4, 42), (14, 42))]

CAP = (217, 212, 200, 255)  # the Console's key-cap cream


def glyph(draw, x, y, unit, color, line_width, lines=LINES):
    """The plate's Z at (x, y), one artwork unit = `unit` pixels."""
    draw.polygon([(x + px * unit, y + py * unit) for px, py in Z], fill=color)
    w = line_width * unit
    for (ax, ay), (bx, by) in lines:
        a = (x + ax * unit, y + ay * unit)
        b = (x + bx * unit, y + by * unit)
        draw.line([a, b], fill=color, width=round(w))
        for cx, cy in (a, b):  # round caps
            draw.ellipse([cx - w / 2, cy - w / 2, cx + w / 2, cy + w / 2], fill=color)


def render(size, draw_fn):
    big = Image.new("RGBA", (size * SCALE, size * SCALE), (0, 0, 0, 0))
    draw_fn(ImageDraw.Draw(big), SCALE)
    return big.resize((size, size), Image.LANCZOS)


def plate(d, s):
    """The Console's name plate: a dark plate in a metal rim, with four screws."""
    d.rounded_rectangle([64 * s, 64 * s, 960 * s, 960 * s], radius=190 * s, fill=(138, 133, 124, 255))
    d.rounded_rectangle([96 * s, 96 * s, 928 * s, 928 * s], radius=160 * s, fill=(30, 29, 27, 255))
    for cx, cy in ((190, 190), (834, 190), (190, 834), (834, 834)):
        r = 22
        d.ellipse([(cx - r) * s, (cy - r) * s, (cx + r) * s, (cy + r) * s], fill=(70, 68, 63, 255))
        d.line([((cx - 14) * s, (cy + 10) * s), ((cx + 14) * s, (cy - 10) * s)], fill=(22, 21, 19, 255), width=5 * s)
    unit = 6.6
    glyph(d, (512 - 56 * unit) * s, (512 - 32 * unit) * s, unit * s, CAP, 2.5)


render(1024, plate).save("src-tauri/icons/app-icon.png")

# Tray: black on transparent; macOS recolours it as a template image. Thicker
# speed lines, or they vanish at menu-bar size.
render(44, lambda d, s: glyph(d, 0.5 * s, 8.5 * s, 0.36 * s, (0, 0, 0, 255), 5)).save("src-tauri/icons/tray.png")

# Off: the same Z, struck through, with a clear edge so the stroke reads against it.
def off(d, s):
    glyph(d, 0.5 * s, 8.5 * s, 0.36 * s, (0, 0, 0, 255), 5)
    for width, color in ((8, (0, 0, 0, 0)), (3, (0, 0, 0, 255))):
        d.line([(9 * s, 4 * s), (35 * s, 36 * s)], fill=color, width=round(width * s))


render(44, off).save("src-tauri/icons/tray-off.png")

# Tray states (SPEC → Tray icon), a few frames each, cycled by tray.rs.
# Speaking: the speed lines pulse like a level meter, each a step behind the one above.
LEVELS = [1.0, 0.55, 0.8, 0.35]
for frame in range(4):
    lines = []
    for i, ((ax, ay), (bx, by)) in enumerate(LINES):
        level = LEVELS[(i + frame) % len(LEVELS)]
        lines.append(((bx - (bx - ax) * level, ay), (bx, by)))
    render(44, lambda d, s, lines=lines: glyph(d, 0.5 * s, 8.5 * s, 0.36 * s, (0, 0, 0, 255), 5, lines)).save(
        f"src-tauri/icons/tray-speaking-{frame}.png"
    )

# Working: the speed lines give way to dots that fill in one by one, like "...".
DOTS = [(5, 34), (15, 34), (25, 34)]
for frame in range(4):
    def working(d, s, frame=frame):
        unit = 0.36 * s
        x, y = 0.5 * s, 8.5 * s
        glyph(d, x, y, unit, (0, 0, 0, 255), 5, lines=[])
        for i, (cx, cy) in enumerate(DOTS):
            r = (3.6 if i < frame else 1.8) * unit
            d.ellipse([x + cx * unit - r, y + cy * unit - r, x + cx * unit + r, y + cy * unit + r], fill=(0, 0, 0, 255))
    render(44, working).save(f"src-tauri/icons/tray-working-{frame}.png")
