from pathlib import Path
from PIL import Image

base = Path(r"D:\图书工具集\Windows清理\rust\assets")
sources = {
    "wechat": Path(r"C:\Users\dayinji\Documents\xwechat_files\wxid_5yytslc9vhs121_96b5\temp\RWTemp\2026-12\28a1b7cb3fa472317fdf9817bc29cc7e.jpg"),
    "alipay": Path(r"C:\Users\dayinji\Documents\xwechat_files\wxid_5yytslc9vhs121_96b5\temp\RWTemp\2026-12\9e20f478899dc29eb19741386f9343c8\ad19c016d71b160fb46e694ee8180500.jpg"),
}

# 关于窗口里每码显示宽度 240px，位图与控件同尺寸（静态位图控件不缩放）
target_w = 240
for name, src in sources.items():
    if not src.exists():
        print("MISSING", name, src)
        continue
    im = Image.open(src).convert("RGB")
    h = round(im.height * target_w / im.width)
    im = im.resize((target_w, h), Image.Resampling.LANCZOS)
    out = base / (name + "_donate.bmp")
    im.save(out, format="BMP")
    print(name, "src", src.name, "->", out.name, im.size, out.stat().st_size)
