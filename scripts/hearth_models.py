"""Generate hearth cooking equipment, food on the fire, and coal beds."""
import json
from math import sin, cos, radians
from forage_models import Mesh, ROOT, item, model, resource, write
from forage_textures import png, texture


def equipment():
    parts = []
    m = Mesh(parts)
    m.box(0, -1.5, 0, .78, 13, .78, 'shaft')
    for y, w, mat in [(-7.3, 1, 'bark'), (-6, .9, 'twig'), (5.5, .76, 'shaved'),
                      (6.5, .51, 'fiber'), (7.5, .28, 'shaved')]:
        m.box(0, y, 0, w, 1, w, mat)
    item('roasting_spit', parts)
    parts = []
    m = Mesh(parts)
    for side in (-1, 1):
        m.tier(5.2*side, -3.45, 0, 3.2, 4.1, 5, 'stone_rim')
    m.tier(0, -.5, 0, 15, 2, 7.6, 'stone_rim', top='slate')
    m.tier(-.24, .69, 0, 14.1, .38, 6.72, 'slate')
    for x, z, w in [(-5, 2.4, 1.5), (2, -2.6, 2.4), (5.8, .65, .95)]:
        m.box(x, .92, z, w, .1, .36, 'stone_rim')
    item('griddle', parts)
    parts = []
    m = Mesh(parts)
    m.tier(0, -.45, 0, 9.5, 4, 7, 'char')
    m.tier(-.4, 2, 0, 7.3, 1, 5.3, 'soot')
    for x in (-2, 0, 2):
        m.box(x, 2.51, 0, .53, .2, 4.5, 'char')
    item('burnt_food', parts, 1.25)
    parts = []
    m = Mesh(parts, rotation=('z', 22.5))
    m.layers(-4, [(1.3, 5.4, 'nut'), (4.4, 8, 'skin'), (1.7, 6.2, 'skin'),
                  (1, 3.75, 'nut'), (.75, 1.5, 'kernel')])
    m.box(-.5, .3, 4, .76, 4, .24, 'kernel')
    item('hazelnut_kernel', parts, 1.27)
    for name in ['roasting_spit', 'hazelnut_kernel']:
        resource('recipe/'+name, {'type': 'civilization:'+name})
    resource('recipe/griddle', {'type': 'minecraft:crafting_shapeless', 'category': 'misc',
             'ingredients': ['civilization:basalt_chunk']*3,
             'result': {'id': 'civilization:griddle', 'count': 1}})


def fish(m, done, salmon):
    back = 'toast' if done else ('trout' if salmon else 'cod')
    side = ('honey' if salmon else 'nut') if done else ('coral' if salmon else 'silver')
    belly = 'kernel' if done else 'pearl'
    m.box(.5, 0, 0, 8.5, 3.9, 2.7, side)
    m.box(.4, 1.79, 0, 7.6, 1.05, 2.82, back)
    m.box(1, -1.84, 0, 7, .87, 2.78, belly)
    m.box(5.35, 0, 0, 2.15, 3.25, 2.37, back)
    m.box(6.6, -.65, 0, 1, 1.3, 2.06, belly)
    m.box(-4.65, 0, 0, 1.94, 2.6, 1.62, side)
    m.box(-5.9, .15, 0, 1.4, 1.64, .88, back)
    for s in (-1, 1):
        m.box(-6.87, s*1.13, 0, 1.48, 2.28, .58, back, rot=('z', 22.5*s, (-6.6, 0, 0)))
        m.box(5.53, .52, 1.22*s, .93, .93, .18, 'kernel')
        m.box(5.61, .52, 1.34*s, .56, .57, .15, 'soot')
        m.box(2.35, -.68, 1.39*s, 1.95, .74, .3, back, rot=('z', 22.5, (2.35, -.68, 0)))
        for x in (-2.8, -.6, 1.6):
            m.box(x, .48, 1.36*s, .47, 1.87, .1, 'toast' if done else belly,
                  rot=('z', -22.5, (x, .48, 0)))
    m.box(-1.6, 2.7, 0, 3, 1.15, .55, back, rot=('z', 22.5, (-1.6, 2.7, 0)))


def meat(m, done, kind):
    skin = 'roast' if done else {'porkchop':'rose', 'chicken':'skin', 'rabbit':'rose'}.get(kind, 'red')
    fat = 'nut' if done else 'pith'
    leg = kind in ('chicken','rabbit','mutton')
    if leg:
        m.box(-4, 0, 0, 6, 1.45, 1.55, 'pearl')
        for s in (-1, 1):
            m.tier(-6.5, .77*s, 0, 1.67, 1.55, 2.35, 'pith')
        m.tier(-1.5, 0, 0, 4.1, 3.4, 3.4, skin)
    x = 2 if leg else 0
    m.tier(x, 0, 0, 7.55 if leg else 11.6, 5.4, 4.45, skin)
    m.tier(x+.3, 2.75, 0, 5.78 if leg else 9.24, 1.2, 3.83, fat)
    m.tier(x-.42, -2.74, 0, 5.62 if leg else 8.72, 1, 3.64, skin)
    for s in (-1, 1):
        for j in range(3):
            m.box(x+(j-1)*1.84, .39 if j==1 else -.25, s*2.24, .53, 3.2, .14,
                  'char' if done else fat, rot=('z', -22.5, (x+(j-1)*1.84, 0, 0)))
    if not leg:
        m.tier(-4.93, .05, 0, 2.3, 3.9, 4.7, fat)


def food():
    for kind in ['salmon','cod','porkchop','chicken','rabbit','mutton','beef']:
        for done in (False, True):
            parts = []
            if kind in ('salmon', 'cod'):
                fish(Mesh(parts), done, kind=='salmon')
            else:
                meat(Mesh(parts), done, kind)
            model('block/hearth_'+('cooked_' if done else '')+kind, parts)
    parts = []
    m = Mesh(parts)
    m.box(0, 0, 0, 2.7, 10, 2.7, 'twig')
    for level in range(4):
        for j in range(6):
            a = radians(j*60+level*30)
            x, z = cos(a)*(3.6-level*.46), sin(a)*(3.6-level*.46)
            m.tier(x, -4+level*2.51, z, 2.87, 1.04, 2.87, 'scale', top='scale_tip')
            if level<3:
                m.tier(.82*x, -3+level*2.51, .82*z, 1.12, 1.19, 1.12, 'kernel')
    model('block/hearth_open_cone', parts)
    item('empty_pine_cone', [part for part in parts if part['faces']['up']['texture']!='#kernel'], 1.14)


def embers():
    for hot_ash in (True, False):
        name = 'block/hearth_'+('hot_ash' if hot_ash else 'coals')
        parts = []
        m = Mesh(parts, (8, 0, 8))
        m.tier(0,.61,0,15.92,1.22,15.34,'cinder')
        m.tier(0,1.22,0,11.75,.65,10.5,'glow')
        for j in range(4):
            for i in range(4):
                x, z = (i-1.5)*2.87, (j-1.5)*2.56
                height = .36+((i*3+j)%5)*.136
                m.box(x, 1.54+height/2, z, 2.56, height, 2.21,
                      'cinder' if hot_ash else 'soot', rot=('y',22.5 if i%2 else 0,(x,0,z)))
        if not hot_ash:
            for j in (-1, 1):
                m.box(.32*j, 2.88, 2*j, 9.3, 1.9, 1.72, 'char', top='soot',
                      rot=('y', -22.5, (0,0,0)))
                m.box(2*j, 4.38, 0, 1.61, 1.55, 8.6, 'soot', top='char',
                      rot=('y', -22.5, (0,0,0)))
        for f in parts[3:6]:
            f['light_emission']=8 if hot_ash else 14
        model(name,parts)
        if not hot_ash:
            path=ROOT/'models/block/hearth_coals.json'
            data=json.loads(path.read_text())
            fire=json.loads((ROOT/'models/block/hearth_roaring.json').read_text())
            data['textures']['fire']=fire['textures']['fire']
            data['render_type']='minecraft:cutout'
            for plane in fire['elements'][1:3]:
                plane['from']=[3,2.4,8]
                plane['to']=[13,11.7,8]
                data['elements'].append(plane)
            write('models/'+name,data)


if __name__ == '__main__':
    for name, spec in {
        'slate':'555363 speck 767787','stone_rim':'383844 speck 626370',
        'soot':'25212a ember 151217','glow':'fa6020 ember ffb733',
        'cinder':'726666 speck a29589','skin':'d89663 grain',
        'coral':'ed7658 speck ffaa78','silver':'ccc4a6 speck e8dccd',
        'trout':'385555 speck 223036','cod':'897553 speck 554438',
        'red':'b43736 speck ed6359','rose':'e38388 speck ffad9a',
        'roast':'a84720 speck e88839'
    }.items():
        png(ROOT/f'textures/block/forage_{name}.png',texture(name,spec))
    equipment()
    food()
    embers()
