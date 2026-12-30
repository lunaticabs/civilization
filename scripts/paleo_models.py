"""Rebuild the hunting and camp meshes with the existing forage material atlas."""
from forage_models import Mesh, item, model, resource, variants, wild, write


def mesh(block=False):
    return Mesh([], origin=(8, 0 if block else 8, 8))


def pelts():
    for name, face, back in [('raw_hide', 'yam', 'meat'), ('thick_fur', 'tip', 'spruce'),
                             ('tanned_hide', 'nut', 'taro_ring'), ('rawhide_strip', 'root', 'pink'),
                             ('sinew', 'meat', 'pith')]:
        m = mesh()
        if 'strip' in name or name == 'sinew':
            for j in range(3):
                y = j*1.35-2
                for s in (-1, 1):
                    m.box(0, y, s*2.7, 7, 1.2, 1, face)
                    m.box(s*3.4, y, 0, 1, 1.2, 4.5, back)
            m.branch(3, -4, 3.2, 7, 22.5, face, .8)
        else:
            m.box(0, 0, 0, 8, 9, 1.45, face)
            m.box(0, 5, 0, 4, 2, 1, face)
            m.box(0, -4.5, 0, 5, 1.8, 1, back)
            for s in (-1, 1):
                for t in (-1, 1):
                    m.box(4.5*s, 4.5*t, 0, 3.1, 2.8, 1, face,
                          rot=('z', 45*s*t, (4.5*s, 4.5*t, 0)))
                for i in range(4):
                    m.box(s*(3.5-i*.45), 2-i*1.8, -.75, .85, 2, .5, back)
        item(name, m.parts, 1.03 if 'hide' in name else 1.2)
    m = mesh()
    m.tier(0, 0, 0, 10, 5.5, 7, 'red', top='meat')
    for s in (-1, 1):
        m.box(s*5, 1, 0, 3, 2, 2, 'pith')
        m.box(s*6.4, 1, 0, 1.6, 3.5, 3.2, 'kernel')
        m.box(s*2.5, 2.8, 0, 1.2, .5, 5.5, 'pink')
    item('carcass', m.parts)


def bones():
    for name in ['bone', 'bone_needle', 'bone_hook', 'wooden_hook', 'antler', 'fang', 'claw',
                 'hardened_handle', 'atlatl', 'bone_harpoon', 'burning_stick', 'sleeved_handle']:
        m = mesh()
        bone = name.startswith('bone') or name in ('fang', 'antler', 'claw')
        mat = 'pith' if bone else 'shaft'
        if name in ('claw', 'fang'):
            for i, size in enumerate([3.5, 3, 2, 1]):
                m.box((.65 if name == 'claw' else .2)*i, 3-i*2.1, 0, size, 2.2, size,
                      'tip' if name == 'claw' else ('taro_ring' if i == 0 else mat))
        elif name == 'antler':
            m.branch(-3, -5, 0, 11, -22.5, 'yam', 1.9)
            for i in range(3):
                m.branch(-2+i*1.6, -2+3*i, 0, 5, -45 if i % 2 else 22.5, mat, 1.15)
        elif name == 'bone_needle':
            m.branch(0, -6, 0, 10, 0, mat, .85)
            for s in (-1, 1):
                m.box(s*.8, 4.7, 0, .6, 2.4, .75, 'kernel')
            m.box(0, 6, 0, 2, .6, .75, mat)
            m.box(0, -6.2, 0, .42, 1.5, .45, mat)
        elif name.endswith('_hook'):
            m.box(0, 0, 0, 2, 8, 2, mat)
            m.box(1.6, 3, 0, 3, 2, 2, mat)
            m.box(3, 1.8, 0, 1.3, 2.6, 1.5, mat)
        else:
            m.box(0, 0, 0, 1.55, 13, 1.55, mat)
            if name == 'bone':
                for s in (-1, 1):
                    for t in (-1, 1):
                        m.box(s, t*5.7, 0, 1.9, 2.1, 2.5, 'kernel')
            elif name == 'burning_stick':
                m.layers(3, [(2, 2.4, 'char'), (1.3, 3, 'cinder'), (2.1, 2.4, 'glow'), (1.2, 1.1, 'gold')])
            else:
                for i in range(4):
                    m.box(0, -4+i*.85, 0, 2, .6, 2, 'fiber')
                if name == 'atlatl':
                    m.box(1.3, 5.9, 0, 3, 1.7, 1.7, 'pith')
                    m.box(2.4, 5, 0, 1, 1.8, 1, 'pith')
                elif name == 'bone_harpoon':
                    m.box(0, 6.4, 0, 1.1, 5, 1, 'pith')
                    for s in (-1, 1):
                        m.branch(2*s, 4, 0, 3, s*22.5, 'pith', .95)
                elif name == 'sleeved_handle':
                    m.tier(0, 5.5, 0, 3, 4.1, 3, 'pith')
                else:
                    m.box(0, 5.7, 0, 1.7, 2.1, 1.7, 'char')
        item(name, m.parts, 1.35 if name.endswith('_hook') else 1)
    for name, tex in [('antler_sleeve', 'yam'), ('bone_sleeve', 'pith')]:
        m = mesh()
        for s in (-1, 1):
            m.box(0, 0, s*2.2, 6, 8, 1.5, tex)
            m.box(s*2.2, 0, 0, 1.5, 8, 3, tex)
            m.box(0, 2*s, -3, 6, .6, .45, 'fiber')
        item(name, m.parts, 1.25)


def fishing():
    # A thin, double-ended point. The middle winding keeps the line centred.
    m = mesh()
    m.box(0, 0, 0, 7.5, 1.65, 1.4, 'pith')
    for s in (-1, 1):
        m.box(s*4.5, 0, 0, 1.5, 1.15, 1.1, 'pith')
        m.box(s*5.9, 0, 0, 1.3, .65, .6, 'pearl')
        m.box(s*1.1, 0, 0, .7, 2.2, 1.9, 'root')
        m.box(s*.85, 2.1, 0, .6, 2.2, .65, 'fiber')
    m.box(0, 0, 0, 1.5, 2.5, 2.1, 'fiber')
    m.box(0, 3.4, 0, 2.25, .6, .65, 'fiber')
    m.branch(0, -3.2, 0, 2.4, -22.5, 'root', .65)
    item('fish_gorge', m.parts, 1.2)

    m = mesh()
    m.box(-2.6, 1, 0, 1.8, 8, 1.4, 'pearl')
    m.box(-2.6, 4.8, 0, 2.4, 1.4, 1.6, 'shell')
    m.box(-1.7, -3.6, 0, 3.6, 1.8, 1.45, 'shell')
    m.box(.6, -4.1, 0, 2, 1.7, 1.35, 'pearl')
    m.box(2.4, -3.4, 0, 1.8, 2.1, 1.3, 'shell')
    m.box(3, -1.5, 0, 1.4, 2.3, 1.2, 'pearl')
    m.branch(3, -.65, 0, 2.25, 22.5, 'pith', .95)
    m.branch(1.3, .1, 0, 1.65, -45, 'pearl', .7)
    item('shell_hook', m.parts, 1.25)

    m = mesh()
    x, y, _ = m.branch(-5, -6.5, 0, 11, -22.5, 'shaft', 1.15)
    x, y, _ = m.branch(x, y, 0, 5.4, -45, 'shaved', .85)
    for i in range(4):
        m.branch(-4.65+i*.37, -5.7+i*.89, 0, .64, -22.5, 'fiber', 1.5)
    m.box(x, y, 0, 1.45, 1.2, 1.2, 'root')
    m.box(x, y-4.9, 0, .42, 9.8, .42, 'fiber')
    m.box(x, 1, 0, 1.15, 1.85, 1.15, 'bark')
    m.box(x, 1.85, 0, 1.15, .55, 1.15, 'pith')
    m.box(x, -3.4, 0, .75, 2, .75, 'pearl')
    m.box(x+1, -4.55, 0, 2.75, .8, .8, 'pearl')
    m.branch(x+2, -4.25, 0, 1.9, 22.5, 'pith', .6)
    item('primitive_fishing_rod', m.parts)

    # The cast pole runs from the grip at the origin to the line at z = 1 block.
    m = Mesh([], origin=(0, 0, 0))
    m.box(0, 0, 4.5, 1.05, 1.05, 9, 'shaft')
    m.box(0, 0, 12.5, .76, .76, 7, 'shaved')
    for z in (1, 2, 3, 4):
        m.box(0, 0, z, 1.31, 1.31, .75, 'fiber')
    for z in (8.5, 9.35, 15.6):
        m.box(0, 0, z, 1.17, 1.17, .7, 'root')
    model('item/fishing_pole', m.parts)
    m = Mesh([], origin=(0, 0, 0))
    m.layers(-1.6, [(2.6, 1.7, 'bark'), (.8, 1.7, 'pith'), (.55, 1, 'root')])
    model('item/fishing_float', m.parts)


def materials():
    for name, shade, light in [('animal_fat', 'kernel', 'pith'), ('bitumen', 'soot', 'slate'),
                               ('resin', 'honey', 'gold'), ('resin_glue', 'toast', 'split'),
                               ('birch_tar', 'char', 'rim'), ('waterproof_glue', 'nut', 'kernel'),
                               ('hide_glue', 'taro_ring', 'root'), ('bone_glue', 'yam', 'pith')]:
        m = mesh()
        if name.endswith('glue') or name == 'birch_tar':
            m.tier(0, -2, 0, 11, 1.2, 9, 'bark')
            m.tier(0, -1.1, 0, 8, 1, 7, shade)
        m.layers(-1, [(2.4, 6, shade), (1.5, 4.6, light), (1, 2.2, shade)])
        m.tier(3, -.35, -1, 2.8, 1.7, 2.75, shade)
        item(name, m.parts, 1.25)
    m = mesh(True)
    for x, z, width in [(0, 0, 10), (4, 3, 6), (-5, -4, 4)]:
        m.tier(x, .4, z, width, .75, width*.76, 'soot')
    m.box(-2, .84, 0, 3, .15, 1, 'slate')
    wild('bitumen_seep', m.parts)
    resource('worldgen/placed_feature/bitumen_seep', {'feature': 'civilization:bitumen_seep',
             'placement': [{'type': 'minecraft:rarity_filter', 'chance': 8},
                           {'type': 'minecraft:in_square'},
                           {'type': 'minecraft:heightmap', 'heightmap': 'MOTION_BLOCKING_NO_LEAVES'},
                           {'type': 'minecraft:biome'}]})


def kit():
    for name, tex, edge in [('grass_cloak', 'husk', 'fiber'), ('bark_poncho', 'bark', 'taro_ring'),
                            ('hide_robe', 'nut', 'tip'), ('fur_coat', 'spruce', 'yam'),
                            ('hide_bracers', 'root', 'tip'), ('hide_leggings', 'chestnut', 'fiber')]:
        m = mesh()
        if name in ('hide_bracers', 'hide_leggings'):
            for s in (-1, 1):
                height = 7 if name == 'hide_bracers' else 11
                m.tier(2.65*s, 0, 0, 4.5, height, 4, tex)
                for t in (-1, 1):
                    m.tier(2.65*s, (height/2-.6)*t, 0, 4.9, 1.1, 4.4, edge)
            if name == 'hide_leggings':
                m.box(0, 5, 0, 10, 2, 4, edge)
        else:
            m.box(0, 0, 0, 8, 10, 4.25, tex)
            for s in (-1, 1):
                m.box(4.8*s, 2.2, 0, 2.6, 5.5, 4, tex)
                m.box(2.3*s, 5, 0, 3, 2, 4.75, edge)
                m.box(.45*s, 0, -2.25, .6, 9, .5, edge)
            for j in range(5):
                m.box(j*2-4, -5, 0, 1.7, 1.8+(j % 2), 4.5, edge)
        item(name, m.parts)
    for name, tex, h in [('hide_pouch', 'root', 7), ('gathering_basket', 'husk', 8),
                         ('spear_bag', 'tip', 12)]:
        m = mesh()
        w = 5 if name == 'spear_bag' else 9
        m.tier(0, -1, 0, w, h, w*.75, tex, top='spruce')
        for s in (-1, 1):
            m.tier(0, (h/2-.7)*s-1, 0, w+.6, 1, w*.75+.6, 'fiber')
        if name == 'spear_bag':
            for s in (-1, 1):
                m.branch(s, 4.5, 0, 3, -s*22.5, 'shaved', .85)
        elif name == 'gathering_basket':
            for s in (-1, 1):
                m.box(4.4*s, 4.7, 0, .8, 4, .8, 'cane')
            m.box(0, 6.5, 0, 9.5, .8, .8, 'cane')
        else:
            m.box(0, 1, -3.4, 7, 3.9, 1, 'nut')
            m.box(0, -.5, -4, 1.4, 1.4, 1.1, 'pith')
        item(name, m.parts, 1.1)


def field(name, m, scale=1):
    model('block/'+name, m.parts)
    variants(name, [('', name, 0)])
    write('items/'+name, {'model': {'type': 'minecraft:model', 'model': 'civilization:block/'+name}})


def basket():
    m = mesh(True)
    m.box(0, .5, 0, 10, 1, 8, 'husk')
    # Hollow weave, flaring out from a reinforced base to a bound rim.
    for y, w, d, h, tex in [(.75, 10.5, 8.5, 1, 'fiber'), (2.25, 11, 9, 2, 'husk'),
                            (3.75, 11.25, 9.25, 1, 'cane'), (5.5, 11.5, 9.5, 2.5, 'husk'),
                            (7.375, 12, 10, 1.25, 'fiber')]:
        for side in (-1, 1):
            m.box(0, y, side*(d-1)/2, w, h, 1, tex)
            m.box(side*(w-1)/2, y, 0, 1, h, d-2, tex)
    for side in (-1, 1):
        for x in (-3.5, 0, 3.5):
            m.box(x, 4, side*4.4, .7, 6, 1, 'fiber')
        m.box(side*5.25, 6.25, 0, 1.25, 10, 1.2, 'cane')
        m.box(side*4.1, 11.65, 0, 3.1, 1, 1.2, 'cane',
              rot=('z', -45*side, (side*4.1, 11.65, 0)))
    m.box(0, 12.75, 0, 6.8, 1, 1.2, 'cane')
    m.box(0, 12.75, 0, 4.5, 1.25, 1.4, 'fiber')
    model('block/gathering_basket', m.parts)
    variants('gathering_basket', [('', 'gathering_basket', 0)])


def hide_mat():
    m = mesh(True)
    for j in range(8):
        m.box(0, .6, j*1.85-6.5, 14, 1.15, 1.8, 'husk')
    m.box(0, 1.65, 0, 13, 1, 13, 'yam')
    for s in (-1, 1):
        m.box(6.6*s, 1.6, 0, 1.4, .94, 8, 'nut')
        for i in range(4):
            m.box(5.8*s, 2.2, i*3-4.5, 1.4, .32, .5, 'fiber')
    m.box(0, 2.8, 5, 12, 1.4, 3.2, 'nut')
    field('hide_mat', m)


def camp():
    hide_mat()
    m = mesh(True)
    for s in (-1, 1):
        m.box(0, .35, 4.4*s, 7, .65, .65, 'fiber')
        m.box(4.6*s, .35, 0, .65, .65, 6.8, 'fiber')
        for t in (-1, 1):
            m.box(4*s, .35, 4*t, 2.2, .65, .65, 'fiber', rot=('y', s*t*45, (4*s, .35, 4*t)))
    m.branch(-5, 0, 4, 10, -22.5, 'shaft', 1)
    m.branch(-1.3, .5, 4, 9, 0, 'fiber', .5)
    field('snare', m)
    m = mesh(True)
    for j in range(9):
        m.box(0, .9, j*1.7-6.8, 14, 1.7, 1.6, 'husk' if j % 3 else 'fiber')
    for s in (-1, 1):
        m.box(4.5*s, 1.55, 0, .8, .65, 15, 'bark')
    m.box(0, 2.3, 5, 12, 1.4, 4, 'yam')
    field('straw_mat', m)
    m = mesh(True)
    for s in (-1, 1):
        m.box(s*6, 8, 0, 2, 16, 2, 'shaft')
        for i in (1, 14):
            m.box(s*6, i, 0, 2.3, 1.1, 2.3, 'fiber')
    model('block/shelter_post', m.parts)
    variants('shelter_post', [('', 'shelter_post', 0)])
    m = mesh(True)
    for j in range(7):
        m.box(j*2.3-6.9, 2, 0, 2.35, 2.25+(j % 3)*.35, 16, 'husk' if j % 3 else 'yam')
    for s in (-1, 1):
        m.box(0, .9, s*5.5, 16, 1.8, 1.6, 'shaft')
    model('block/shelter_roof', m.parts)
    variants('shelter_roof', [('', 'shelter_roof', 0)])
    m = mesh()
    for s in (-1, 1):
        m.box(s*4.8, -.5, 0, 1, 10, 1, 'cane')
        m.box(s*3, 4.5, 0, 7.5, 1.5, 10, 'husk', rot=('z', -s*22.5, (s*3, 4.5, 0)))
    item('shelter', m.parts)


def lights():
    for lit in (False, True):
        suffix = '_lit' if lit else ''
        m = mesh(True)
        for x, z, height, surface in [(-.77, -.66, 12.5, 'shaft'), (.76, -.6, 12.1, 'bark'),
                                     (-.12, .73, 13.1, 'shaved')]:
            m.box(x, height/2, z, 1.45, height, 1.4, surface, top='char' if lit else 'shaved')
        for y in (3.3, 8.6, 9.5):
            m.tier(0, y, 0, 3.8, .8, 3.7, 'fiber')
        m.tier(0, 11, 0, 4.4, 2.1, 4.2, 'char' if lit else 'bark')
        if lit:
            m.layers(12.05, [(.7, 3.8, 'cinder'), (1.3, 3.1, 'glow'), (1.2, 1.9, 'gold')])
            m.box(.45, 15.65, 0, .85, 1.35, 1.1, 'glow')
            m.box(-1.72, 13.48, .3, .64, 1.95, .81, 'gold')
        model('block/bundle_torch'+suffix, m.parts)

        m = mesh(True)
        m.layers(0, [(1, 6.8, 'slate'), (1.4, 9, 'stone_rim'), (.35, 7.25, 'kernel')])
        for sign in (-1, 1):
            m.box(sign*4, 2.75, 0, 1.1, .7, 5.3, 'stone_rim')
            m.box(0, 2.75, sign*4, 5.3, .7, 1.1, 'stone_rim')
        m.box(0, 3.45, 0, 1.05, 1.4, 1, 'char' if lit else 'fiber')
        if lit:
            m.layers(4.15, [(.5, 1.6, 'cinder'), (1.32, 1.9, 'glow'), (1.28, .9, 'gold')])
        model('block/grease_lamp'+suffix, m.parts)

    for name in ('bundle_torch', 'grease_lamp'):
        variants(name, [('lit=false', name, 0), ('lit=true', name+'_lit', 0)])
        torch = name == 'bundle_torch'
        first = {'rotation': [0, 30, -15 if torch else 0],
                 'translation': [-1.6, 4.7 if torch else 6.4, 0], 'scale': [.74]*3}
        third = {'rotation': [0, 45, 0], 'translation': [0, 3.2, 0], 'scale': [.68]*3}
        for suffix in ('', '_lit'):
            write('models/item/'+name+suffix, {'parent': 'civilization:block/'+name+suffix,
                  'display': {'gui': {'rotation': [20, 330, 25 if torch else 0],
                              'translation': [0, 0 if torch else 3.6, 0],
                              'scale': [.96 if torch else 1.35]*3},
                              'firstperson_righthand': first, 'firstperson_lefthand': first,
                              'thirdperson_righthand': third, 'thirdperson_lefthand': third}})

        def part(suffix):
            return {'type': 'minecraft:model', 'model': 'civilization:item/'+name+suffix}
        write('items/'+name, {'model': {'type': 'minecraft:range_dispatch',
              'property': 'minecraft:custom_model_data', 'index': 0, 'fallback': part(''),
              'entries': [{'threshold': 1, 'model': part('_lit')}]}})


if __name__ == '__main__':
    pelts()
    materials()
    bones()
    fishing()
    kit()
    basket()
    camp()
    lights()
