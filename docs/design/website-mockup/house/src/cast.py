"""The people of the film and the things they hold. Seven different people (a homeowner and six trades), no two alike in build,
skin, hair, colours or tools. Nobody wears Laftly's green or carries its mark: Laftly does not do the work.

build(M) makes them all, hidden. Each prop is a small group under an empty whose origin is where a hand grips it."""
import math
import bpy
from mathutils import Vector, Matrix
import people as pp

LOOKS = {
    # H, the homeowner: medium build, brown skin, dark bun; mustard cardigan open over a white tee, jeans, flat shoes
    'H':  dict(k=0.94, sh=0.9, hip=1.05, belly=0.96, skin='#9A6A48', hair='#241A16', style='bun', top='#C9A036', open='#F1EEE6', sleeve='long', bottom='#4A6283', boot='#8A6B4E', belt=False),
    # W1, garage door: slim man, light tan, navy cap, light blue work shirt, tool belt
    'W1': dict(k=1.0, sh=1.0, hip=0.97, belly=0.95, skin='#C99A74', hair='#4A3323', style='cap', cap='#2B3F5E', top='#8FAFC8', sleeve='short', bottom='#39424E', boot='#5A3F2A', belt=True, kneepads=True),
    # W2, plumber: sturdy broad-shouldered woman, black skin, short natural hair; terracotta bib overalls over a grey tee
    'W2': dict(k=0.95, sh=1.08, hip=1.1, belly=1.08, skin='#4E3226', hair='#15110F', style='curly', top='#9A9C9E', sleeve='short', bottom='#B5583A', bib=True, boot='#3B3029', belt=False, kneepads=True),
    # W3, electrician: tall thin older man, pale, grey hair and short grey beard; navy polo, khaki trousers
    'W3': dict(k=1.07, sh=0.94, hip=0.92, belly=0.9, skin='#E6C1A6', hair='#B9B6B0', style='short', beard='#B9B6B0', top='#2C3E63', sleeve='short', bottom='#B7A47C', boot='#4A3526', belt=True, pouch=False),
    # W4, AC technician: tall woman, light brown skin, long black ponytail through a tan cap; grey vest over cream long sleeves, charcoal trousers
    'W4': dict(k=1.03, sh=0.9, hip=1.02, belly=0.92, skin='#B98A62', hair='#14110E', style='cap_pony', cap='#C8AD7F', top='#E9E1CE', open='#8C9096', sleeve='long', bottom='#3A3D42', boot='#2E2A27', belt=True, pouch=False),
    # W5, handyman: stocky heavy man, medium tan, bald, short black beard; red and black check shirt, sleeves rolled, tan canvas trousers
    'W5': dict(k=0.98, sh=1.14, hip=1.12, belly=1.24, skin='#B4835C', hair='#1B1714', style='bald', beard='#1B1714', top='#A63A30', check='#1E1A1A', sleeve='short', bottom='#B49A6C', boot='#3A2C22', belt=True),
    # W6, yard: wiry woman, sun-browned, grey plait, wide straw hat; faded denim shirt, tan shorts (drawn as tan trousers at this scale), boots
    'W6': dict(k=0.92, sh=0.88, hip=0.96, belly=0.88, skin='#A9744F', hair='#A9A6A0', style='straw', top='#7F9DB8', sleeve='long', bottom='#C2A878', boot='#5E4630', belt=True, pouch=False),
}


def _group(name, parts):
    from lib import empty
    e = empty(name, (0, 0, 0)); e.rotation_mode = 'QUATERNION'
    for o in parts:
        o.parent = e
    return e


def props(M):
    """Things held or set down. Built with the grip at the origin; a hand's -Z runs out through the fingers, +Y is the palm's front."""
    from lib import pbr, box, cyl, tube, lathe, emit
    P = {}
    red = pbr('p_red', '#B33A2B', 0.45, coat=0.2); yel = pbr('p_yel', '#E0B23A', 0.5); blk = M['black']; st = M['steel']; sd = M['steel_d']
    blue = pbr('p_blue', '#3E68A8', 0.5); grey = pbr('p_grey', '#8C9096', 0.6); white = pbr('p_white', '#EFEBE2', 0.5)
    screen = emit('p_screen', '#DDE8F2', 1.6)
    P['clicker'] = _group('p_clicker', [box('pc_body', (-0.022, -0.012, -0.11), (0.022, 0.012, -0.03), grey, 0.008), box('pc_btn', (-0.012, 0.012, -0.09), (0.012, 0.016, -0.066), white, 0.003)])
    P['phone'] = _group('p_phone', [box('pp_body', (-0.04, -0.006, -0.17), (0.04, 0.006, -0.01), blk, 0.006), box('pp_scr', (-0.034, 0.006, -0.162), (0.034, 0.0075, -0.02), screen, 0.0)])
    P['wrench'] = _group('p_wrench', [tube('pw_h', [(0, 0, -0.04), (0, 0, -0.33)], 0.013, st, smooth=False), cyl('pw_head', (0, -0.02, -0.33), 0.03, 0.04, st, axis='y', bev=0.004)])
    P['pipewrench'] = _group('p_pipewrench', [tube('ppw_h', [(0, 0, 0.06), (0, 0, -0.34)], 0.018, red, smooth=False), box('ppw_j1', (-0.02, -0.03, -0.44), (0.02, 0.05, -0.34), red, 0.006),
                                              box('ppw_j2', (-0.016, 0.035, -0.5), (0.016, 0.055, -0.4), st, 0.004), box('ppw_j3', (-0.016, -0.03, -0.47), (0.016, -0.008, -0.42), st, 0.004)])
    P['bucket'] = _group('p_bucket', [lathe('pb_b', [(0, 0), (0.12, 0), (0.15, 0.26), (0.155, 0.26), (0.155, 0.275), (0.14, 0.275), (0.11, 0.012), (0, 0.012)], (0, 0, 0), M['galv'], 28)])
    P['torch'] = _group('p_torch', [cyl('pt_b', (0, 0, 0.02), 0.022, 0.16, yel, axis='x', bev=0.004), cyl('pt_h', (0.16, 0, 0.02), 0.032, 0.045, blk, axis='x', bev=0.004),
                                    cyl('pt_l', (0.2, 0, 0.02), 0.027, 0.006, emit('p_torchl', '#FFF2D0', 9.0), axis='x', bev=0)])
    P['driver'] = _group('p_driver', [tube('pd_h', [(0, 0, 0.03), (0, 0, -0.08)], 0.018, yel, smooth=False), tube('pd_s', [(0, 0, -0.08), (0, 0, -0.2)], 0.006, st, smooth=False)])
    P['plate'] = _group('p_plate', [box('ppl', (-0.045, -0.006, -0.07), (0.045, 0.004, 0.07), white, 0.006), box('ppl_t', (-0.01, 0.004, -0.02), (0.01, 0.014, 0.02), white, 0.003)])
    P['bag'] = _group('p_bag', [box('pbg', (-0.2, -0.11, 0), (0.2, 0.11, 0.17), pbr('p_bagm', '#4B4136', 0.85, bump=0.3, bscale=300), 0.03), box('pbg_in', (-0.17, -0.08, 0.14), (0.17, 0.08, 0.175), blk, 0.01),
                                tube('pbg_t', [(-0.12, 0.02, 0.16), (-0.05, 0.03, 0.26)], 0.012, yel, smooth=False), tube('pbg_t2', [(0.08, -0.03, 0.16), (0.13, -0.01, 0.24)], 0.008, st, smooth=False)])
    P['gauges'] = _group('p_gauges', [box('pg_m', (-0.11, -0.02, -0.1), (0.11, 0.02, -0.04), M['brass'], 0.008), cyl('pg_b', (-0.06, 0.02, -0.01), 0.05, 0.02, blue, axis='y', bev=0.004),
                                      cyl('pg_r', (0.06, 0.02, -0.01), 0.05, 0.02, red, axis='y', bev=0.004), cyl('pg_bf', (-0.06, 0.04, -0.01), 0.04, 0.004, white, axis='y', bev=0), cyl('pg_rf', (0.06, 0.04, -0.01), 0.04, 0.004, white, axis='y', bev=0),
                                      tube('pg_hook', [(0, 0, -0.04), (0, 0, 0.03), (0, -0.03, 0.05)], 0.006, st),
                                      tube('pg_hb', [(-0.08, 0, -0.1), (-0.1, 0.0, -0.3), (-0.07, 0.03, -0.5)], 0.011, blue), tube('pg_hr', [(0.08, 0, -0.1), (0.1, 0.0, -0.32), (0.06, 0.03, -0.52)], 0.011, red)])
    body = pbr('p_acbody', '#D9D6CC', 0.45)
    P['panel'] = _group('p_panel', [box('ppn', (-0.36, -0.012, 0.0), (0.36, 0.012, 0.66), body, 0.01)] + [box('ppn_l', (-0.3, 0.012, 0.08 + i * 0.07), (0.3, 0.02, 0.1 + i * 0.07), body, 0.003) for i in range(8)])
    P['lever'] = _group('p_lever', [box('plv', (0.0, -0.012, -0.01), (0.03, 0.012, 0.09), blk, 0.006)])
    P['drill'] = _group('p_drill', [box('pdr_b', (-0.03, -0.02, -0.06), (0.03, 0.2, 0.01), yel, 0.012), box('pdr_g', (-0.024, -0.02, -0.2), (0.024, 0.03, -0.05), blk, 0.01), box('pdr_bat', (-0.035, -0.04, -0.25), (0.035, 0.06, -0.2), blk, 0.008),
                                    cyl('pdr_c', (0, 0.2, -0.025), 0.022, 0.04, blk, axis='y', bev=0.004), tube('pdr_bit', [(0, 0.24, -0.025), (0, 0.33, -0.025)], 0.005, st, smooth=False)])
    P['level'] = _group('p_level', [box('plv2', (-0.3, -0.012, -0.03), (0.3, 0.012, 0.03), yel, 0.006), box('plv2v', (-0.04, -0.013, -0.012), (0.04, 0.013, 0.012), pbr('p_vial', '#CFE6B0', 0.2), 0.003)])
    P['wedge'] = _group('p_wedge', [box('pwd', (-0.12, -0.04, 0.0), (0.12, 0.04, 0.05), M['oak_x'], 0.006)])
    P['key'] = _group('p_key', [tube('pk_s', [(0, 0, 0.0), (0, 0, -0.95)], 0.012, sd, smooth=False), tube('pk_t', [(-0.16, 0, 0.0), (0.16, 0, 0.0)], 0.014, sd, smooth=False), box('pk_f', (-0.02, -0.006, -1.0), (0.02, 0.006, -0.95), sd, 0.003)])
    P['valvebox'] = _group('p_valvebox', [box('pvb', (-0.17, -0.12, 0.0), (0.17, 0.12, 0.03), pbr('p_vb', '#3C3E3B', 0.8), 0.01), cyl('pvb_h', (0, 0, 0.03), 0.03, 0.004, blk, bev=0)])
    for e in P.values():
        hide(e, True)
    return P


def hide(e, h):
    for o in e.children_recursive:
        o.hide_render = h; o.hide_viewport = h


def side_door(R):
    """Give the everyday door a hinge so the homeowner can come out through it (world pose at rest is unchanged)."""
    from lib import D
    names = [o for o in D.objects if o.name.split('.')[0] in ('sd_slab', 'sd_panel', 'sd_lite', 'sd_knob', 'sd_plate')]
    e = D.objects.new('sd_hinge', None); bpy.context.scene.collection.objects.link(e)
    e.location = (0.03, -1.45, 0.0)
    bpy.context.view_layer.update()
    for o in names:
        mw = o.matrix_world.copy(); o.parent = e; o.matrix_world = mw
    R['sd_hinge'] = e


def build(M, R, who=None):
    R['people'] = {n: pp.build(n, lk, M) for n, lk in LOOKS.items() if who is None or n in who}
    for f in R['people'].values():
        pp.show(f, False)
    R['props'] = props(M)
    if 'figure' in R: side_door(R)
    return R['people'], R['props']
