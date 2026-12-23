"""Draws the program icon. Needs Pillow: `python assets/make_icon.py`.

A voucher with a check mark. Original drawing: no Steam or BoursoBank logo.

Writes `icon.png` for the window, and `icon.res` for the programs themselves.
"""

import struct
from io import BytesIO
from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).parent
SIZE = 1024
BACKGROUND = "#1e64be"
PAPER = "#ffffff"
CHECK = "#16a34a"
CLEAR = (0, 0, 0, 0)


def draw(small: bool) -> Image.Image:
    """Small sizes get a straight, larger voucher without the fine details."""
    image = Image.new("RGBA", (SIZE, SIZE), CLEAR)
    ImageDraw.Draw(image).rounded_rectangle((0, 0, SIZE - 1, SIZE - 1), 210, BACKGROUND)

    voucher = Image.new("RGBA", (SIZE, SIZE), CLEAR)
    pen = ImageDraw.Draw(voucher)
    left, right = (70, 954) if small else (120, 904)
    top, bottom = (220, 804) if small else (270, 754)
    pen.rounded_rectangle((left, top, right, bottom), 70, PAPER)

    # Round notches on both sides, as on a ticket.
    notch = 95 if small else 72
    for x in (left, right):
        pen.ellipse((x - notch, 512 - notch, x + notch, 512 + notch), CLEAR)

    if small:
        mark, width = [(300, 520), (455, 670), (735, 365)], 130
    else:
        mark, width = [(300, 520), (405, 622), (595, 410)], 84
        for y in range(top + 40, bottom - 40, 72):
            pen.rounded_rectangle((716, y, 736, y + 40), 10, BACKGROUND)
    pen.line(mark, CHECK, width, joint="curve")
    for x, y in (mark[0], mark[-1]):
        r = width / 2
        pen.ellipse((x - r, y - r, x + r, y + r), CHECK)

    if not small:
        voucher = voucher.rotate(12, Image.Resampling.BICUBIC)
    image.alpha_composite(voucher)
    return image


def resource(kind: int, number: int, data: bytes) -> bytes:
    """Format: https://learn.microsoft.com/windows/win32/menurc/resourceheader"""
    header = struct.pack("<IIHHHH16x", len(data), 32, 0xFFFF, kind, 0xFFFF, number)
    return header + data + bytes(-len(data) % 4)


def resource_file(ico: bytes) -> bytes:
    """Converts an `.ico` file to the format that linkers read."""
    icon, group_icon = 3, 14
    count = struct.unpack_from("<H", ico, 4)[0]
    entries, group = [], ico[:6]
    for number in range(1, count + 1):
        start = 6 + 16 * (number - 1)
        size, offset = struct.unpack_from("<II", ico, start + 8)
        entries.append(resource(icon, number, ico[offset : offset + size]))
        # The group repeats the `.ico` directory, with numbers instead of offsets.
        group += ico[start : start + 12] + struct.pack("<H", number)
    # A resource file starts with an empty entry.
    return resource(0, 0, b"") + b"".join(entries) + resource(group_icon, 1, group)


def main() -> None:
    large, small = draw(small=False), draw(small=True)
    frames = [
        (small if size <= 32 else large).resize((size, size), Image.Resampling.LANCZOS)
        for size in (16, 20, 24, 32, 48, 64, 128, 256)
    ]
    frames[-1].save(HERE / "icon.png", optimize=True)
    ico = BytesIO()
    frames[-1].save(
        ico,
        format="ICO",
        sizes=[frame.size for frame in frames],
        append_images=frames[:-1],
    )
    (HERE / "icon.res").write_bytes(resource_file(ico.getvalue()))


if __name__ == "__main__":
    main()
