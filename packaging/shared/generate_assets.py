#!/usr/bin/env python3
"""Generate Windows .ico and NSIS Modern UI 2 .bmp assets from assets/branding/logo.png."""

from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[2]
LOGO_PATH = ROOT / "assets" / "branding" / "logo.png"
WINDOWS_ASSETS_DIR = ROOT / "packaging" / "assets" / "windows"


def build_ico(logo: Image.Image, out_path: Path) -> None:
    # Pad gently so the icon does not touch Windows tile edges.
    canvas = Image.new("RGBA", (256, 256), (0, 0, 0, 0))
    scaled = logo.resize((224, 224), Image.Resampling.LANCZOS)
    canvas.paste(scaled, (16, 16), scaled)
    sizes = [(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
    canvas.save(out_path, format="ICO", sizes=sizes)


def build_wizard_bmp(logo: Image.Image, out_path: Path) -> None:
    # NSIS MUI_WELCOMEFINISHPAGE_BITMAP: 164x314, 24-bit RGB BMP
    w, h = 164, 314
    bg = Image.new("RGB", (w, h), (18, 22, 29))
    draw = ImageDraw.Draw(bg)
    # Subtle vertical accent stripe on the right edge matching the mint logo
    draw.rectangle([w - 3, 0, w - 1, h], fill=(46, 213, 159))
    draw.rectangle([0, 0, w - 4, 52], fill=(24, 29, 38))

    icon = logo.resize((96, 96), Image.Resampling.LANCZOS)
    bg.paste(icon, ((w - 96) // 2, 72), icon)
    bg.save(out_path, format="BMP")


def build_header_bmp(logo: Image.Image, out_path: Path) -> None:
    # NSIS MUI_HEADERIMAGE_BITMAP: 150x57, 24-bit RGB BMP
    w, h = 150, 57
    bg = Image.new("RGB", (w, h), (22, 25, 32))
    draw = ImageDraw.Draw(bg)
    draw.line([(0, h - 1), (w, h - 1)], fill=(46, 213, 159), width=1)

    icon = logo.resize((40, 40), Image.Resampling.LANCZOS)
    bg.paste(icon, (w - 48, (h - 40) // 2), icon)
    bg.save(out_path, format="BMP")


def main() -> None:
    WINDOWS_ASSETS_DIR.mkdir(parents=True, exist_ok=True)
    logo = Image.open(LOGO_PATH).convert("RGBA")
    build_ico(logo, WINDOWS_ASSETS_DIR / "gtasa.ico")
    build_wizard_bmp(logo, WINDOWS_ASSETS_DIR / "wizard.bmp")
    build_header_bmp(logo, WINDOWS_ASSETS_DIR / "header.bmp")
    print(f"Generated gtasa.ico, wizard.bmp, header.bmp in {WINDOWS_ASSETS_DIR}")


if __name__ == "__main__":
    main()
