"""Draw Zpeak's source icons: a Z sending out sound waves. Run from the repo root."""
import math

from PIL import Image, ImageDraw

SCALE = 8  # draw large, then downsample for smooth edges


def glyph(draw, box, z_color, wave_color):
    """A Z on the left of `box` with two wave arcs to its right."""
    x0, y0, x1, y1 = box
    h = y1 - y0
    w = h * 0.2  # stroke width
    zx0, zx1 = x0, x0 + h * 0.78
    k = w * 1.45  # horizontal width of the diagonal
    draw.polygon(
        [
            (zx0, y0), (zx1, y0), (zx1, y0 + w), (zx0 + k, y1 - w), (zx1, y1 - w),
            (zx1, y1), (zx0, y1), (zx0, y1 - w), (zx1 - k, y0 + w), (zx0, y0 + w),
        ],
        fill=z_color,
    )
    # Arcs centred left of the Z's right edge, like waves leaving a speaker.
    cx, cy = zx1 - h * 0.12, (y0 + y1) / 2
    stroke = w * 0.8
    for r in (h * 0.42, h * 0.68):
        if cx + r + stroke / 2 > x1 + 0.5:
            break
        draw.arc([cx - r, cy - r, cx + r, cy + r], -42, 42, fill=wave_color, width=round(stroke))
        for a in (-42, 42):  # round caps
            ex = cx + (r - stroke / 2) * math.cos(math.radians(a))
            ey = cy + (r - stroke / 2) * math.sin(math.radians(a))
            draw.ellipse([ex - stroke / 2, ey - stroke / 2, ex + stroke / 2, ey + stroke / 2], fill=wave_color)


def render(size, draw_fn):
    big = Image.new("RGBA", (size * SCALE, size * SCALE), (0, 0, 0, 0))
    draw_fn(ImageDraw.Draw(big), SCALE)
    return big.resize((size, size), Image.LANCZOS)


def app_icon(d, s):
    d.rounded_rectangle([64 * s, 64 * s, 960 * s, 960 * s], radius=200 * s, fill=(32, 34, 48, 255))
    glyph(d, (228 * s, 312 * s, 818 * s, 712 * s), (240, 242, 250, 255), (120, 200, 255, 255))


render(1024, app_icon).save("src-tauri/icons/app-icon.png")

# Tray: black on transparent; macOS recolours it as a template image.
render(44, lambda d, s: glyph(d, (3 * s, 10 * s, 42 * s, 34 * s), (0, 0, 0, 255), (0, 0, 0, 255))).save(
    "src-tauri/icons/tray.png"
)
