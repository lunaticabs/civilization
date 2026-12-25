"""Small, deterministic pixel materials for the foraging meshes. No external assets."""
import math
import random
import struct
import zlib

# Base tone, surface treatment, optional accent.
MATERIALS = {
    'cane': '694531 grain', 'twig': '835634 grain', 'stalk': '799535 grain',
    'runner': '933f39 grain', 'calyx': '638e29', 'shoot': '9db846',
    'bramble': '477934 leaf 95bd49', 'berryleaf': '569333 leaf add557',
    'evergreen': '27623b leaf 6daa4c', 'bog': '617c32 leaf 97b54a',
    'lobed': '46853c leaf b6c550', 'hazel': '719237 leaf c0cb57',
    'heart': '649036 leaf bbd35e', 'shield': '27805b leaf 8dcd77',
    'midnight': '302544 gloss 9582c7', 'mulberry': '593258 gloss c283ad',
    'strawberry': 'df3427 seed ffd178', 'scarlet': 'c41b27 gloss ffaa6c',
    'cranberry': '981531 gloss ff7775', 'fig': '753f79 grain',
    'plum': '512952', 'blush': 'b26c91', 'eye': '4f202b',
    'pad': '589043 prickles f5d283', 'pad_edge': '7da044',
    'pear': 'c12955 prickles ffbc73', 'pink': 'ed5162',
    'husk': '91a337 grain', 'chestnut': 'a25521 grain', 'tip': '713712 grain',
    'nut': 'e4a95c speck 9a4f25', 'kernel': 'ffe09a speck f4be64',
    'spruce': '60341e grain', 'scale': '995126 grain', 'scale_tip': 'c5823e grain',
    'root': 'bb874f grain', 'ring': '88582e grain', 'fiber': 'd9ad71',
    'yam': 'b38757 speck 70472c', 'pith': 'fff3cc speck e6d9a8',
    'taro': '83523e bands 523339', 'taro_ring': 'bc8b60 bands 916342',
    'lilac': 'f8dfc7 speck a97796', 'char': '382527 ember 17151a',
    'toast': 'ab4d1f ember 542d23', 'split': 'ffbf53 speck ab4e28',
    'shell': '344352 ripple 172236', 'rim': '1e2534',
    'pearl': 'd7e4ea ripple aabbd4', 'lip': '879fb3 ripple c1d7d9',
    'meat': 'f28832 speck ffbe62', 'gold': 'ffc268',
    'cap': 'b86127 speck f9b960', 'honey': 'e79640 speck ffd486',
    'gills': 'edcb8d gills b58552', 'stem': 'e7d0a6 grain',
    'roast_cap': '82351e speck d97831', 'roast_stem': 'be804c grain',
    'grub': 'ffedbc bands eac994', 'joint': 'c89a64',
    'head': '74361f gloss d79143', 'toasted': 'db7934 bands af4a1f',
    'shaft': '986539 grain', 'shaved': 'e4b16a grain',
    'bark': '623d28 grain', 'fire': '6b3725 ember 342126',
}


def png(path, pixels):
    def chunk(tag, data):
        return struct.pack('>I', len(data)) + tag + data + struct.pack('>I', zlib.crc32(tag + data))

    data = b''.join(b'\0' + bytes(n for color in row for n in color) for row in pixels)
    path.write_bytes(b'\x89PNG\r\n\x1a\n' +
                     chunk(b'IHDR', struct.pack('>2I5B', 16, 16, 8, 6, 0, 0, 0)) +
                     chunk(b'IDAT', zlib.compress(data, 9)) + chunk(b'IEND', b''))


def leaf(name, x, y):
    """Silhouette widths, petiole to point. Heart and shield have a basal notch."""
    width = {
        'bramble':    [0,2,4,5,6,5,7,6,7,5,6,4,5,3,2,1],
        'berryleaf':  [1,2,3,4,5,6,5,7,6,7,6,7,5,6,4,2],
        'evergreen':  [1,2,4,5,6,6,7,7,7,7,7,6,6,5,4,2],
        'bog':        [0,1,2,3,4,4,5,5,5,5,5,4,4,3,2,1],
        'lobed':      [1,1,2,4,7,8,7,3,5,7,6,3,3,3,2,1],
        'hazel':      [1,3,5,7,6,8,7,8,7,8,6,7,5,4,2,1],
        'heart':      [5,7,8,8,8,8,7,7,6,5,4,3,3,2,1,1],
        'shield':     [6,7,8,8,8,8,8,7,7,6,6,5,4,3,2,1],
    }[name][y]
    d = abs(x - 7.5)
    if d > width or (name in ('heart', 'shield') and y < 3 and d < 3-y):
        return None
    if x == 7 or (d > 1 and (y - int(d*.68)) % 5 == 2 and d < width-1):
        return 'vein'
    return 'edge' if d > width-1 else 'blade'


def texture(name, spec):
    base, pattern, accent = (spec.split() + ['', ''])[:3]
    rng = random.Random(name)
    grain = [rng.choice([-18, -9, 0, 0, 9, 17]) for _ in range(16)]

    def pixel(x, y):
        tone = base
        shade = rng.choice([-11, -6, -6, 0, 0, 0, 6, 12])
        if pattern == 'leaf':
            kind = leaf(name, x, y)
            if not kind:
                return (0, 0, 0, 0)
            if kind == 'vein':
                tone = accent
            shade += (-32 if kind == 'edge' else 0) + (9 if x < 8 else -5) + (y//4-2)*5
        elif pattern == 'grain':
            shade += grain[x] + (9 if (x+y//5) % 4 == 2 else -3)
        elif pattern == 'bands':
            shade += grain[y]//2
            if (y + x//6) % 6 == 1:
                tone = accent
        elif pattern == 'ripple':
            band = int(math.hypot(x-4, (y+2)*1.3)) % 5
            if band == 1:
                tone = accent
            shade += 19 if band == 2 else 0
        elif pattern == 'gills':
            if int(math.atan2(x-7.5, y-7.5)*5) % 2:
                tone = accent
        elif pattern in ('prickles', 'seed'):
            spacing = 5 if pattern == 'prickles' else 4
            if (x + (y//spacing % 2)*2) % spacing == 2:
                if y % spacing == 1:
                    tone = accent
                if y % spacing == 2:
                    shade -= 42
        elif pattern == 'gloss':
            shade += 14 if (x+y) % 6 < 3 else -8
            if x % 6 in (1, 2) and y % 6 == 1:
                tone = accent
        elif pattern == 'speck' and rng.random() < .105:
            tone = accent
        elif pattern == 'ember':
            if rng.random() < .22 or (x//2+y//3) % 5 == 0:
                tone = accent
            shade += grain[x]//2
        return tuple(min(255, max(0, v + shade)) for v in bytes.fromhex(tone)) + (255,)

    return [[pixel(x, y) for x in range(16)] for y in range(16)]


def generate(folder, names):
    for name in sorted(names):
        png(folder / f'forage_{name}.png', texture(name, MATERIALS[name]))
