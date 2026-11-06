"""Draw Zpeak's source icons: the Console's name-plate Z with speed lines.
Run from the repo root, then `pnpm tauri icon src-tauri/icons/app-icon.png`."""
from PIL import Image, ImageDraw

SCALE = 8  # draw large, then downsample for smooth edges

# The Z and its speed lines in the Console's 120×64 plate artwork (console.html).
Z = [(34, 6), (100, 6), (96, 16), (50, 48), (94, 48), (90, 58), (22, 58), (26, 48), (72, 16), (30, 16)]
LINES = [((6, 18), (26, 18)), ((2, 26), (20, 26)), ((10, 34), (24, 34)), ((4, 42), (14, 42))]

CAP = (217, 212, 200, 255)  # the Console's key-cap cream


def glyph(draw, x, y, unit, color, line_width):
    """The plate's Z at (x, y), one artwork unit = `unit` pixels."""
    draw.polygon([(x + px * unit, y + py * unit) for px, py in Z], fill=color)
    w = line_width * unit
    for (ax, ay), (bx, by) in LINES:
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
