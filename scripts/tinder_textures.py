"""Small pixel materials for the split wood, hoof fungus and its two products."""
from random import Random

from forage_textures import png


# Each row follows one ring in src/tinder/cap.rs, from the crown to the lip.
SHELL = """645952 786e64 887f73 665d55 453f3a
           928981 a2988b 776c60 49443e
           a59988 b1a690 86786a 57483d
           aa8056 dab684 f5dbac"""
PALETTES = {
    'heart': '926535 b7864e d3a76a eac589 f3d9a6 fbe7bf',
    'split': '543625 775039 95613e ba8954 cc9d66 ebc68b',
    'rind': '271e1c 372822 50382b 654532 805b3d a77c53',
    'pores': '7a5434 a87a51 c69a68 d9b583 e9ce9d f4dfb8',
    'cut': '623419 834a27 a75b2e c57a38 db954e ebb765',
    'felt': '76391c 9a4c26 b4612b cd7838 e39245 f0b261',
    'nap': '9c4920 b86227 cd7733 e59445 f2af5f fbc681',
}


def generate(folder):
    for name, colors in dict(PALETTES, shell=SHELL).items():
        rng = Random(name)
        palette = [bytes.fromhex(c) for c in colors.split()]
        grain = [rng.choice([-1, 0, 0, 1]) for _ in range(16)]

        def pixel(x, y):
            if name == 'shell':
                # Fissures run across adjacent growth bands.
                delta = grain[x]*7 + rng.randint(-7, 7)
                if (x == 4 and 3 <= y <= 7) or (x == 11 and 10 <= y <= 13):
                    delta -= 31
                return (*(min(255, c+delta) for c in palette[y]), 255)
            if name in ('heart', 'split', 'rind'):
                value = 3 + grain[y] + rng.choice([-1, 0, 0, 0, 1])
                if (y, x//4) in [(2, 1), (6, 3), (10, 0), (12, 2)]:
                    value -= 2
            elif name == 'pores':
                value = rng.choice([1, 2, 3, 3, 4, 4, 4, 5])
            elif name == 'cut':
                value = 3 + grain[x] + rng.choice([-1, 0, 0, 1])
            else:
                value = rng.choice([1, 2, 2, 3, 3, 4, 4, 5])
            return (*palette[max(0, value)], 255)

        png(folder / f'tinder_{name}.png', [[pixel(x, y) for x in range(16)] for y in range(16)])
