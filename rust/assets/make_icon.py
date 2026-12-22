"""生成 Windows 清理工具的现代风格扫帚图标（ICO + PNG 预览）。"""

from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

SIZE = 1024
OUT = Path(__file__).resolve().parent
TRANSPARENT = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))


def rounded_mask() -> Image.Image:
    mask = Image.new("L", (SIZE, SIZE), 0)
    draw = ImageDraw.Draw(mask)
    draw.rounded_rectangle((36, 36, SIZE - 36, SIZE - 36), radius=214, fill=255)
    return mask


def background() -> Image.Image:
    """蓝青微渐变圆角底，现代扁平风格。"""
    grad = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 255))
    draw = ImageDraw.Draw(grad)
    top = (49, 46, 129)
    bottom = (109, 40, 217)
    for y in range(SIZE):
        t = y / (SIZE - 1)
        color = tuple(int(top[i] * (1 - t) + bottom[i] * t) for i in range(3)) + (255,)
        draw.line((0, y, SIZE, y), fill=color)

    mask = rounded_mask()
    base = Image.composite(grad, TRANSPARENT, mask)

    # 左上角柔光
    glow = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    gd.ellipse((-180, -260, 540, 380), fill=(255, 255, 255, 58))
    glow = glow.filter(ImageFilter.GaussianBlur(70))
    base = Image.alpha_composite(base, Image.composite(glow, TRANSPARENT, mask))

    # 右下角青色魔法光晕，增加层次
    aura = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    ad = ImageDraw.Draw(aura)
    ad.ellipse((540, 600, 1160, 1220), fill=(34, 211, 238, 52))
    aura = aura.filter(ImageFilter.GaussianBlur(80))
    base = Image.alpha_composite(base, Image.composite(aura, TRANSPARENT, mask))
    return base


def draw_broom_local() -> Image.Image:
    """水平绘制扫帚，随后整体斜向旋转 45 度。"""
    img = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)

    # 发光刷毛（深琥珀外缘 + 魔法金核心）
    d.polygon(
        [(326, 452), (126, 382), (70, 512), (126, 642), (326, 572)],
        fill=(180, 83, 9, 255),
    )
    d.polygon(
        [(322, 474), (140, 416), (92, 512), (140, 608), (322, 550)],
        fill=(253, 224, 71, 255),
    )
    d.polygon(
        [(314, 492), (158, 444), (116, 512), (158, 580), (314, 532)],
        fill=(254, 240, 150, 235),
    )
    for end_y in (430, 470, 512, 554, 594):
        d.line((292, 512, 112, end_y), fill=(146, 64, 6, 185), width=7)

    # 金色箍环
    d.rounded_rectangle((286, 438, 372, 586), radius=20, fill=(251, 191, 36, 255))
    d.rounded_rectangle((286, 438, 372, 586), radius=20, outline=(180, 83, 9, 255), width=5)
    d.line((300, 460, 300, 564), fill=(255, 240, 150, 235), width=6)

    # 深色魔法手柄 + 金色握把环
    d.rounded_rectangle((360, 476, 810, 548), radius=36, fill=(30, 41, 59, 255))
    d.rounded_rectangle((360, 476, 810, 548), radius=36, outline=(15, 23, 42, 255), width=6)
    d.rounded_rectangle((392, 488, 770, 506), radius=9, fill=(71, 85, 105, 220))
    d.rounded_rectangle((760, 462, 838, 562), radius=32, fill=(15, 23, 42, 255))
    d.rounded_rectangle((778, 482, 818, 500), radius=9, fill=(251, 191, 36, 255))

    return img.rotate(45, resample=Image.Resampling.BICUBIC, expand=False, center=(SIZE / 2, SIZE / 2))


def add_sparkles(img: Image.Image) -> Image.Image:
    # 淡青色魔法轨迹（柔化后叠加）
    trail = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    td = ImageDraw.Draw(trail)
    td.arc((120, 180, 920, 940), start=205, end=258, fill=(165, 243, 252, 120), width=14)
    trail = trail.filter(ImageFilter.GaussianBlur(18))
    img = Image.alpha_composite(img, Image.composite(trail, TRANSPARENT, rounded_mask()))

    d = ImageDraw.Draw(img)
    stars = [
        (806, 196, 18, (255, 255, 255, 235)),
        (856, 278, 11, (165, 243, 252, 230)),
        (738, 150, 10, (255, 255, 255, 220)),
        (884, 178, 7, (165, 243, 252, 220)),
        (208, 802, 13, (253, 224, 71, 235)),
        (164, 716, 8, (255, 255, 255, 215)),
        (286, 872, 9, (165, 243, 252, 215)),
    ]
    for x, y, r, color in stars:
        d.ellipse((x - r / 3, y - r / 3, x + r / 3, y + r / 3), fill=color)
        d.polygon(
            [(x, y - r), (x + r / 4, y - r / 4), (x + r, y), (x + r / 4, y + r / 4),
             (x, y + r), (x - r / 4, y + r / 4), (x - r, y), (x - r / 4, y - r / 4)],
            fill=color,
        )
    return img


def main() -> None:
    base = background()
    broom = draw_broom_local()

    shadow_alpha = broom.getchannel("A").filter(ImageFilter.GaussianBlur(20))
    shadow_alpha = shadow_alpha.point(lambda a: int(a * 0.22))
    shadow = Image.new("RGBA", (SIZE, SIZE), (5, 18, 40, 0))
    shadow.putalpha(shadow_alpha)
    shadow = ImageChops.offset(shadow, 0, 24)
    shadow = Image.composite(shadow, TRANSPARENT, rounded_mask())

    # 扫帚背后的金色魔法辉光
    glow_alpha = broom.getchannel("A").filter(ImageFilter.GaussianBlur(34))
    glow_alpha = glow_alpha.point(lambda a: int(a * 0.48))
    glow = Image.new("RGBA", (SIZE, SIZE), (253, 224, 71, 0))
    glow.putalpha(glow_alpha)
    glow = Image.composite(glow, TRANSPARENT, rounded_mask())

    base = Image.alpha_composite(base, shadow)
    base = Image.alpha_composite(base, glow)
    base = Image.alpha_composite(base, broom)
    base = add_sparkles(base)

    icon = base.resize((256, 256), Image.Resampling.LANCZOS)
    icon.save(OUT / "broom.png")
    icon.resize((512, 512), Image.Resampling.LANCZOS).save(OUT / "broom-preview.png")
    icon.save(
        OUT / "broom.ico",
        format="ICO",
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )
    print(f"generated: {OUT / 'broom.ico'}")


if __name__ == "__main__":
    main()
