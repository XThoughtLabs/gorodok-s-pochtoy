"""Готовит картинки аркад: вырезает, чистит края, уменьшает до размера в игре.

Запуск: kartinki.py ПАПКА_ИСХОДНИКОВ ПАПКА_ASSETS_ARCADES [аркада ...]

Исходники крупные и в репозиторий не кладутся, здесь остаётся только способ
их подготовки. Нужны Pillow и numpy.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter

ISHODNIKI = Path(sys.argv[1])
KUDA = Path(sys.argv[2])
TOLKO = set(sys.argv[3:])


def otkryt(put):
    return Image.open(ISHODNIKI / put).convert("RGBA")


def rasshirit(maska):
    """Маска, выросшая на одну точку во все стороны."""
    r = maska.copy()
    r[1:] |= maska[:-1]
    r[:-1] |= maska[1:]
    r[:, 1:] |= maska[:, :-1]
    r[:, :-1] |= maska[:, 1:]
    return r


def chistye_kraya(im, kray=2, purpur=40, vezde=True):
    """Убирает пурпурную кайму: цвет точек у края берётся у соседей изнутри.

    `kray`: сколько точек от края не доверять. `purpur`: с какой силы цвет
    считается остатком пурпурного фона; `vezde`: искать его и внутри рисунка.
    """
    a = np.asarray(im).astype(np.int16)
    rgb, alfa = a[..., :3].copy(), a[..., 3]
    snaruzhi = alfa < 250
    for _ in range(kray):
        snaruzhi = rasshirit(snaruzhi)
    lishniy = np.minimum(rgb[..., 0], rgb[..., 2]) - rgb[..., 1] > purpur
    if not vezde:
        zona = snaruzhi
        for _ in range(6):
            zona = rasshirit(zona)
        lishniy &= zona
    izvestno = ~(snaruzhi | lishniy) & (alfa >= 250)
    # Цвет растекается наружу по одной точке, пока не закроет край с запасом.
    for _ in range(kray + 12):
        if izvestno.all():
            break
        summa = np.zeros(rgb.shape, np.int32)
        skolko = np.zeros(alfa.shape, np.int32)
        for dy, dx in ((0, 1), (0, -1), (1, 0), (-1, 0), (1, 1), (1, -1), (-1, 1), (-1, -1)):
            m = np.roll(izvestno, (dy, dx), (0, 1))
            c = np.roll(rgb, (dy, dx), (0, 1))
            summa += c * m[..., None]
            skolko += m
        novye = ~izvestno & (skolko > 0)
        rgb[novye] = (summa[novye] / skolko[novye][:, None]).round()
        izvestno |= novye
    return Image.fromarray(np.dstack([rgb, alfa]).astype(np.uint8), "RGBA")


def snyat_purpur(im, rozovoe=False):
    """Снимает ровный пурпурный фон #FF00FF и сохраняет тонкую обводку.

    У края каждая точка это смесь рисунка и фона: долю фона вычитаем, остаток
    пурпура гасим. Если на рисунке есть своё розовое (`rozovoe`), гасим только
    в трёх точках от фона, иначе везде: между листьями тоже бывает фон.
    """
    rgb = np.asarray(im.convert("RGB")).astype(np.float32)
    sila = np.minimum(rgb[..., 0], rgb[..., 2]) - rgb[..., 1]
    fon = sila > 170
    tsvet_fona = np.median(rgb[fon], axis=0)
    sila_fona = min(tsvet_fona[0], tsvet_fona[2]) - tsvet_fona[1]
    zona = fon.copy()
    for _ in range(3):
        zona = rasshirit(zona)
    alfa = np.where(zona, 1 - (sila - 12) / (sila_fona - 12), 1).clip(0, 1)
    alfa[fon] = 0
    chistyy = (rgb - (1 - alfa[..., None]) * tsvet_fona) / np.maximum(alfa, 0.05)[..., None]
    lishnee = (np.minimum(chistyy[..., 0], chistyy[..., 2]) - chistyy[..., 1]).clip(0, None)
    if rozovoe:
        lishnee *= zona
    chistyy[..., 0] -= lishnee
    chistyy[..., 2] -= lishnee
    r = np.dstack([chistyy.clip(0, 255), alfa * 255]).round().astype(np.uint8)
    # Под прозрачными точками цвет края: иначе при сглаживании видна кайма.
    return chistye_kraya(Image.fromarray(r, "RGBA"), kray=0, purpur=999)


def obrezat(im, pole=2):
    x0, y0, x1, y1 = im.getchannel("A").point(lambda v: 255 if v > 8 else 0).getbbox()
    return im.crop((max(0, x0 - pole), max(0, y0 - pole), min(im.width, x1 + pole), min(im.height, y1 + pole)))


def umenshit(im, shirina):
    """Уменьшает с учётом прозрачности, чтобы края не темнели."""
    if shirina >= im.width:
        return im
    vysota = max(1, round(im.height * shirina / im.width))
    a = np.asarray(im).astype(np.float32)
    alfa = a[..., 3:] / 255
    sloi = [Image.fromarray(k) for k in np.moveaxis(np.dstack([a[..., :3] * alfa, a[..., 3:]]), 2, 0)]
    sloi = [np.asarray(s.resize((shirina, vysota), Image.LANCZOS)) for s in sloi]
    alfa = sloi[3].clip(0, 255)
    rgb = [np.where(alfa > 1, s / np.maximum(alfa, 1) * 255, 0) for s in sloi[:3]]
    mal = Image.fromarray(np.dstack([*rgb, alfa]).clip(0, 255).round().astype(np.uint8), "RGBA")
    return chistye_kraya(mal, kray=0, purpur=999)


def maskoy(im, tochki):
    """Оставляет от картинки только то, что внутри многоугольника."""
    m = Image.new("L", (im.width * 4, im.height * 4))
    ImageDraw.Draw(m).polygon([(x * 4, y * 4) for x, y in tochki], fill=255)
    m = m.resize(im.size, Image.LANCZOS)
    r = im.copy()
    r.putalpha(ImageChops.multiply(im.getchannel("A"), m))
    return r


def sohranit(im, kod):
    put = KUDA / kod
    put.parent.mkdir(parents=True, exist_ok=True)
    if put.suffix == ".jpg":
        im.convert("RGB").save(put, quality=90, subsampling=0, optimize=True)
    else:
        im.save(put, optimize=True)
    print(f"{kod}: {im.width}×{im.height}, {put.stat().st_size // 1024} КБ")


def predmet(otkuda, kod, shirina, **kak):
    im = obrezat(chistye_kraya(otkryt(otkuda), **kak))
    sohranit(umenshit(im, shirina), kod)


def pyatno(w, h, tsvet, sila, stepen=2.0, vnutri=0.0):
    """Мягкое пятно: `sila` в середине, к краю сходит на нет."""
    y, x = np.mgrid[0:h, 0:w]
    r = np.hypot((x + 0.5) / w * 2 - 1, (y + 0.5) / h * 2 - 1)
    k = (1 - ((r - vnutri) / (1 - vnutri)).clip(0, 1)) ** stepen
    a = np.zeros((h, w, 4), np.uint8)
    a[..., :3] = tsvet
    a[..., 3] = (k * sila).round()
    return Image.fromarray(a, "RGBA")


def gradient(razmer, verh, niz):
    t = np.linspace(0, 1, razmer[1])[:, None, None]
    c = (np.array(verh) * (1 - t) + np.array(niz) * t).round().astype(np.uint8)
    return Image.fromarray(np.broadcast_to(c, (razmer[1], razmer[0], 3)).copy(), "RGB").convert("RGBA")


# Цвета кнопок игры, как у кнопки «играть».
KORICHNEVYY = (96, 52, 24)
ZOLOTO = ((255, 226, 140), (232, 160, 52))


def knopka(verh, niz, obvodka, figura):
    """Круглая кнопка в стиле кнопки «играть»: 300 точек и тень под ней."""
    A = 4
    R = 150 * A
    n = 2 * R + 60 * A
    c = n // 2
    btn = Image.new("RGBA", (n, n))

    def disk(r, dy=0):
        m = Image.new("L", (n, n))
        ImageDraw.Draw(m).ellipse((c - r, c - r + dy, c + r, c + r + dy), fill=255)
        return m

    ten = Image.new("RGBA", (n, n), (40, 25, 10, 0))
    ten.putalpha(disk(R, 10 * A).filter(ImageFilter.GaussianBlur(8 * A)).point(lambda v: v * 5 // 10))
    btn.alpha_composite(ten)
    for r, t, b in ((R, KORICHNEVYY, KORICHNEVYY), (R - 9 * A, *ZOLOTO), (R - 24 * A, verh, niz)):
        g = gradient((n, n), t, b)
        g.putalpha(disk(r))
        btn.alpha_composite(g)
    blik = Image.new("L", (n, n))
    ImageDraw.Draw(blik).ellipse((c - 95 * A, c - 116 * A, c + 95 * A, c - 14 * A), fill=70)
    svet = Image.new("RGBA", (n, n), (255, 255, 255, 0))
    svet.putalpha(blik.filter(ImageFilter.GaussianBlur(10 * A)))
    btn.alpha_composite(svet)
    for rost, tsvet in ((16, obvodka), (0, (255, 252, 236))):
        m = Image.new("L", (n, n))
        d = ImageDraw.Draw(m)
        w = (30 + rost) * A
        for lomanaya in figura:
            p = [(c + x * A, c + y * A) for x, y in lomanaya]
            d.line(p, fill=255, width=w, joint="curve")
            for x, y in p:
                d.ellipse((x - w // 2, y - w // 2, x + w // 2, y + w // 2), fill=255)
        t = Image.new("RGBA", (n, n), tsvet)
        t.putalpha(m)
        btn.alpha_composite(t)
    return btn


def obshchee():
    predmet("gorodok/vyrezano/zvezda.png", "obshchee/zvezda.png", 340)
    predmet("gorodok/vyrezano/ruka-ukazatel.png", "obshchee/ruka.png", 180)
    strelka = [[(-62, 0), (66, 0)], [(-8, -58), (-66, 0), (-8, 58)]]
    nazad = knopka((255, 170, 84), (222, 104, 34), (128, 58, 16), strelka)
    sohranit(umenshit(obrezat(nazad), 220), "obshchee/knopka-nazad.png")
    igrat = obrezat(otkryt("gorodok/zastavka/knopka-igrat.png"))
    sohranit(umenshit(igrat, 380), "obshchee/knopka-igrat.png")
    krug = knopka((255, 248, 224), (246, 220, 168), KORICHNEVYY, [])
    sohranit(umenshit(obrezat(krug), 220), "obshchee/krug.png")
    # Рамка плитки в меню: закрывает края картинки под ней.
    A = 4
    w, h = 440 * A, 340 * A
    ramka = Image.new("RGBA", (w, h))
    for otstup, radius, verh, niz in ((0, 40, KORICHNEVYY, KORICHNEVYY), (5, 35, *ZOLOTO), (15, 25, KORICHNEVYY, KORICHNEVYY)):
        m = Image.new("L", (w, h))
        d = ImageDraw.Draw(m)
        d.rounded_rectangle((otstup * A, otstup * A, w - otstup * A - 1, h - otstup * A - 1), radius=radius * A, fill=255)
        d.rounded_rectangle((19 * A, 19 * A, w - 19 * A - 1, h - 19 * A - 1), radius=21 * A, fill=0)
        g = gradient((w, h), verh, niz)
        g.putalpha(m)
        ramka.alpha_composite(g)
    sohranit(umenshit(ramka, 440), "obshchee/ramka.png")
    # Мягкий свет, тень и кольцо подсказки.
    sohranit(pyatno(256, 256, (255, 236, 150), 235), "obshchee/svet.png")
    sohranit(pyatno(256, 96, (45, 24, 8), 150, 1.3), "obshchee/ten.png")
    n = 420
    y, x = np.mgrid[0:n, 0:n]
    r = np.hypot(x + 0.5 - n / 2, y + 0.5 - n / 2)
    kolco = np.zeros((n, n, 4), np.uint8)
    # Белая середина кольца и золотое сияние вокруг неё.
    yadro = np.clip(9 - np.abs(r - 176), 0, 3) / 3
    kolco[..., :3] = (np.array((255, 214, 92)) * (1 - yadro[..., None]) + 255 * yadro[..., None]).round()
    kolco[..., 3] = (255 * np.maximum(yadro, 0.85 * np.exp(-(((r - 176) / 17) ** 2)))).round()
    sohranit(Image.fromarray(kolco, "RGBA"), "obshchee/koltso.png")
    # Лучи за звёздами похвалы.
    n = 720
    y, x = np.mgrid[0:n, 0:n]
    dx, dy = x + 0.5 - n / 2, y + 0.5 - n / 2
    r = np.hypot(dx, dy) / (n / 2)
    volna = np.cos(np.arctan2(dy, dx) * 12)
    luchi = np.zeros((n, n, 4), np.uint8)
    luchi[..., :3] = (255, 232, 140)
    luchi[..., 3] = (200 * (volna * 6 + 0.5).clip(0, 1) * (1 - r).clip(0, 1) ** 1.2).round()
    sohranit(Image.fromarray(luchi, "RGBA"), "obshchee/luchi.png")
    # Табличка счёта: левый край, растяжимая середина, правый край.
    A = 4
    w, h = 220 * A, 120 * A
    doska = Image.new("RGBA", (w, h))

    def plashka(otstup, verh, niz):
        m = Image.new("L", (w, h))
        ImageDraw.Draw(m).rounded_rectangle(
            (otstup * A, otstup * A, w - otstup * A - 1, h - otstup * A - 1), radius=h // 2 - otstup * A, fill=255
        )
        g = gradient((w, h), verh, niz)
        g.putalpha(m)
        doska.alpha_composite(g)

    plashka(0, KORICHNEVYY, KORICHNEVYY)
    plashka(6, *ZOLOTO)
    plashka(15, (255, 246, 218), (246, 222, 174))
    sohranit(umenshit(doska, 220), "obshchee/schyot.png")


# Передний край корзинки и передняя половина её ручки.
KORZINKA_PERED = [
    (0, 200), (22, 205), (40, 213), (62, 225), (95, 233), (140, 240), (190, 243), (235, 241), (275, 236),
    (303, 229), (309, 222), (307, 200), (311, 165), (304, 130), (285, 88), (262, 60), (232, 42), (200, 34),
    (200, -9), (250, 0), (300, 30), (335, 90), (348, 160), (349, 200), (350, 224), (368, 221), (384, 210),
    (393, 201), (405, 203), (424, 200), (424, 442), (0, 442),
]  # fmt: skip


def pletenoe(im):
    """Прутья корзинки коричневые: розоватые точки фона между ними гасим."""
    a = np.asarray(im).astype(np.float32)
    a[..., 2] = np.minimum(a[..., 2], a[..., 1] * 0.72)
    a[..., 0] = np.minimum(a[..., 0], a[..., 1] * 2.4)
    return Image.fromarray(a.astype(np.uint8), "RGBA")


def orehopad():
    sohranit(otkryt("fony/kladovaya-1536x864.png"), "orehopad/fon.jpg")
    korzinka = pletenoe(chistye_kraya(otkryt("geroi/yozh/predmety/yozh-korzinka.png")))
    sohranit(umenshit(korzinka, 340), "orehopad/korzinka.png")
    sohranit(umenshit(maskoy(korzinka, KORZINKA_PERED), 340), "orehopad/korzinka-pered.png")
    for i, imya in enumerate(("oreh-gretskiy", "oreh-lesnoy", "zhelud", "shishka"), 1):
        predmet(f"geroi/belka/predmety/belka-{imya}.png", f"orehopad/oreh-{i}.png", 190)
    # Луч света над дорожкой.
    w, h = 220, 420
    y, x = np.mgrid[0:h, 0:w]
    poperyok = np.clip((1 - np.abs((x + 0.5) / w * 2 - 1)) * 3.5, 0, 1)
    vdol = np.sin(np.pi * ((y + 0.5) / h) ** 1.6)
    luch = np.zeros((h, w, 4), np.uint8)
    luch[..., :3] = (255, 240, 190)
    luch[..., 3] = (170 * poperyok**1.5 * vdol).round()
    sohranit(Image.fromarray(luch, "RGBA"), "orehopad/luch.png")


# Передний край корзины шара: дракончик стоит за ним.
SHAR_PERED = [
    (120, 745), (133, 757), (160, 753), (200, 762), (250, 770), (300, 778), (340, 784), (362, 787), (380, 786),
    (400, 780), (440, 763), (478, 746), (500, 735), (500, 976), (120, 976),
]  # fmt: skip


def shar():
    sohranit(otkryt("fony/nebo-1536x864.png"), "shar/fon.jpg")
    ves = chistye_kraya(otkryt("predmety/vyrezano/vozdushnyy-shar.png"))
    sohranit(umenshit(ves, 440), "shar/shar.png")
    sohranit(umenshit(maskoy(ves, SHAR_PERED), 440), "shar/shar-pered.png")
    predmet("geroi/drakonchik/predmety/drakonchik-oblachko.png", "shar/oblako.png", 420, purpur=60)
    # У искорки берём только золотую середину: розовое сияние вокруг от фона.
    # Исходник прежний: в очищенном сияние стало золотым, и от луча его не отличить.
    im = otkryt("prezhnie/do-chistki-kaymy/geroi/drakonchik/predmety/drakonchik-iskra.png")
    a = np.asarray(im).astype(np.int32)
    zoloto = ((a[..., 1] - a[..., 2] - 24) * 255 // 40).clip(0, 255)
    alfa = np.minimum(zoloto, ((a[..., 0] - 170) * 255 // 40).clip(0, 255))
    iskra = Image.fromarray(np.dstack([a[..., :3], np.minimum(alfa, a[..., 3])]).astype(np.uint8), "RGBA")
    sohranit(obrezat(chistye_kraya(iskra, kray=1)), "shar/iskra.png")


def list_meshy(imya, stroka, stolbets, rozovoe=False):
    """Предмет из листа Meshy: три столбца и две строки на пурпурном фоне."""
    im = Image.open(ISHODNIKI / "meshy/arkady" / imya).convert("RGB")
    w, h = im.width // 3, im.height // 2
    kletka = im.crop((stolbets * w, stroka * h, (stolbets + 1) * w, (stroka + 1) * h))
    return obrezat(snyat_purpur(kletka, rozovoe))


def pirozhki():
    sohranit(otkryt("fony/pekarnya-1536x864.png"), "pirozhki/fon.jpg")
    for r, testo in enumerate(("syroy", "rumyanyy")):
        for c, vid in enumerate(("pered", "bok", "niz")):
            im = list_meshy("40-pirozhok-vidy.png", r, c)
            # Все виды в одном масштабе: пирожок поворачивается, а не растёт.
            sohranit(umenshit(im, round(im.width * 0.84)), f"pirozhki/{testo}-{vid}.png")
    sohranit(list_meshy("43-podushka-podnos-vidy.png", 1, 1), "pirozhki/doska.png")
    sohranit(umenshit(list_meshy("43-podushka-podnos-vidy.png", 1, 2), 260), "pirozhki/korzina.png")
    sohranit(pyatno(128, 128, (255, 255, 255), 170, 1.6), "pirozhki/par.png")


def ottenok(im, sdvig, nasyshchennost=1.0):
    """Перекрашивает розовое: лепестки и бутоны, остальное не трогает."""
    hsv = np.asarray(im.convert("RGB").convert("HSV")).astype(np.int32).copy()
    rozovoe = ((hsv[..., 0] > 205) | (hsv[..., 0] < 5)) & (hsv[..., 1] > 20)
    hsv[..., 0] = np.where(rozovoe, (hsv[..., 0] + sdvig) % 256, hsv[..., 0])
    hsv[..., 1] = np.where(rozovoe, (hsv[..., 1] * nasyshchennost).clip(0, 255), hsv[..., 1])
    r = Image.fromarray(hsv.astype(np.uint8), "HSV").convert("RGBA")
    r.putalpha(im.getchannel("A"))
    return r


def sad():
    sohranit(otkryt("fony/sad-1536x864.png"), "sad/fon.jpg")
    k = 320 / 417
    for (r, c), imya in (((0, 0), "bodryy"), ((0, 1), "vyanet"), ((0, 2), "ponik"), ((1, 0), "butony")):
        im = list_meshy("41-kust-vidy.png", r, c, rozovoe=imya == "butony")
        sohranit(umenshit(im, round(im.width * k)), f"sad/kust-{imya}.png")
    tsvetushchiy = list_meshy("41-kust-vidy.png", 1, 1, rozovoe=True)
    # Один цветок для счёта: всё незелёное вокруг его середины.
    list_ = Image.open(ISHODNIKI / "meshy/arkady/41-kust-vidy.png").convert("RGB").crop((708, 720, 806, 822))
    a = np.asarray(list_).astype(np.int32)
    nezelyonoe = a[..., 0] > a[..., 1] + 12
    svoy = np.zeros(nezelyonoe.shape, bool)
    svoy[a.shape[0] // 2, a.shape[1] // 2] = True
    for _ in range(140):
        svoy = rasshirit(svoy) & nezelyonoe
    tsvetok = Image.fromarray(np.dstack([a, svoy * 255]).astype(np.uint8), "RGBA")
    tsvetok = obrezat(tsvetok.resize((tsvetok.width * 2, tsvetok.height * 2), Image.LANCZOS), pole=4)
    tsvetok.putalpha(tsvetok.getchannel("A").filter(ImageFilter.GaussianBlur(1.6)))
    tsvetok = chistye_kraya(tsvetok, kray=1, purpur=999)
    # Розовый, жёлтый, сиреневый, малиновый, красный.
    for i, (sdvig, sila) in enumerate(((0, 1.0), (52, 1.5), (-42, 1.0), (-14, 1.5), (12, 1.7)), 1):
        sohranit(umenshit(ottenok(tsvetushchiy, sdvig, sila), 320), f"sad/kust-tsvety-{i}.png")
        sohranit(umenshit(ottenok(tsvetok, sdvig, sila), 100), f"sad/tsvetok-{i}.png")
    sohranit(umenshit(list_meshy("41-kust-vidy.png", 1, 2), 300), "sad/tucha.png")
    predmet("geroi/enot/predmety/enot-leyka.png", "sad/leyka.png", 230)
    # Капля воды.
    A = 8
    m = Image.new("L", (40 * A, 56 * A))
    d = ImageDraw.Draw(m)
    d.ellipse((4 * A, 20 * A, 36 * A, 52 * A), fill=255)
    d.polygon([(20 * A, 3 * A), (5.5 * A, 30 * A), (34.5 * A, 30 * A)], fill=255)
    kaplya = Image.new("RGBA", m.size, (38, 84, 140, 255))
    kaplya.putalpha(m)
    vnutri = gradient(m.size, (170, 222, 255), (66, 146, 226))
    vnutri.putalpha(m.filter(ImageFilter.MinFilter(3)).resize((m.width * 82 // 100, m.height * 82 // 100)).resize(m.size))
    uzkaya = vnutri.resize((m.width * 80 // 100, m.height * 80 // 100), Image.LANCZOS)
    kaplya.alpha_composite(uzkaya, (m.width // 10, m.height * 12 // 100))
    ImageDraw.Draw(kaplya).ellipse((11 * A, 30 * A, 16 * A, 38 * A), fill=(255, 255, 255, 210))
    sohranit(umenshit(obrezat(kaplya), 40), "sad/kaplya.png")


def bez(im, *kuski):
    """Убирает с картинки всё, что внутри многоугольников."""
    r = im.copy()
    for tochki in kuski:
        vnutri = maskoy(Image.new("RGBA", im.size, (0, 0, 0, 255)), tochki).getchannel("A")
        r.putalpha(ImageChops.subtract(r.getchannel("A"), vnutri))
    return r


# Белая лошадка на картинке карусели: обводка по кругу, начиная с уха.
LOSHADKA = [
    (462, 407), (466, 404), (469, 407), (474, 406), (474, 412), (478, 422), (479, 431), (480, 437), (484, 446),
    (489, 450), (491, 456), (490, 463), (487, 468), (482, 470), (478, 471), (473, 470), (470, 466), (469, 461),
    (462, 459), (454, 457), (454, 470), (454, 488), (456, 497), (455, 506), (454, 514), (461, 513), (470, 516),
    (475, 519), (477, 524), (475, 532), (473, 540), (471, 549), (467, 555), (458, 563), (450, 569), (440, 572),
    (425, 573), (425, 569), (429, 560), (433, 557), (437, 558), (441, 559), (446, 553), (452, 546), (452, 542),
    (445, 541), (430, 540), (420, 538), (416, 532), (413, 532), (405, 534), (395, 535), (385, 534), (375, 532),
    (369, 531), (366, 536), (358, 545), (356, 549), (358, 554), (367, 563), (373, 571), (377, 579), (379, 588),
    (371, 588), (365, 586), (362, 581), (362, 575), (358, 571), (355, 565), (350, 558), (342, 552), (335, 549),
    (328, 549), (323, 551), (321, 557), (320, 567), (318, 575), (311, 584), (305, 591), (302, 592), (299, 588),
    (298, 579), (300, 574), (303, 571), (308, 569), (310, 562), (310, 548), (310, 542), (304, 543), (295, 542),
    (290, 539), (287, 534), (292, 533), (297, 532), (299, 527), (299, 518), (297, 508), (295, 500), (297, 488),
    (301, 478), (308, 471), (318, 469), (326, 471), (331, 475), (334, 478), (337, 475), (343, 472), (350, 471),
    (350, 467), (353, 465), (358, 465), (361, 467), (364, 471), (371, 474), (380, 475), (391, 476), (399, 476),
    (400, 473), (401, 468), (405, 464), (405, 459), (409, 452), (411, 446), (411, 441), (415, 435), (419, 431),
    (420, 425), (426, 419), (433, 415), (441, 411), (448, 409), (454, 411), (458, 409),
]  # fmt: skip
# Просветы: между хвостом и ногой, между передними ногами.
LOSHADKA_PROSVETY = (
    [(327, 484), (324, 492), (323, 503), (325, 516), (325, 526), (321, 532), (313, 538), (317, 532), (320, 523),
     (320, 512), (318, 500), (318, 492), (321, 485)],
    [(453, 528), (459, 529), (464, 529), (463, 535), (459, 532)],
)  # fmt: skip


def shest(kolpachok):
    """Витой золотой шест лошадки: 17 точек шириной, внизу подставка."""
    A = 4
    w, h = 17, 330
    y, x = np.mgrid[0 : h * A, 0 : w * A]
    u = (x + 0.5) / (w * A)
    # Свет слева, тень справа; по золоту вьётся тёмная полоса.
    svet = np.clip(1.15 - 1.5 * np.abs(u - 0.36), 0.35, 1.0)
    polosa = np.abs(((y / A + u * 9) % 15) / 15 - 0.5) > 0.41
    svet = np.where(polosa, svet * 0.62, svet)
    a = np.zeros((h * A, w * A, 4), np.uint8)
    for i, c in enumerate((255, 206, 92)):
        a[..., i] = (c * svet).round()
    kray = (u < 0.11) | (u > 0.89)
    a[kray, :3] = (72, 40, 16)
    a[..., 3] = 255
    palka = Image.fromarray(a, "RGBA").resize((w, h), Image.LANCZOS)
    r = Image.new("RGBA", (kolpachok.width, h + kolpachok.height - 6))
    r.alpha_composite(palka, ((r.width - w) // 2, 0))
    r.alpha_composite(kolpachok, (0, h - 6))
    return r


def karusel():
    sohranit(otkryt("fony/masterskaya-1536x864.png"), "karusel/fon.jpg")
    list_ = Image.open(ISHODNIKI / "meshy/arkady/44-karusel-chasti.png").convert("RGB")
    # Пустая карусель и её слои: лошадки проезжают за колонной и под крышей.
    ves = snyat_purpur(list_.crop((80, 10, 1040, 980)), rozovoe=True)
    zubtsy = [(422, 398), (422, 376)]
    for x0, x1, niz in ((422, 472, 395), (472, 528, 398), (528, 595, 401), (595, 649, 398), (649, 701, 395)):
        for t in np.linspace(0, np.pi, 13):
            x = (x0 + x1) / 2 - (x1 - x0) / 2 * np.cos(t)
            zubtsy.append((x, 379 + (niz - 379) * np.sin(t) ** 0.7))
    kontur = [(80, 0), (80, 398), *zubtsy, (701, 398), (1040, 398), (1040, 0)]
    krysha = [(x - 80, y - 10) for x, y in kontur]
    kolonna = [
        (424, 370), (430, 404), (440, 440), (452, 490), (464, 500), (448, 540), (418, 612), (418, 624), (428, 638),
        (450, 649), (480, 657), (520, 663), (560, 665), (600, 663), (640, 657), (672, 648), (694, 636), (703, 622),
        (702, 612), (672, 540), (656, 500), (668, 490), (682, 440), (691, 404), (697, 370),
    ]  # fmt: skip
    SHIRINA = 884
    sohranit(umenshit(bez(ves, krysha), SHIRINA), "karusel/niz.png")
    sohranit(umenshit(maskoy(bez(ves, krysha), [(x - 80, y - 10) for x, y in kolonna]), SHIRINA), "karusel/kolonna.png")
    sohranit(umenshit(maskoy(ves, krysha), SHIRINA), "karusel/krysha.png")

    def chast(x0, y0, x1, y1, *lishnee, **kak):
        im = snyat_purpur(list_.crop((x0, y0, x1, y1)), **kak)
        return obrezat(bez(im, *[[(x - x0, y - y0) for x, y in t] for t in lishnee]))

    # В середину шестерёнки входит стержень ключа: отверстие там тёмное.
    im = obrezat(chistye_kraya(otkryt("geroi/yozh/predmety/yozh-shesterenka.png")))
    gnezdo = Image.new("RGBA", im.size)
    x, y, r = im.width / 2, im.height / 2, im.width * 0.13
    ImageDraw.Draw(gnezdo).ellipse((x - r, y - r, x + r, y + r), fill=(52, 44, 42, 255))
    sohranit(umenshit(Image.alpha_composite(gnezdo, im), 380), "karusel/shesterenka.png")
    # Лошадка с трёх сторон, все в одном росте; шест отдельно, он не подпрыгивает.
    pered = chast(
        1240, 285, 1370, 556, [(1295, 285), (1318, 285), (1318, 313), (1295, 313)],
        [(1291, 490), (1319, 490), (1325, 546), (1327, 556), (1286, 556), (1288, 546)], rozovoe=True,
    )  # fmt: skip
    szadi = chast(
        1240, 630, 1375, 928, [(1295, 630), (1319, 630), (1319, 653), (1295, 653)],
        [(1299, 878), (1317, 875), (1326, 886), (1330, 928), (1284, 928), (1290, 886)], rozovoe=True,
    )  # fmt: skip
    bok = maskoy(bez(otkryt("predmety/vyrezano/karusel.png"), *LOSHADKA_PROSVETY), LOSHADKA)
    bok = chistye_kraya(obrezat(bok), kray=1, purpur=60)
    sohranit(umenshit(pered, round(pered.width * 190 / pered.height)), "karusel/loshadka-pered.png")
    sohranit(umenshit(szadi, round(szadi.width * 190 / szadi.height)), "karusel/loshadka-szadi.png")
    sohranit(bok, "karusel/loshadka-bok.png")
    kolpachok = chast(
        1278, 546, 1336, 606, [(1278, 546), (1288, 546), (1286, 566), (1278, 566)],
        [(1336, 546), (1325, 546), (1327, 566), (1336, 566)],
    )  # fmt: skip
    sohranit(shest(umenshit(kolpachok, 42)), "karusel/shest.png")


def podushki():
    sohranit(Image.open(ISHODNIKI / "meshy/arkady/42-komnata-lenivca-vecher.png").convert("RGB"), "podushki/fon.jpg")
    for (r, c), imya in (((0, 0), "pered"), ((0, 1), "prodavlena"), ((0, 2), "bok"), ((1, 0), "letit")):
        im = list_meshy("43-podushka-podnos-vidy.png", r, c)
        sohranit(umenshit(im, round(im.width * 0.75)), f"podushki/podushka-{imya}.png")
    im = Image.open(ISHODNIKI / "geroi/lenivets/lenivets-spit-1024.png").convert("RGB")
    sohranit(umenshit(obrezat(snyat_purpur(im)), 420), "podushki/spit.png")
    predmet("gorodok/vyrezano/luna.png", "podushki/luna.png", 200)


VSE = {
    "obshchee": obshchee,
    "orehopad": orehopad,
    "shar": shar,
    "pirozhki": pirozhki,
    "sad": sad,
    "karusel": karusel,
    "podushki": podushki,
}

if __name__ == "__main__":
    for imya, sdelat in VSE.items():
        if not TOLKO or imya in TOLKO:
            sdelat()
