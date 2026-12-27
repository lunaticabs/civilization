"""Generate staged tree models and the grower feature for each vanilla tree form."""
import json
from tinder_models import ROOT, box, write

FORMS = {
    'oak': 'oak fancy_oak oak_bees_005 fancy_oak_bees_005',
    'birch': 'birch birch_bees_005',
    'spruce': 'spruce mega_spruce mega_pine',
    'jungle': 'jungle_tree_no_vine mega_jungle_tree',
    'cherry': 'cherry cherry_bees_005',
    'acacia': 'acacia',
    'dark_oak': 'dark_oak',
    'pale_oak': 'pale_oak_bonemeal',
    'poplar': 'red_poplar orange_poplar yellow_poplar',
}
FEATURES = ROOT.parents[1] / 'data/civilization/worldgen/feature'


def sprouts():
    for forms in FORMS.values():
        for form in forms.split():
            (FEATURES / f'sprout_{form}.json').write_text(json.dumps({
                'type': 'civilization:sprout', 'tree': 'minecraft:' + form
            }, indent=2) + '\n')


def wood(a, b, tilt=None):
    # Living branches taper with bark over the shoulders, without sawn ends.
    part = box(a, b, 'bark', tilt)
    for side, face in part['faces'].items():
        if side not in ('up', 'down'):
            span = (b[2]-a[2]) if side in ('east', 'west') else (b[0]-a[0])
            face['uv'] = [8-span/2, max(0, 16-(b[1]-a[1])), 8+span/2, 16]
    return part


def base(young):
    radius = 2 if young else 4
    lo, hi = 8-radius, 8+radius
    # Tapered root flares sit just above the ground.
    return [
        wood([lo, 0, lo], [hi, 16, hi]),
        wood([lo-1, 0, lo+.5], [hi+1, 2 if young else 4, hi-.5]),
        wood([lo+.5, 0, lo-1], [hi-.5, 3 if young else 5, hi+1]),
        wood([hi-1, 7, 7], [hi+1, 11, 9], ('z', -45, [hi, 7, 8])),
    ]


def stem():
    return [
        wood([5, 0, 5], [11, 16, 11]),
        wood([5, 6, 6], [8, 17, 9], ('z', 45, [6, 6, 8])),
        wood([8, 9, 8], [11, 18, 11], ('x', 45, [9, 9, 10])),
        wood([9, 4, 6], [11, 8, 8], ('z', -45, [10, 4, 7])),
    ]


def crown(young, style):
    # Colours correspond to the tint layers registered in growth.rs. Cherry,
    # pale oak and the three poplars carry their colours in the leaf texture.
    tint = {'foliage': 0, 'birch': 1, 'spruce': 2}.get(style)
    parts = [wood([6, 0, 6], [10, 10, 10]),
             wood([6, 1, 7], [8, 9, 9], ('z', 45, [7, 1, 8])),
             wood([8, 2, 6], [10, 10, 8], ('z', -45, [9, 2, 7]))]

    def leaves(x, z, bottom, top, w, d):
        part = box([x-w/2, bottom, z-d/2], [x+w/2, top, z+d/2], 'leaves')
        for side, face in part['faces'].items():
            u = d if side in ('east', 'west') else w
            v = d if side in ('up', 'down') else top-bottom
            face['uv'] = [0, 0, min(16, u), min(16, v)]
            if tint is not None:
                face['tintindex'] = tint
        parts.append(part)

    if style == 'spruce':
        width = 17 if young else 26
        leaves(8, 8, 0 if young else -3, 5, width, width-6)
        leaves(8, 8, 1 if young else -2, 4, width-6, width)
        leaves(8, 8, 5, 10, width-6, width-6)
        leaves(8, 8, 10, 14, 8, 8)
        leaves(8, 8, 14, 16, 4, 4)
    elif young:
        leaves(8, 8, 4, 12, 14, 14)
        leaves(2, 9, 1, 8, 8, 10)
        leaves(15, 6, 2, 9, 7, 9)
        leaves(10, 14, 3, 9, 9, 7)
        leaves(7, 8, 12, 16, 9, 10)
    else:
        leaves(8, 8, 1, 12, 18, 18)
        leaves(-1, 6, -4, 6, 11, 14)
        leaves(17, 9, -1, 9, 12, 15)
        leaves(6, 17, -3, 7, 14, 10)
        leaves(10, -1, -2, 8, 14, 10)
        leaves(7, 9, 12, 16, 13, 14)
    return parts


def template(name, parts):
    # One shared parent per silhouette, with species textures supplied by children.
    body = ',\n    '.join(json.dumps(p, separators=(',', ':')) for p in parts)
    (ROOT / f'models/block/trees/{name}.json').write_text(
        '{\n  "parent": "minecraft:block/block",\n  "elements": [\n    ' + body + '\n  ]\n}\n')


def trees():
    (ROOT / 'models/block/trees').mkdir(exist_ok=True)
    for stage in ('young', 'small'):
        young = stage == 'young'
        states = {}
        template(stage + '_base', base(young))
        if not young:
            template('small_stem', stem())
        for style in ('foliage', 'spruce', 'birch', 'coloured'):
            template(f'{stage}_canopy_{style}', crown(young, style))
        for species, forms in FORMS.items():
            tint = (species if species in ('spruce', 'birch') else
                    'coloured' if species in ('cherry', 'pale_oak', 'poplar') else 'foliage')
            textures = {'bark': f'minecraft:block/{species}_log',
                        'particle': '#bark'}
            for form in forms.split():
                for segment in (('base', 'crown') if young else ('base', 'stem', 'crown')):
                    parent = f'{stage}_{segment}'
                    name = species
                    slots = textures.copy()
                    if segment == 'crown':
                        name = form if species == 'poplar' else species
                        parent = f'{stage}_canopy_{tint}'
                        slots['leaves'] = f'minecraft:block/{name}_leaves'
                    path = f'block/trees/{stage}_{name}_{segment}'
                    write('models/' + path, {'parent': 'civilization:block/trees/' + parent,
                                             'textures': slots})
                    # Only the crown rotates so a tree still reads as one continuous stem.
                    entry = {'model': 'civilization:' + path}
                    states[f'form={form},part={segment}'] = (
                        [dict(entry, y=a) for a in range(0, 360, 90)]
                        if segment == 'crown' else entry)
        write(f'blockstates/{stage}_tree', {'variants': states})


if __name__ == '__main__':
    sprouts()
    trees()
