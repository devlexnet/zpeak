"""Draw Zpeak's source icons: a waveform glyph. Run from the repo root."""
from PIL import Image, ImageDraw

BARS = [0.35, 0.7, 1.0, 0.7, 0.35]  # relative bar heights


def bars(draw, size, box, color):
    x0, y0, x1, y1 = box
    n = len(BARS)
    slot = (x1 - x0) / n
    width = slot * 0.55
    mid = (y0 + y1) / 2
    for i, h in enumerate(BARS):
        cx = x0 + slot * (i + 0.5)
        half = (y1 - y0) * h / 2
        draw.rounded_rectangle(
            [cx - width / 2, mid - half, cx + width / 2, mid + half],
            radius=width / 2,
            fill=color,
        )


app = Image.new("RGBA", (1024, 1024), (0, 0, 0, 0))
d = ImageDraw.Draw(app)
d.rounded_rectangle([64, 64, 960, 960], radius=200, fill=(32, 34, 48, 255))
bars(d, 1024, (240, 300, 784, 724), (120, 200, 255, 255))
app.save("src-tauri/icons/app-icon.png")

# Tray: black on transparent; macOS recolours it as a template image.
tray = Image.new("RGBA", (44, 44), (0, 0, 0, 0))
bars(ImageDraw.Draw(tray), 44, (6, 8, 38, 36), (0, 0, 0, 255))
tray.save("src-tauri/icons/tray.png")
