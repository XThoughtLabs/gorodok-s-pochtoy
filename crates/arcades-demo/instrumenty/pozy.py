"""Готовит позы героев для аркад: уменьшает части и складывает их в куклы игры.

Запуск: pozy.py ПАПКА_ИСХОДНИКОВ ПАПКА_ASSETS_ARCADES [поза ...]

Каждая поза становится папкой `pozy/<герой>-<поза>` с `kukla.json` в том же
формате, что у героев в `assets/geroi` (`crates/kit/src/puppet.rs`), поэтому
рисует её тот же код. Уменьшение тоже то же: в 4 раза, по сетке холста.
Исходники не меняются. Нужны Pillow и numpy.
"""

import json
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image

from kartinki import chistye_kraya

ISHODNIKI = Path(sys.argv[1])
KUDA = Path(sys.argv[2])
TOLKO = set(sys.argv[3:])
# Во сколько раз части меньше исходных: холст 2048 становится холстом 512.
K = 4

# Папка позы: герой, поза, движения, точка опоры (между ступнями) на исходном
# холсте. У поз на холсте прежней куклы опора та же, что у неё: герой не
# сдвинется, когда сменит позу.
POZY = {
    "enot-s-leykoy": ("enot", "s-leykoy", ["stoit-s-leykoy", "idyot-s-leykoy", "polivaet"], (922, 1988)),
    "yozh-krutit-klyuch": ("yozh", "krutit-klyuch", ["krutit-klyuch"], (950, 1960)),
    "kot-tyanetsya": ("kot", "tyanetsya", ["tyanetsya"], (918, 1952)),
    "drakonchik-derzhitsya": ("drakonchik", "derzhitsya", ["derzhitsya"], (980, 1984)),
    "lenivets-na-chetyryoh": ("lenivets", "na-chetyryoh", ["na-chetyryoh"], (900, 1730)),
    "lenivets-lezet-v-krovat": ("lenivets", "lezet-v-krovat", ["lezet-v-krovat"], (680, 1925)),
    "belka-oy": ("belka", "oy", ["oy"], (920, 1980)),
}
# Части, которые в игре рисуются и отдельно от героя, движением
# `<движение>-<слой>`: пальцы поверх борта корзины и ключ, когда ёж его отпустил.
# Последнее: видны ли эти части и в самом движении.
SLOI = {
    "drakonchik-derzhitsya": ("paltsy", ["palcy_l", "palcy_r"], False),
    "yozh-krutit-klyuch": ("odin", ["klyuch_sterzhen", "klyuch_ruchka"], True),
}
# Слово в порядке рисования, на месте которого у дракончика стоит борт корзины.
BORT = "bort"
# Прозрачная голова: с ней рисуют слой без героя.
PUSTO = "pusto"


def pokoy(kadr, morgaet):
    """Две секунды покоя в позе кадра: герой чуть дышит и один раз моргает."""
    frames = []
    for i in range(24):
        poza = {k: dict(v) for k, v in kadr["pose"].items()}
        vdoh = math.sin(i * math.tau / 24)
        poza.setdefault("telo", {})["sy"] = chislo(1 + 0.005 * vdoh)
        golova = poza.setdefault("golova", {})
        golova["rot"] = chislo(golova.get("rot", 0) + 0.8 * vdoh)
        frames.append(kadr | {"face": morgaet if i in (15, 16) else kadr["face"], "pose": poza})
    return {"loop": True, "frames": frames}


def umenshit_po_setke(im, x, y):
    """То же, что `shrink` в crates/tools/src/pixels.rs: части сходятся как прежде."""
    ox, oy = x // K, y // K
    w = -(-(x + im.width) // K) - ox
    h = -(-(y + im.height) // K) - oy
    a = np.zeros((h * K, w * K, 4), np.float64)
    a[y - oy * K :, x - ox * K :][: im.height, : im.width] = np.asarray(im)
    a[..., :3] *= a[..., 3:]
    summa = a.reshape(h, K, w, K, 4).sum((1, 3))
    alfa = summa[..., 3:]
    rgb = np.divide(summa[..., :3], alfa, out=np.zeros_like(summa[..., :3]), where=alfa > 0)
    mal = np.zeros((h + 2, w + 2, 4), np.uint8)
    mal[1:-1, 1:-1] = np.dstack([rgb, alfa / (K * K)]).round().clip(0, 255)
    # Прозрачным точкам у края нужен цвет соседей, иначе край темнеет.
    return chistye_kraya(Image.fromarray(mal, "RGBA"), kray=0, purpur=999), ox - 1, oy - 1


def chislo(v):
    v = round(float(v), 3)
    return int(v) if v == int(v) else v


def poza_kadra(kadr, gnyozda):
    itog = {}
    for gnezdo in gnyozda:
        p = kadr.get(gnezdo, {})
        kratko = {
            k: chislo(p[k] / (K if k in ("dx", "dy") else 1))
            for k in ("dx", "dy", "rot", "sx", "sy")
            if k in p and chislo(p[k]) != (1 if k in ("sx", "sy") else 0)
        }
        if kratko:
            itog[gnezdo] = kratko
    return itog


def sdelat(papka, geroy, poza, dvizheniya, opora):
    otkuda = ISHODNIKI / "geroi" / geroy / "pozy"
    opisanie = json.loads((otkuda / poza / f"{geroy}-{poza}-kukla.json").read_text("utf-8"))
    chasti = opisanie["chasti"]
    vse = json.loads((otkuda / f"{geroy}-pozy-animacii.json").read_text("utf-8"))
    kadry = {d: vse["animations"][d] for d in dvizheniya}

    # Порядок рисования у всех кадров один, различаются только головы.
    def golova(imya):
        return imya.startswith("golova")

    # У енота порядок записан один раз, а голову называет лицо кадра.
    for d in kadry.values():
        for k in d["frames"]:
            if "poryadok" not in k:
                k["poryadok"] = [n.replace("*", k["face"]) for n in opisanie["poryadok"]]

    obrazets, golovy = None, []
    for d in kadry.values():
        for k in d["frames"]:
            bez_golovy = [None if golova(n) else n for n in k["poryadok"]]
            assert obrazets in (None, bez_golovy), f"{papka}: у кадров разный порядок частей"
            obrazets = bez_golovy
            golovy += [n for n in k["poryadok"] if golova(n) and n not in golovy]
    poryadok = [n for m in obrazets for n in (golovy if m is None else [m])]
    if BORT in poryadok:
        poryadok.remove(BORT)
    sloy, v_sloe, vezde = SLOI.get(papka, (None, [], True))

    kuda = KUDA / "pozy" / papka
    kuda.mkdir(parents=True, exist_ok=True)
    for f in kuda.iterdir():
        f.unlink()
    parts, ramka, ves = [], [9999, 9999, 0, 0], 0
    for imya in poryadok:
        c = chasti[imya]
        im = Image.open(otkuda / poza / c["fayl"]).convert("RGBA")
        if "/kukla/" in c["fayl"]:
            # Часть прежней куклы: у её краёв остался пурпурный фон.
            im = chistye_kraya(im, kray=3)
        mal, x, y = umenshit_po_setke(im, c["x"], c["y"])
        mal.save(kuda / f"{imya}.png", optimize=True)
        ves += (kuda / f"{imya}.png").stat().st_size
        chast = {
            "name": imya,
            "file": f"{imya}.png",
            "x": x,
            "y": y,
            "w": mal.width,
            "h": mal.height,
            "pivot": [chislo(v / K) for v in c["os_vrashcheniya"]],
            "slot": c["slot"],
        }
        if c["roditel"]:
            chast["parent"] = poryadok.index(c["roditel"])
        if golova(imya):
            chast["face"] = imya
        elif sloy:
            chast["prop"] = sloy if imya in v_sloe else geroy
        parts.append(chast)
        ramka = [
            min(ramka[0], x + 1),
            min(ramka[1], y + 1),
            max(ramka[2], x + mal.width - 1),
            max(ramka[3], y + mal.height - 1),
        ]

    if sloy:
        Image.new("RGBA", (1, 1)).save(kuda / f"{PUSTO}.png")
        pusto = {"name": PUSTO, "file": f"{PUSTO}.png", "x": 0, "y": 0, "w": 1, "h": 1}
        parts.append(pusto | {"pivot": [0, 0], "slot": PUSTO, "face": PUSTO})

    gnyozda = list(dict.fromkeys(p["slot"] for p in parts))
    animations = {}
    for d, a in kadry.items():
        frames = [
            {"face": next(n for n in k["poryadok"] if golova(n)), "pose": poza_kadra(k, gnyozda)}
            for k in a["frames"]
        ]
        if sloy:
            animations[f"{d}-{sloy}"] = {
                "loop": a["loop"],
                "frames": [k | {"face": PUSTO, "props": [sloy]} for k in frames],
            }
            frames = [k | {"props": [geroy, sloy] if vezde else [geroy]} for k in frames]
        animations[d] = {"loop": a["loop"], "frames": frames}
    if papka == "yozh-krutit-klyuch":
        animations["derzhit-klyuch"] = pokoy(animations["krutit-klyuch"]["frames"][0], "golova_morgaet")
    kukla = {
        "canvas": [2048 // K] * 2,
        "anchor": [chislo(v / K) for v in opora],
        "bounds": [ramka[0], ramka[1], ramka[2] - ramka[0], ramka[3] - ramka[1]],
        "fps": vse["fps"],
        "parts": parts,
        "animations": animations,
    }
    (kuda / "kukla.json").write_text(json.dumps(kukla, ensure_ascii=False, separators=(",", ":")) + "\n", "utf-8")
    print(f"pozy/{papka}: {len(parts)} частей, {ves // 1024} КБ, движения {', '.join(animations)}")


if __name__ == "__main__":
    for papka, (geroy, poza, dvizheniya, opora) in POZY.items():
        if not TOLKO or papka in TOLKO:
            sdelat(papka, geroy, poza, dvizheniya, opora)
