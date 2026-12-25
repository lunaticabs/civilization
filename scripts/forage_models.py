"""Rebuild all foraging assets with python3 -B scripts/forage_models.py."""
import json
from math import cos, radians, sin

from forage_textures import generate
from tinder_models import ROOT, variants, write

DATA = ROOT.parents[1] / 'data/civilization'
USED = set()
FACES = ('west', 'east', 'down', 'up', 'north', 'south')


def coords(seq):
    return [round(n, 3) for n in seq]


class Mesh:
    """A local coordinate frame for reusing a fruit, cap or shell at field scale."""
    def __init__(self, parts, origin=(8, 8, 8), scale=1, rotation=None):
        self.parts, self.origin, self.scale, self.rotation = parts, origin, scale, rotation

    def point(self, x, y, z):
        return coords(a+b*self.scale for a, b in zip(self.origin, (x, y, z)))

    def box(self, x, y, z, w, h, d, tex, *, top=None, bottom=None, rot=None, leaf=False):
        a = self.point(x-w/2, y-h/2, z-d/2)
        b = self.point(x+w/2, y+h/2, z+d/2)
        faces = {}
        for face in (('up', 'down') if leaf else FACES):
            material = {'up': top, 'down': bottom}.get(face) or tex
            USED.add(material)
            # Crop material pixels uniformly across a stepped profile.
            if leaf or material == 'gills':
                uv = [0, 0, 16, 16]
            else:
                u, v = ((z, -y) if face in ('east', 'west') else
                        (x, z) if face in ('up', 'down') else (x, -y))
                du = d if face in ('east', 'west') else w
                dv = d if face in ('up', 'down') else h
                def crop(center, span):
                    size = min(16, max(1, round(span*1.5)))
                    start = max(0, min(16-size, round(8+center*1.5-size/2)))
                    return start, start+size
                l, r = crop(u, du)
                t, base = crop(v, dv)
                uv = [l, t, r, base]
            faces[face] = dict(texture='#'+material, uv=uv)
        part = dict(zip(('from', 'to', 'faces'), (a, b, faces)))
        if rot:
            assert not self.rotation
            axis, angle, pivot = rot
            part['rotation'] = dict(axis=axis, angle=angle, origin=self.point(*pivot))
        elif self.rotation:
            axis, angle = self.rotation
            part['rotation'] = dict(axis=axis, angle=angle, origin=coords(self.origin))
        self.parts.append(part)

    def tier(self, x, y, z, w, h, d, tex, **kwargs):
        """Chamfer the corners without overlapping any exterior planes."""
        edge = min(w, d)*.21
        self.box(x, y, z, w, h, d-2*edge, tex, **kwargs)
        for side in (-1, 1):
            self.box(x, y, z+side*(d-edge)/2, w-2*edge, h, edge, tex, **kwargs)

    def layers(self, start, layers, z=0):
        for height, width, tex in layers:
            self.tier(0, start+height/2, z, width, height, width, tex)
            start += height

    def leaf(self, x, y, z, size, angle, tex, width=.85):
        # Keep rotations in the vanilla element range, turning the UV for quarter turns.
        turn = round(angle / 90)
        w, d = size*width, size
        if turn % 2:
            w, d = d, w
        self.box(x, y, z, w, 0, d, tex, leaf=True, rot=('y', angle-turn*90, (x, y, z)))
        if turn % 4:
            for side, sign in [('up', 1), ('down', -1)]:
                self.parts[-1]['faces'][side]['rotation'] = (turn*sign % 4)*90

    def blade(self, x, y, z, size, tex, slope, width=.86):
        # A tilted blade stays visible even when looking across flat ground.
        self.box(x, y, z, size*width, 0, size, tex, leaf=True,
                 rot=('x', slope, (x, y, z)))

    def branch(self, x, y, z, length, angle, tex, width=.5, axis='z'):
        self.box(x, y+length/2, z, width, length, width, tex, rot=(axis, angle, (x, y, z)))
        s = sin(radians(angle))*length
        return (x-s if axis == 'z' else x, y+cos(radians(angle))*length, z+s if axis == 'x' else z)


def model(path, parts, scale=1):
    names = {f['texture'][1:] for part in parts for f in part['faces'].values()}
    textures = {n: 'civilization:block/forage_'+n for n in sorted(names)}
    textures['particle'] = textures[next(iter(parts[0]['faces'].values()))['texture'][1:]]
    header = {'parent': 'minecraft:block/block', 'textures': textures}
    if path.startswith('item/'):
        header['display'] = {'gui': {'rotation': [25, 330, 0], 'scale': [scale]*3}}
    lines = ',\n    '.join(json.dumps(p, separators=(',', ':')) for p in parts)
    (ROOT / f'models/{path}.json').write_text(
        json.dumps(header, indent=2)[:-2] + ',\n  "elements": [\n    ' + lines + '\n  ]\n}\n')


def item(name, parts, scale=1):
    model('item/'+name, parts, scale)
    write('items/'+name, {'model': {'type': 'minecraft:model', 'model': 'civilization:item/'+name}})


def resource(path, obj):
    (DATA / (path + '.json')).write_text(json.dumps(obj, indent=2) + '\n')


def wild(name, parts, fruit=None):
    model('block/' + name, parts + (fruit or []))
    if fruit:
        model('block/' + name + '_bare', parts)
        variants(name, [('fruited=true', name, 0), ('fruited=false', name + '_bare', 0)])
    else:
        variants(name, [('', name, 0)])
    resource('worldgen/feature/' + name, {'type': 'civilization:' + name})
    resource('worldgen/placed_feature/' + name, {
        'feature': 'civilization:' + name,
        'placement': [
            {'type': 'minecraft:rarity_filter', 'chance': 3 if fruit else 2},
            {'type': 'minecraft:in_square'},
            {'type': 'minecraft:heightmap', 'heightmap': 'MOTION_BLOCKING_NO_LEAVES'},
            {'type': 'minecraft:biome'}]})


def crown(m, y, radius, tex='calyx'):
    for sign in (-1, 1):
        m.box(sign*radius*.46, y, 0, radius, .55, radius*.45, tex,
              rot=('z', sign*22.5, (0, y, 0)))
        m.box(0, y-.1, sign*radius*.46, radius*.45, .55, radius, tex,
              rot=('x', -sign*22.5, (0, y, 0)))
    m.branch(0, y, 0, radius*.52, 22.5, 'stalk', .8)


def fruits():
    parts = []
    m = Mesh(parts)
    # Each blackberry drupelet catches light independently.
    for j, (count, radius) in enumerate([(4, 1.24), (7, 2.35), (8, 2.65), (7, 2.4), (4, 1.4)]):
        for i in range(count):
            a = radians(i*360/count+j*27)
            m.box(radius*cos(a), j*1.74-3.85, radius*sin(a), 2.02, 2, 2.03,
                  'mulberry' if (i+j*3) % 9 == 0 else 'midnight')
    crown(m, 3.9, 3.1)
    item('blackberry', parts, 1.22)

    parts = []
    m = Mesh(parts)
    m.layers(-5.3, [(1.3, 2.5, 'strawberry'), (1.7, 4.7, 'strawberry'),
                    (2, 6.4, 'strawberry'), (3, 8, 'strawberry'), (1.2, 6.8, 'strawberry')])
    crown(m, 3.9, 4.4)
    item('wild_strawberry', parts, 1.14)

    for name, tex, leaves in [('lingonberry', 'scarlet', 'evergreen'), ('cranberry', 'cranberry', 'bog')]:
        parts = []
        m = Mesh(parts)
        if tex == 'scarlet':
            coords_list = [(-2.2, .4, -1.5), (2.1, 1, -.6), (.5, -1.55, 2.4)]
            for x in [-2.7, 2.7]:
                m.leaf(x, 3.45, -1.65, 5.3, 45 if x < 0 else -45, leaves)
        else:
            coords_list = [(-2.2, -.8, -1.1), (2.15, -.4, 1)]
            m.branch(-1, 1.4, 0, 4, -45, 'runner')
            m.leaf(1, 3.7, -.5, 6, 45, leaves, .6)
        for x, y, z in coords_list:
            h = 2 if tex == 'scarlet' else 3.9
            m.tier(x, y, z, 4.5, h, 4.5, tex)
            for s in (-1, 1):
                m.tier(x, y+s*(h/2+.5), z, 3.2, 1, 3.2, tex)
            m.box(x, y+h/2+1, z, 1.15, .26, .55, 'eye')
            m.box(x, y+h/2+1, z, .55, .28, 1.15, 'eye')
        item(name, parts, 1.19)

    parts = []
    m = Mesh(parts)
    m.layers(-5, [(1, 5, 'plum'), (2.5, 8, 'plum'), (2.4, 8.6, 'fig'),
                  (1.4, 6.6, 'fig'), (1.25, 4.8, 'blush'), (1.6, 2.7, 'blush')])
    m.branch(0, 5, 0, 1.45, -22.5, 'stalk', 1.3)
    m.box(0, -5, 0, 1.5, .4, 1.5, 'eye')
    item('wild_fig', parts, 1.14)

    parts = []
    m = Mesh(parts, rotation=('z', -22.5))
    m.layers(-5.6, [(1.25, 3.6, 'pad_edge'), (2.2, 5.2, 'pink'), (5, 6.5, 'pear'),
                    (1.2, 5.9, 'pink'), (.7, 4.2, 'tip')])
    m.tier(0, 4.85, 0, 2.5, .25, 2.5, 'eye')
    item('prickly_pear', parts, 1.14)

    parts = []
    m = Mesh(parts)
    m.layers(-4.4, [(1.1, 5.4, 'fiber'), (3.4, 7.8, 'chestnut'), (2.2, 7, 'chestnut'),
                    (1.6, 4.7, 'tip'), (1.25, 2.3, 'tip')])
    for x, z, h in [(-3, 0, 6), (0, -3, 6.7), (0, 3, 3.1), (3, 0, 4.6)]:
        axis = 'x' if z else 'z'
        a = 22.5 if z > 0 or x < 0 else -22.5
        m.box(x, -4+h/2, z, 3 if z else 1, h, 1 if z else 3, 'husk',
              rot=(axis, a, (x, -4, z)))
    item('hazelnut', parts, 1.14)


def sprig(m, anchor, size, tex, tilt=22.5):
    """Three separate leaf blades meet at the petiole."""
    x, y, z = anchor
    for i, angle in enumerate([-45, 0, 45]):
        a = angle+tilt
        u = x+sin(radians(a))*size*.33
        v = z+cos(radians(a))*size*.33
        if i == 1:
            m.blade(u, y+.1, v, size, tex, 22.5 if tilt < 90 else -22.5)
        else:
            m.leaf(u, y+i*.072, v, size, a, tex, .78)


def shrubs():
    base, fruit = [], []
    m, f = Mesh(base, (0, 0, 0)), Mesh(fruit, (0, 0, 0))
    for x, z, a, length in [(7.9, 7, 22.5, 10), (8.5, 6, -22.5, 11), (8, 10, 0, 7)]:
        tip = m.branch(x, 0, z, length, a, 'cane', .72)
        end = m.branch(*tip, 3.4, 45, 'runner', .48, 'x')
        for h in [.46, .78, 1]:
            sprig(m, (x+(tip[0]-x)*h, tip[1]*h, z), 5.1, 'bramble', 0 if h == 1 else 135)
        for sign in (-1, 1):
            m.blade(tip[0]+sign*1.35, tip[1]-1.5, z, 4.65, 'bramble', sign*45)
        sprig(m, end, 3.9, 'bramble')
        u, y, v = end
        for i in range(2):
            for j in range(3):
                f.box(u+(i-.5)*.98, y-.44-j*.96, v+.75+(j%2)*.24,
                      1.05, 1.06, 1.65, 'midnight' if j or i else 'mulberry')
        f.box(u-1.42, y-.57, v+.62, 1.22, 1.4, 1.25, 'scarlet')
    wild('blackberry_bush', base, fruit)

    base, fruit = [], []
    m, f = Mesh(base, (0, 0, 0)), Mesh(fruit, (0, 0, 0))
    for x, z, a, h in [(5, 5, 22.5, 4.8), (10, 5, -22.5, 5.6), (7, 10, -22.5, 4.2)]:
        for i, angle in enumerate([45, -45, 0]):
            sprig(m, m.branch(x, 0, z, 2.8+i*.53, angle, 'stalk', .32), 3.65, 'berryleaf', i*135)
        u, y, v = m.branch(x, 0, z, h, a, 'stalk', .33)
        m.leaf(u, y+.08, v+.55, 2.7, 0, 'berryleaf')
        f.box(u, y-1, v+1.12, 2.18, 1.95, 2.04, 'strawberry')
        f.box(u, y-2.37, v+1.12, 1.27, .8, 1.23, 'scarlet')
        for side in (-1, 1):
            f.box(u+side*.51, y-.95+.42*side, v+2.16, .29, .42, .12, 'kernel')
        # A flower next to each runner, also visible after picking.
        tx, ty, tz = m.branch(x, 0, z, h*.86, -45, 'shoot', .26, 'x')
        m.box(tx, ty, tz, 1.92, .35, .91, 'pith')
        m.box(tx, ty+.02, tz, .86, .32, 1.84, 'pith')
        m.box(tx, ty+.28, tz, .64, .4, .64, 'gold')
    wild('wild_strawberry_patch', base, fruit)

    base, fruit = [], []
    m, f = Mesh(base, (0, 0, 0)), Mesh(fruit, (0, 0, 0))
    for x, z, h, a in [(6, 6, 6, 22.5), (9, 4, 7.6, 0), (10, 9, 6.9, -22.5), (6, 11, 5.2, 0)]:
        end = m.branch(x, 0, z, h, a, 'twig', .46)
        for i in range(6):
            s = (1 if i%2 else -1)
            t = .25+i*.14
            u = x+(end[0]-x)*t+s*1.15
            if i % 3 == 0:
                m.blade(u, end[1]*t, z-.7, 3.85, 'evergreen', -22.5)
            else:
                m.leaf(u, end[1]*t, z+.7, 3.9, s*45, 'evergreen')
        u, y, v = end
        for j in range(3):
            f.box(u+(j-1)*1.3, y-.5-(j%2)*.93, v+1.05+j%2, 1.55, 1.52, 1.56, 'scarlet')
            f.box(u+(j-1)*1.3, y+.3-(j%2)*.93, v+1.05+j%2, .5, .15, .5, 'eye')
    wild('lingonberry_bush', base, fruit)

    base, fruit = [], []
    m, f = Mesh(base, (0, 0, 0)), Mesh(fruit, (0, 0, 0))
    for i, (x, z, a) in enumerate([(7, 4, -22.5), (8, 8, 22.5), (9, 12, -22.5)]):
        m.box(x, .27, z, 12, .56, .55, 'runner', rot=('y', a, (x, .27, z)))
        for j in range(-2, 3):
            u, v = x+j*2.35*cos(radians(a)), z-j*2.35*sin(radians(a))
            y = 1.55+((j+i*2)%4)*.68
            m.branch(u, .3, v, y, 0, 'runner', .28)
            m.leaf(u-.62, y-.1, v-.65, 3.3, 45, 'bog')
            m.blade(u+.42, y+.1, v+.82, 3.3, 'bog', 22.5)
            m.leaf(u+.65, y*.4, v-.76, 3.5, -45, 'bog')
            if (i+j) % 3 == 0:
                f.box(u, y+.94, v+.28, 2.24, 2.6, 2.24, 'cranberry')
                f.box(u, y+2.28, v+.28, .84, .19, .85, 'eye')
    wild('cranberry_bush', base, fruit)

    for hazel in (False, True):
        base, fruit = [], []
        m, f = Mesh(base, (0, 0, 0)), Mesh(fruit, (0, 0, 0))
        m.branch(8, 0, 8, 5.2 if not hazel else 3, 0, 'twig', 1.55 if not hazel else 1.03)
        branches = [(7, 22.5, 8.8), (8, -22.5, 8.45), (6.6, 0, 10), (9.5, 0, 6.6)]
        for i, (z, a, h) in enumerate(branches):
            y0 = 2 if hazel else 4.1
            if z != 8:
                m.branch(8, y0, 8, abs(z-8)*1.414, 45 if z>8 else -45, 'twig', .76, 'x')
            x, y, z = m.branch(8, y0+abs(z-8)*.93, z, h-1.6, a, 'cane' if hazel else 'twig', .87)
            for j in range(3):
                side = 1 if j == 2 else -1
                u = x+(8-x)*.24*j
                tip = m.branch(u, y-j*2.15-.15, z, 2.4, side*45, 'twig', .42, 'x')
                if hazel:
                    sprig(m, tip, 4.55, 'hazel', 180 if side<0 else 0)
                else:
                    if j == 0:
                        m.blade(tip[0], tip[1]-.12, tip[2], 6.1, 'lobed', -22.5, 1.12)
                    else:
                        m.leaf(tip[0]+side*.5, tip[1], tip[2]+side, 6.15, 45*side, 'lobed', 1)
            if i < 2:
                side = -1 if i == 0 else 1
                tip = m.branch(x, y-.4, z, 2.8, -45*side, 'twig', .55)
                m.blade(*tip, 5.3, 'hazel' if hazel else 'lobed', 45, 1.06)
            if hazel:
                for s in (-1, 1):
                    f.box(x+s*.87, y-.6, z+1.38, 1.72, 2.35, 1.75, 'husk')
                    f.box(x+s*.87, y-1.38, z+1.85, 1.5, 1.9, 1.58, 'chestnut')
                    f.box(x+s*.87, y-2.53, z+1.85, .83, .55, .86, 'tip')
            else:
                f.box(x, y-.33, z+.96, 1.21, 1.9, 1.28, 'blush')
                f.tier(x, y-1.7, z+1.21, 2.7, 2, 2.7, 'fig')
                f.box(x, y-2.88, z+1.21, 1.68, .47, 1.68, 'plum')
        wild('hazelnut_bush' if hazel else 'wild_fig_bush', base, fruit)

    base, fruit = [], []
    for x, y, z, w, h, a in [(8, 3.6, 8, 5.8, 7.2, 0), (4, 6.4, 8, 4, 6, 22.5),
                              (12, 6, 8.6, 4.3, 5.9, -22.5), (8.5, 9.5, 7.5, 4.6, 6, -22.5),
                              (6.8, 3.8, 10.1, 3.9, 5, 22.5)]:
        m = Mesh(base, (x, y, z), rotation=('z', a))
        m.box(0, 0, 0, w, h-2, 1.71, 'pad')
        for s in (-1, 1):
            m.box(0, s*(h/2-.5), 0, w-1.62, 1, 1.58, 'pad_edge')
        if y > 5:
            f = Mesh(fruit, (x, y, z), rotation=('z', a))
            f.box(0, h/2+.88, 0, 1.85, 2.1, 1.8, 'pear')
            f.box(0, h/2+2, 0, 1.42, .32, 1.36, 'pink', top='eye')
    wild('prickly_pear_cactus', base, fruit)


def roots():
    # A trailing yam vine, with a large heart-shaped blade at each node.
    parts = []
    m = Mesh(parts, (0, 0, 0))
    for x, z, sign, h in [(8, 8, 1, 6), (9, 8, -1, 4), (7, 11, 1, 3)]:
        a, b, c = m.branch(x, 0, z, h, sign*45, 'stalk', .48)
        for j in range(3):
            if j == 1:
                m.blade(a, b, c, 5.6, 'heart', sign*45)
            else:
                m.leaf(a, b, c, 5.6-j*.35, sign*45, 'heart')
            if j < 2:
                a, b, c = m.branch(a, b, c, 2.45, -sign*45, 'shoot', .35, 'x')
    wild('wild_yam_plant', parts)

    # Elephant ears rise on long independent petioles.
    parts = []
    m = Mesh(parts, (0, 0, 0))
    for x, z, h, a, slope in [(8, 6, 9.5, 0, 22.5), (7, 9, 7.7, 22.5, 45),
                              (9, 9, 8.6, -22.5, 22.5), (8, 11, 4.7, 0, 45)]:
        u, y, v = m.branch(x, 0, z, h, a, 'stalk', .57)
        m.blade(u, y, v, 8.6, 'shield', slope, .88)
    wild('wild_taro_plant', parts)

    for roast in (False, True):
        prefix = 'roasted_' if roast else ''
        parts = []
        m = Mesh(parts, rotation=('z', -45))
        # Segmented rhizome with adventitious roots at the nodes.
        for j, y in enumerate([-5, 0, 5]):
            x = [0, -.54, -.28][j]
            m.tier(x, y, 0, 3.35, 4.24, 3.4, 'toast' if roast else 'root',
                   top='pith' if j == 2 else None)
            if roast:
                m.box(x+.2, y+.32, 1.64, 1.73, 3.48, .23, 'split' if j == 0 else 'pith')
            if j < 2:
                m.tier(-.3, y+2.5, 0, 4.14, .83, 4.06, 'char' if roast else 'ring')
                if not roast:
                    m.box(2.36, y+2.45, 0, 2.4, .44, .48, 'fiber')
                    m.box(3.43, y+1.85, 0, .39, 1.47, .45, 'fiber')
                    m.box(1.81, y+2.32, 1.36, 1.65, .42, .46, 'ring')
        item(prefix+'cattail_rhizome', parts)

        parts = []
        m = Mesh(parts, rotation=('z', -45))
        for x, y, w, h in [(1.15, -6.4, 2.5, 1.8), (.53, -4.25, 3.68, 2.5),
                            (0, -.45, 4.35, 5.1), (0, 4.5, 4.95, 4.8)]:
            m.tier(x, y, 0, w, h, w, 'toast' if roast else 'yam', top='pith')
        if roast:
            m.tier(0, 7.18, 0, 4.76, .56, 4.72, 'char', top='split')
            m.tier(0, 7.5, 0, 3.7, .14, 3.76, 'pith')
            for x, y, w, h in [(-.4, .2, 1.4, 3.8), (.1, 3.4, 2.5, 2.68), (.62, 5.6, 1.6, 1.76)]:
                m.box(x, y, 2.22, w, h, .8, 'split')
        else:
            for i, y in enumerate([-5, -2.7, -.5, 3.2, 4.8]):
                side = (-1)**i
                m.box(2.6*side, y, .63, 2.18, .32, .39, 'ring')
                m.box(3.56*side, y-.54, .63, .28, 1.2, .38, 'fiber')
        item(prefix+'wild_yam', parts, 1.05)

        parts = []
        m = Mesh(parts)
        m.layers(-5.3, [(1.2, 3.5, 'ring'), (1.7, 5.6, 'taro'), (.5, 6.7, 'taro_ring'),
                        (2.1, 8.1, 'taro'), (.62, 8.55, 'taro_ring'), (2.35, 8.3, 'taro')])
        if roast:
            m.tier(0, 3.5, 0, 8.5, 1.2, 8.5, 'char', top='toast')
            m.tier(0, 4.32, 0, 7.4, .5, 7.4, 'lilac')
            m.box(1.2, 2.94, 3.85, 1.5, 3, 1.1, 'lilac')
            m.box(1.68, .89, 3.84, .82, 1.4, .94, 'lilac')
        else:
            m.layers(3.17, [(.6, 7.7, 'taro_ring'), (1.1, 6.4, 'taro'), (.6, 4, 'fiber')])
            for i in range(-1, 2):
                m.branch(i, 5.2, .4*i, 1.42+.5*i, -22.5*i, 'stalk', .96)
        item(prefix+'wild_taro', parts, 1.12)


def valve(m, side=1, open_shell=False):
    """Stagger successive strips to put the umbo near one end of the valve."""
    for x, w, d, z, h in [(-5.4, 1.6, 3.25, -.45, .66), (-3.4, 2.4, 5.64, -.4, 1.17),
                          (-.35, 3.7, 7, .04, 1.67), (2.78, 2.56, 7.7, .33, 1.92),
                          (4.76, 1.4, 6.2, .25, 1.44), (5.97, 1.02, 3.5, .15, .81)]:
        m.box(x, 0, z, w, .46, d, 'rim')
        m.box(x, side*(.22+h/2), z, w, h, d-.78, 'shell')
        if open_shell:
            m.box(x, -side*.29, z, w, .24, d-1, 'lip')
            m.box(x, -side*.435, z, w, .17, d-1.86, 'pearl')


def shellfish():
    parts = []
    for side in (-1, 1):
        valve(Mesh(parts, (8, 8+.23*side, 8), rotation=('y', 22.5)), side)
    item('river_clam', parts, 1.14)

    parts = []
    valve(Mesh(parts, rotation=('y', 22.5)), -1, True)
    item('clam_shell', parts, 1.12)
    parts = []
    valve(Mesh(parts, (8, 5.25, 9.4)), -1, True)
    valve(Mesh(parts, (8, 8.11, 3.23), rotation=('x', 45)), 1, True)
    m = Mesh(parts)
    m.tier(.56, -1.53, 1.56, 7.32, 1.65, 4.51, 'meat')
    m.tier(1.5, -.43, 1.18, 4.5, 1.05, 3.74, 'gold')
    m.box(-2.2, -.8, 2, 2.8, .83, 1.42, 'toast')
    item('roasted_clam', parts, 1.06)

    parts = []
    for x, z, a, s in [(4.6, 5.3, 22.5, .55), (10.4, 8, -45, .63), (5, 11.6, -22.5, .46)]:
        m = Mesh(parts, (x, .06, z), s, ('y', a))
        valve(m)
        m.tier(2.1, 2.24, .12, 2.9, .51, 2.8, 'lip')
        m.tier(2.1, 2.73, .12, 1.82, .56, 1.9, 'shell')
    wild('river_clam_bed', parts)


def mushroom(m, roast=False, young=False):
    cap = 'roast_cap' if roast else 'cap'
    m.tier(0, 1, 0, 3, 2, 3, 'roast_stem' if roast else 'stem')
    h = 2 if roast else 3.7
    m.tier(.35, 2+h/2, 0, 2.45, h, 2.47, 'roast_stem' if roast else 'stem')
    m.tier(.28, 1.8+h, 0, 4, .53, 4, 'joint' if roast else 'gills')
    w = 7 if young else 10
    m.tier(0, h+2.32, 0, w, .9, w, 'toast' if roast else 'honey', bottom='gills')
    m.tier(0, h+3.46, 0, w*.86, 1.44, w*.86, cap)
    m.tier(0, h+4.91, 0, w*.62, 1.47, w*.62, cap if roast else 'honey')
    m.tier(0, h+6, 0, w*.36, .72, w*.36, cap)
    if roast:
        for i in (-1, 1):
            m.box(4.62*i, h+1.8, 0, .94, 1.5, 5.4, 'char')
            m.box(0, h+1.78, 4.62*i, 5.4, 1.5, .94, 'roast_cap')


def forest():
    for roast in (False, True):
        parts = []
        mushroom(Mesh(parts, (6, 4 if roast else 3, 8), rotation=('z', -22.5)), roast)
        item('roasted_mushroom' if roast else 'wood_mushroom', parts, 1.05)
        parts = []
        for i, (x, y, w, angle) in enumerate([(-2.5, 3.3, 3.2, 45), (-3.8, 1.65, 3.6, 22.5),
                                              (-4, -.26, 3.9, 0), (-3.47, -2.24, 4, -22.5),
                                              (-2, -3.55, 3.9, -45), (.13, -4, 3.56, 0),
                                              (2.1, -3.6, 3.03, 22.5), (3.85, -2.4, 2.82, 45)]):
            if roast:
                x, y = x*.84, y*.84
            m = Mesh(parts, (8+x, 8.42+y, 8), rotation=('z', angle))
            t = 'toasted' if roast else 'grub'
            m.box(0, 0, 0, w, 2.12 if i<5 else w, w, 'head' if i==7 else t)
            if i < 5:
                m.box(0, -1, 0, w*.98, .36, w*.98, 'toast' if roast else 'joint')
            if i==7:
                m.box(.31, .23, w/2, .56, .57, .22, 'char')
                m.box(.61, 1.55, .4, .61, .65, .64, 'char')
        item('roasted_grub' if roast else 'wood_grub', parts, 1.18)
    parts = []
    for x, z, s, a in [(6.6, 6.7, .64, 22.5), (9.1, 7.8, .53, -22.5),
                         (6.6, 10.83, .4, 0), (10, 4.5, .35, -22.5)]:
        mushroom(Mesh(parts, (x, .17, z), s, ('z', a)), young=s < .6)
    wild('wood_mushroom_cluster', parts)


def cone(m, horizontal=False):
    def piece(x, y, z, w, h, d, material):
        if horizontal:
            m.box(y, -x, z, h, w, d, material)
        else:
            m.box(x, y, z, w, h, d, material)
    piece(0, -.2, 0, 4.05, 9.35, 4.05, 'spruce')
    piece(0, -5.42, 0, 1.45, 1.52, 1.45, 'twig')
    for j, r in enumerate([2.7, 3.4, 3.1, 2.15, 1.03]):
        for i in range(4 if j==4 else 8):
            a = radians(i*(90 if j==4 else 45)+j*22.5)
            x, z = cos(a)*r, sin(a)*r
            y = -3.7+j*2.03+.13*(i%2)
            w = 1.65 if j==4 else 2.23
            if horizontal:
                if x < r*.85:
                    piece(x, y, z, w, 1.75, w, 'scale' if i%3 else 'scale_tip')
                continue
            piece(x, y, z, w, 1.62, w, 'scale' if i%3 else 'chestnut')
            piece(x*1.05, y+.89, z*1.05, w-.33, .38, w-.33, 'scale_tip')


def nuts():
    for ground in (False, True):
        parts = []
        if ground:
            cone(Mesh(parts, (8, 2.13, 8), .65, ('y', 22.5)), True)
            wild('fallen_pine_cone', parts)
        else:
            cone(Mesh(parts, rotation=('z', -22.5)))
            item('pine_cone', parts, 1.06)
    parts = []
    for x, z, angle in [(4.7, 6.9, 22.5), (8, 10, -22.5), (11.54, 7, -45)]:
        m = Mesh(parts, (x, 8, z), rotation=('z', angle))
        m.layers(-3.48, [(.76, 1.87, 'nut'), (2.95, 2.56, 'kernel'),
                         (1.92, 1.91, 'kernel'), (.94, 1.26, 'nut')])
    item('pine_nuts', parts, 1.16)
    parts = []
    m = Mesh(parts, rotation=('z', 22.5))
    m.layers(-3.94, [(.9, 5, 'chestnut'), (1.33, 7.15, 'nut'), (3.58, 8.1, 'kernel'),
                     (1.27, 6.37, 'kernel'), (1.04, 4.7, 'nut'), (.69, 2.15, 'toast')])
    m.box(0, 1.36, 3.92, .47, 2.98, .37, 'nut')
    item('roasted_hazelnut', parts, 1.28)


def tools():
    for hard in (False, True):
        parts = []
        m = Mesh(parts, rotation=('z', -45))
        m.box(0, -2.14, 0, 1.88, 14.4, 1.85, 'shaft', bottom='shaved')
        m.box(0, -8.84, 0, 2.1, 1.26, 2.09, 'bark', bottom='fiber')
        for x, y, h in [(-.56, -4.85, 5.27), (.46, .54, 3.75), (-.34, 3, 3.52)]:
            m.box(x, y, .926, .37, h, .09, 'bark')
        for j, (y, w, tex) in enumerate([(5.06, 1.96, 'fire'), (6.05, 1.67, 'fire'),
                                          (7.04, 1.31, 'char'), (8.03, .92, 'char'), (9.02, .53, 'char')]):
            m.box(0, y, 0, w, 1, w, tex if hard else ('fiber' if j%2 else 'shaved'))
        m.box(-.38, 4.3, .92, .76, 2.51, .12, 'fire' if hard else 'shaved')
        item(('hardened_' if hard else '')+'digging_stick', parts)


def build():
    fruits()
    shrubs()
    roots()
    shellfish()
    forest()
    nuts()
    tools()
    generate(ROOT/'textures/block', USED)
    for recipe in ('digging_stick', 'roasted_hazelnut'):
        resource('recipe/'+recipe, {'type': 'civilization:'+recipe})


if __name__ == '__main__':
    build()
