"""Scene assembly, light, cameras, states and rendering for the Laftly hero miniature.
usage: python3 stage.py --view hero --state home --res 1440x900 --spp 96 --out ../stills/x.png"""
import sys, os
if any(a.startswith("timbers:") for a in sys.argv):      # the About page timbers have their own script
    os.execv(sys.executable, [sys.executable, "-u", os.path.join(os.path.dirname(os.path.abspath(__file__)), "timbers.py")])
import bpy, sys, os, math, time, argparse
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mathutils import Vector
import lib, house, rooms
from lib import srgb, D
R, L = house.R, rooms.L
PAGE = (0xF7, 0xF5, 0xF0)
S = bpy.context.scene


def build():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    global S
    S = bpy.context.scene
    M = house.materials()
    house.build(M)
    rooms.build(M)
    import marks; marks.build(M)
    # the toolbox and the stepladder can be carried: give each its own handle (world pose unchanged)
    kids = list(R['kit'].children)
    R['kit_tb'] = rooms._regroup([o for o in kids if o.name.split('.')[0] in ('tb_body', 'tb_tray', 'tb_lid', 'tb_handle')], 'kit_tb', TB_HOME, R['kit'])
    R['kit_ld'] = rooms._regroup([o for o in kids if o.name.startswith('sl_')], 'kit_ld', LD_HOME, R['kit'])
    # shadow catcher: the page
    bpy.ops.mesh.primitive_plane_add(size=120, location=(2, 0, -0.55))
    g = bpy.context.object; g.name = 'page'; g.is_shadow_catcher = True
    g.data.materials.append(lib.pbr('page', '#F7F5F0', 0.9))
    # world: soft ivory studio sky
    w = D.worlds.new('w'); S.world = w; w.use_nodes = True
    nt = w.node_tree; nt.nodes.clear()
    out = nt.nodes.new('ShaderNodeOutputWorld'); bg = nt.nodes.new('ShaderNodeBackground')
    tc = nt.nodes.new('ShaderNodeTexCoord'); sep = nt.nodes.new('ShaderNodeSeparateXYZ')
    ramp = nt.nodes.new('ShaderNodeMix'); ramp.data_type = 'RGBA'
    mr = nt.nodes.new('ShaderNodeMapRange'); mr.inputs['From Min'].default_value = -0.2; mr.inputs['From Max'].default_value = 0.7
    nt.links.new(tc.outputs['Generated'], sep.inputs[0]); nt.links.new(sep.outputs['Z'], mr.inputs['Value'])
    nt.links.new(mr.outputs[0], ramp.inputs['Factor'])
    ramp.inputs['A'].default_value = srgb('#F3E9DA'); ramp.inputs['B'].default_value = srgb('#DCE7F2')
    nt.links.new(ramp.outputs['Result'], bg.inputs['Color']); nt.links.new(bg.outputs[0], out.inputs[0])
    bg.inputs['Strength'].default_value = 1.0
    R['world_bg'] = bg; R['world_ramp'] = ramp
    sd = D.lights.new('sun', 'SUN'); sd.energy = 4.0; sd.angle = math.radians(4); sd.color = srgb('#FFDFB8')[:3]
    so = D.objects.new('sun', sd); S.collection.objects.link(so); R['sun'] = so
    cd = D.cameras.new('cam'); co = D.objects.new('cam', cd); S.collection.objects.link(co); S.camera = co
    cd.sensor_width = 36; cd.clip_start = 0.5; cd.clip_end = 400
    R['cam'] = co
    # garage interior light (linked practical)
    rooms.lamp('g_l', (-2.5, 1.0, 2.35), 0.0, '#FFE2B8', 0.15)
    # cycles
    S.render.engine = 'CYCLES'
    c = S.cycles
    c.device = 'CPU'; c.use_adaptive_sampling = True; c.adaptive_threshold = 0.015
    c.use_denoising = True; c.denoiser = 'OPENIMAGEDENOISE'; c.denoising_input_passes = 'RGB_ALBEDO_NORMAL'
    try: c.denoising_prefilter = 'ACCURATE'
    except Exception: pass
    c.max_bounces = 6; c.diffuse_bounces = 3; c.glossy_bounces = 3; c.transmission_bounces = 4; c.transparent_max_bounces = 10
    c.caustics_reflective = False; c.caustics_refractive = False; c.sample_clamp_indirect = 6.0
    c.filter_width = 1.5
    S.render.film_transparent = True
    S.render.threads_mode = 'AUTO'
    dev = os.environ.get('LAFTLY_DEV', 'CPU')          # CPU, or a graphics-card type: OPTIX CUDA HIP ONEAPI
    if dev != 'CPU':
        pr = bpy.context.preferences.addons['cycles'].preferences
        pr.compute_device_type = dev; pr.refresh_devices()
        for d in pr.devices: d.use = d.type == dev
        if not any(d.use for d in pr.devices): raise SystemExit('no ' + dev + ' card found')
        c.device = 'GPU'
        print('CARD', [d.name for d in pr.devices if d.use], flush=True)
    S.render.image_settings.file_format = 'PNG'; S.render.image_settings.color_mode = 'RGBA'
    S.render.use_persistent_data = dev == 'CPU'        # a 4 GB card cannot hold the last frame's scene while the next one loads
    if dev != 'CPU':
        try: c.denoising_use_gpu = False               # same cleaner, run by the processor: leaves the card more room
        except Exception as e: print('denoise pref', e)
    S.view_settings.view_transform = 'AgX'
    try: S.view_settings.look = 'AgX - Medium High Contrast'
    except Exception as e: print('look', e)
    S.view_settings.exposure = -0.45
    S.render.use_motion_blur = True; S.render.motion_blur_shutter = 0.5
    # Keys are written at frame f and f+1. Blender 5 actions are layered (no action.fcurves), so instead of editing curves:
    # new keys are linear, and the shutter opens AT the frame, so the blur always lies between two real keys.
    S.render.motion_blur_position = 'START'
    try: bpy.context.preferences.edit.keyframe_new_interpolation_type = 'LINEAR'
    except Exception as e: print('interp pref', e)
    return M


# ------------------------------------------------------------------ cameras
# target xyz, azimuth (deg, 0 = square-on from the open front, + = round to the right), elevation, distance, lens, shift
VIEWS = {
    'dusk':     dict(t=(2.2, -1.9, 2.5), az=2, el=11.5, d=68, lens=100, f=0.16, fe=(0.05, 0.03)),
    'clean':    dict(t=(3.5, 1.6, 1.15), az=5, el=13, d=13.5, lens=100, f=1.2),
    'card':     dict(t=(3.68, 1.6, 1.32), az=14, el=30, d=8.6, lens=100, f=0.8),
    'business': dict(t=(-3.3, -5.7, 0.75), az=40, el=12, d=26, lens=100, f=0.7),        # van and open garage in the upper right; lower-left third is street and base
    'how_wide': dict(t=(-0.7, -5.0, 0.7), az=25, el=18, d=31, lens=100, f=0.7),          # garage in the left 55%, lawn and street to the right
    'yard':   dict(t=(5.0, -4.0, 0.4), az=24, el=16, d=30, lens=100, f=0.6),
    # story 'near' views: a gentle push from W toward each cure (same side of the house, no swing), subject kept above mid-frame
    'n_heater': dict(t=(1.25, 1.9, 0.95), az=12, el=11, d=19, lens=100, f=0.5, fe=(0.14, 0.07)),
    'n_fan':    dict(t=(4.3, 1.8, 5.15), az=16, el=11, d=20, lens=100, f=0.5, fe=(0.14, 0.07)),
    'n_lamps':  dict(t=(6.6, 1.6, 0.9), az=20, el=12, d=27, lens=100, f=0.5, fe=(0.14, 0.07)),
    'n_ac':     dict(t=(8.9, 0.6, 0.55), az=38, el=13, d=24, lens=100, f=0.5, fe=(0.14, 0.07)),
    'n_gate':   dict(t=(6.1, -5.6, 0.0), az=30, el=14, d=24, lens=100, f=0.5, fe=(0.14, 0.07)),
    'car':    dict(t=(-2.5, -4.9, 0.8), az=40, el=14, d=12, lens=100, f=0.6),
    'hero':   dict(t=(2.2, -1.9, 2.5), az=27, el=13, d=68, lens=100, f=0.16, fe=(0.05, 0.03)),
    'story':  dict(t=(-2.75, -4.6, 0.95), az=25, el=18, d=27.5, lens=100, f=0.7),
    'heater': dict(t=(1.2, 1.7, 1.0), az=-2, el=11, d=14.5, lens=100, f=1.3, fo=0.9),
    'garage': dict(t=(-3.0, -3.2, 1.3), az=-28, el=10, d=31, lens=100, f=0.45),
    'fan':    dict(t=(4.3, 1.9, 5.3), az=9, el=10, d=13.5, lens=100, f=1.8, fo=-0.3),
    'lamps':  dict(t=(6.8, 2.2, 1.4), az=12, el=10, d=24, lens=100, f=0.45),
    'ac':     dict(t=(9.2, 0.95, 1.5), az=56, el=27, d=7.6, lens=100, f=1.6),      # still only: unit top and the dial both large
    'gate':   dict(t=(6.1, -6.6, 0.75), az=34, el=12, d=17, lens=100, f=0.45),
}


def set_cam(v, fstop=None):
    co = R['cam']; cd = co.data
    az, el = math.radians(v['az']), math.radians(v['el'])
    t = Vector(v['t'])
    pos = t + v['d'] * Vector((math.sin(az) * math.cos(el), -math.cos(az) * math.cos(el), math.sin(el)))
    co.location = pos
    co.rotation_euler = (t - pos).to_track_quat('-Z', 'Y').to_euler()
    FE[0], FE[1] = v.get('fe', (0.16, 0.085))
    cd.lens = v['lens']; cd.shift_x = v.get('sx', 0); cd.shift_y = v.get('sy', 0)
    f = v.get('f', fstop)
    cd.dof.use_dof = bool(f)
    if f:
        cd.dof.focus_distance = v['d'] + v.get('fo', 0.0); cd.dof.aperture_fstop = f


# ------------------------------------------------------------------ states
HOME = dict(wh=1.0, drip=0.0, door=1.0, crook=0.0, fan=26 / 30, fan_tilt=0.0, tilt_dir=0.0, lamps=1.0, level=1.0, ac=50 / 55, ac_temp=1.0, gate_sag=0.0, gate_swing=0.0,
            car_lights=0.0, garage_light=0.6, tired=0.0, prac=1.0, shutter=0.0, van=0.0, van_x=-2.8, fig=0.0, fig_step=2, fig_pos=None, bob=0.0, tb=None, ld=None, kit=0.0, arm=0.0, car_s=None, car_hide=0.0, dark=0.0, flowers=1.0, lampk=1.0, carriage=0.0, haze=0.0, haze_phase=0.0, green_r=-5.0, sprinkle=0.0, spr_phase=0.0, no_ground=0.0, stride=0.0, look=0.25, messy=0.0, card=0.0, dusk=0.0, van_y=-8.72, van_rot=180.0, wind=0.6, phase=0.0, sun_az=-40.0, sun_el=33.0)
WRONG = dict(wh=0.0, drip=0.45, door=0.45, crook=math.radians(9), car_s=0.0, car_hide=1.0, car_lights=0.0, fan=0.0, fan_tilt=math.radians(8), wind=0.0, lamps=0.0,
             ac=0.0, ac_temp=0.0, haze=1.0, gate_sag=math.radians(10), gate_swing=math.radians(28), tired=1.0, prac=0.12, shutter=math.radians(30),
             garage_light=0.1, dark=1.0, lampk=2.6, flowers=0.35)
REPAIR = dict(WRONG, van=1.0, fig=1.0, kit=1.0, arm=0.0, garage_light=0.5)
GARAGE_FIXED = dict(WRONG, van=1.0, fig=1.0, kit=1.0, arm=-0.9, door=1.0, crook=0.0, garage_light=1.0)
PRISTINE = dict(door=0.0, car_hide=1.0, garage_light=0.5, car_lights=0.0, carriage=1.0, flowers=1.25, tired=-0.25)
DUSK = dict(PRISTINE, no_ground=1.0, dusk=1.0, level=0.42, sun_el=7.0, sun_az=-70.0, prac=2.0, lampk=1.5, carriage=1.6, garage_light=0.9)
MESSY = dict(PRISTINE, messy=1.0, prac=0.6)
CLEAN = dict(PRISTINE)
CARD = dict(PRISTINE, card=1.0, prac=2.4)
BUSINESS = dict(PRISTINE, van=1.0, van_x=-2.2, van_y=-5.6, van_rot=90.0, kit=1.0, door=1.0, garage_light=1.0)
HOW = dict(WRONG)
HOW_WORK = dict(WRONG, van=1.0, fig=1.0, kit=1.0, arm=0.0, garage_light=0.5)
NAMED = dict(how=HOW, how_work=HOW_WORK, wrong=WRONG, repair=REPAIR, garage_fixed=GARAGE_FIXED, pristine=PRISTINE, dusk=DUSK, messy=MESSY, clean=CLEAN, card=CARD, business=BUSINESS)
BROKEN = {
    'heater': dict(wh=0.0, drip=0.5),
    'garage': dict(WRONG),

    'fan': dict(fan=0.0, fan_tilt=math.radians(7), wind=0.0),
    'lamps': dict(lamps=0.0, level=0.42),
    'ac': dict(ac=0.0, ac_temp=0.0),
    'gate': dict(gate_sag=math.radians(9), gate_swing=math.radians(24)),
}
FIXED = {
    'heater': dict(),
    'garage': dict(WRONG, door=1.0, crook=0.0, garage_light=1.0),
    'fan': dict(), 'lamps': dict(level=0.42), 'ac': dict(), 'gate': dict(),
}


TB_HOME, LD_HOME = (-0.7, -3.62, 0.05), (-2.15, -2.75, 0.05)       # where the toolbox and the ladder stand during the repair


def _carry(e, home, fig_m, loc, rot, scale, k):
    """Pose a kit handle between 'carried by the figure' (k=0) and 'standing at home' (k=1)."""
    from mathutils import Matrix, Euler
    carried = fig_m @ Matrix.Translation(loc) @ Euler(rot).to_matrix().to_4x4()
    l0, q0, _ = carried.decompose()
    l1 = Vector(home)
    q1 = Euler((0, 0, 0)).to_quaternion()
    kk = k * k * (3 - 2 * k)
    e.location = l0.lerp(l1, kk); e.rotation_euler = q0.slerp(q1, kk).to_euler()
    e.scale = tuple(a + (1 - a) * kk for a in scale)


def PAIR(view, which):
    """Close-up pairs live in the story world: 'broken' is the first frame of that fix clip, 'fixed' its last."""
    import story
    name = {'heater': '08_fix_heater', 'fan': '09_fix_fan', 'lamps': '10_fix_lamps', 'ac': '11_fix_ac', 'gate': '14_fix_gate', 'yard': '12_finale'}[view]
    n = [c[1] for c in story.CLIPS if c[0] == name][0]
    if view == 'yard':        # only the yard differs: the finished home, with or without its lawn and flowers
        fin = story.state(name, n, n)
        return fin if which == 'fixed' else dict(fin, tired=1.0, green_r=-5.0, flowers=WRONG['flowers'])
    st = story.state(name, 0 if which == 'broken' else n, n)
    # Still-only emphasis (the clips never come through here): a still has one second to say "broken" or "fixed".
    if view == 'fan':
        st = dict(st, fan_tilt=math.radians(13), level=0.8) if which == 'broken' else dict(st, fan=4.0, prac=1.0, wind=1.0)
    if view == 'ac':
        # NOTE the dial is mirrored in the model (green is on the right as seen from outside), so for the still the needle is
        # sent to the side that reads correctly: red when broken, green when fixed. The clips still use the story value.
        st = dict(st, haze=1.0, flowers=0.3) if which == 'broken' else dict(st, ac=3.0, flowers=1.25)
        if not getattr(house, 'DIAL_SWAPPED', False):      # until the model's dial is corrected, point the needle at the side that reads right
            st['ac_temp'] = 1.0 if which == 'broken' else 0.0      # needle red + wilted box / needle green + box in flower
    return st


def set_state(st):
    s = dict(HOME); s.update(st)
    # sun + sky
    az, el = math.radians(s['sun_az']), math.radians(s['sun_el'])
    d = -Vector((math.sin(az) * math.cos(el), -math.cos(az) * math.cos(el), math.sin(el)))
    R['sun'].rotation_euler = d.to_track_quat('-Z', 'Y').to_euler()
    lv = s['level']
    dk2 = s['dusk']
    R['sun'].data.energy = 5.0 * lv
    R['sun'].data.color = tuple(a_ + (b_ - a_) * dk2 for a_, b_ in zip(srgb('#FFDFB8')[:3], srgb('#FF9A5A')[:3]))
    R['world_ramp'].inputs['A'].default_value = tuple(a_ + (b_ - a_) * dk2 for a_, b_ in zip(srgb('#F3E9DA'), srgb('#6C7FA8')))
    R['world_ramp'].inputs['B'].default_value = tuple(a_ + (b_ - a_) * dk2 for a_, b_ in zip(srgb('#DCE7F2'), srgb('#2E4470')))
    lib.MATS['skycard'].node_tree.nodes[lib.MATS['skycard']['emit']].inputs['Strength'].default_value = 2.2 * (1 - 0.93 * dk2)
    R['world_bg'].inputs['Strength'].default_value = 0.8 * (0.25 + 0.75 * lv) * (1 + 5.0 * s['dusk'])
    # water heater
    wh = s['wh']
    gl_ = s.get('glow', wh)
    lib.MATS['wh_glow'].node_tree.nodes[lib.MATS['wh_glow']['emit']].inputs['Strength'].default_value = 30.0 * gl_
    lib.MATS['wh_led'].node_tree.nodes[lib.MATS['wh_led']['emit']].inputs['Strength'].default_value = 20.0 * (1.0 if gl_ > 0.5 else 0.0)
    L['wh_light'][0].data.energy = 6.0 * gl_
    p = R['wh_puddle']; k = max(0.0, s.get('puddle', 1.0 - wh))
    p.scale = (k ** 0.5, k ** 0.5, 1); p.hide_render = k < 0.02
    R['wh_run'].hide_render = k < 0.35; R['wh_wet'].hide_render = k < 0.15
    for o in R['wh_fall']: o.hide_render = k < 0.6
    x, y, z = R['wh_drip_from']
    for i, dr in enumerate(R['wh_drops']):
        ph = (s['drip'] + i * 0.5) % 1.0
        dr.hide_render = not s.get('dripping', wh < 0.5)
        hang = 0.35
        if ph < hang:
            q = ph / hang; dr.location = (x, y, z - 0.012); dr.scale = (0.4 + 0.6 * q,) * 3
        else:
            q = (ph - hang) / (1 - hang); dr.location = (x, y, z - 0.012 - (z - 0.17) * q * q); dr.scale = (1, 1, 1.25)
    # garage door + car
    house.door_pose(s['door'], s['crook'])
    cl = s['car_lights']
    lib.MATS['car_head'].node_tree.nodes[lib.MATS['car_head']['emit']].inputs['Strength'].default_value = 0.3 + 14 * cl
    lib.MATS['car_tail'].node_tree.nodes[lib.MATS['car_tail']['emit']].inputs['Strength'].default_value = 0.15 + 5 * cl
    L['car_hl'][0].data.energy = 260 * cl; L['car_tl'][0].data.energy = 3 * cl
    gl = s['garage_light']
    lib.MATS['g_light_e'].node_tree.nodes[lib.MATS['g_light_e']['emit']].inputs['Strength'].default_value = 0.2 + 9 * gl
    L['g_l'][0].data.energy = 5 + 190 * gl
    # ceiling fan + curtains (motion blur wants real keys: frame 0 -> 1)
    spin(R['fan_rotor'], s['fan'] * math.radians(30), s.get('fan_angle', 0.0))
    R['fan_pivot'].rotation_euler = (s['fan_tilt'] * (0.6 + s['tilt_dir']), s['fan_tilt'] * (1 - 0.5 * s['tilt_dir']), 0)
    for i, c in enumerate(R['curtains']):
        rooms.curtain_pose(c, s['wind'], s['phase'] + i * 1.3)
    # living-room lamps
    lm = s['lamps']
    lib.bsdf(R['shade_fl']).inputs['Emission Strength'].default_value = 5.0 * lm
    lib.bsdf(R['shade_tl']).inputs['Emission Strength'].default_value = 5.0 * lm
    R['bulb_fl'].node_tree.nodes[R['bulb_fl']['emit']].inputs['Strength'].default_value = 25 * lm
    L['fl_l'][0].data.energy = 46 * lm * s['lampk']; L['tl_l'][0].data.energy = 30 * lm * s['lampk']
    # AC
    spin(R['ac_fan'], s['ac'] * math.radians(55), s.get('ac_angle', 0.4))
    R['th_needle'].rotation_euler = (-math.radians(-52 + 112 * (1 - s['ac_temp'])), 0, 0)
    # neglect / story extras
    gm = lib.MATS.get('grass') or bpy.data.materials['grass']
    gm.node_tree.nodes[gm['tired']].outputs[0].default_value = s['tired']
    gm.node_tree.nodes[gm['green_r']].outputs[0].default_value = s['green_r']
    for k_, e_ in enumerate(R['spr']):
        for o in [e_] + list(e_.children):
            o.hide_render = s['sprinkle'] < 0.5
        base_ = (60.0, 150.0, 20.0)[k_]
        e_.rotation_euler = (0, 0, math.radians(base_ + 38.0 * math.sin(2 * math.pi * s['spr_phase'] + k_ * 1.3)))
    pr = s['prac']
    for nm, w in (('pend_l0', 22), ('pend_l1', 22), ('nl_l0', 9), ('nl_l1', 9), ('fan_l', 14), ('u_lamp', 45)):
        L[nm][0].data.energy = w * pr
    for nm, e in (('pend_e', 12.0), ('u_bulb_e', 6.0)):
        lib.MATS[nm].node_tree.nodes[lib.MATS[nm]['emit']].inputs['Strength'].default_value = e * pr
    lib.bsdf(R['shade_bed']).inputs['Emission Strength'].default_value = 2.5 * pr
    lib.bsdf(R['fan_glow']).inputs['Emission Strength'].default_value = 1.5 * pr
    R['shutter'].rotation_euler = (s['shutter'], 0, 0)
    for o in [R['van']] + list(R['van'].children_recursive):
        if not o.name.startswith('van_archcut'): o.hide_render = s['van'] < 0.5
    R['van'].location = (s['van_x'], s['van_y'], 0.012); R['van'].rotation_euler = (0, 0, math.radians(s['van_rot']))
    for veh_, e_, rad_ in R['wheels']:
        dist_ = (13.5 - s['van_x']) if veh_ == 'van' else (s['car_s'] or 0.0) * 20.26
        e_.rotation_euler = (0, dist_ / rad_, 0)
    R['fig_head'].rotation_euler = (-s['look'], 0, 0)
    R['fig_legs'][0].rotation_euler = (s['stride'], 0, 0); R['fig_legs'][1].rotation_euler = (-s['stride'], 0, 0)
    D.objects['page'].hide_render = s['no_ground'] > 0.5
    for o in R['mess']: o.hide_render = s['messy'] < 0.5
    for o in R['card']: o.hide_render = s['card'] < 0.5
    for o in [R['figure']] + list(R['figure'].children_recursive):
        o.hide_render = s['fig'] < 0.5
    for o in list(R['kit'].children_recursive):
        o.hide_render = s['kit'] < 0.5
    R['fig_arm'].rotation_euler = (s['arm'], 0, 0)
    if s['fig_pos'] is not None:                       # walking: (x, y, heading in degrees)
        fx_, fy_, fr_ = s['fig_pos']
    else:
        fx_, fy_, fr_ = ((-0.2, -7.55, 20.0), (-1.3, -5.2, 8.0), (-1.42, -2.72, -38.0))[int(s['fig_step'])]      # at the van, on the drive, at the door
    R['figure'].location = (fx_, fy_, (0.05 if fy_ > house.LOT_Y else 0.0) + s['bob']); R['figure'].rotation_euler = (0, 0, math.radians(fr_))
    from mathutils import Matrix
    fm_ = Matrix.Translation(R['figure'].location) @ Matrix.Rotation(math.radians(fr_), 4, 'Z')
    for key_, e_, home_, loc_, rot_, sc_ in (('tb', R['kit_tb'], TB_HOME, (-0.33, 0.1, 0.36), (0, 0, math.pi / 2), (1, 1, 1)),
                                             ('ld', R['kit_ld'], LD_HOME, (0.37, 0.02, 0.2), (0.12, 0, math.pi / 2), (1, 0.14, 1))):
        if s[key_] is None:
            e_.location = home_; e_.rotation_euler = (0, 0, 0); e_.scale = (1, 1, 1)
        else:
            _carry(e_, home_, fm_, loc_, rot_, sc_, s[key_])
            for o in e_.children:
                o.hide_render = s['fig'] < 0.5 and s[key_] < 0.999
    if s['car_s'] is None:
        R['car'].location = (-2.5, -4.9, 0.05); R['car'].rotation_euler = (0, 0, math.pi / 2)
    else:
        cx_, cy_, ch_ = rooms.car_pose(s['car_s'])
        R['car'].location = (cx_, cy_, 0.02 if cy_ < house.LOT_Y else 0.05); R['car'].rotation_euler = (0, 0, ch_)
    for o in R['car'].children_recursive:
        if not o.name.startswith('car_archcut'): o.hide_render = s['car_hide'] > 0.5
    R['blocker'].hide_render = s['dark'] < 0.01
    R['blocker'].visible_shadow = s['dark'] >= 0.01
    dk_ = s['dark']; tr_ = bpy.data.materials['blk'].node_tree.nodes['Transparent BSDF']
    tr_.inputs['Color'].default_value = (1 - 0.70 * dk_, 1 - 0.69 * dk_, 1 - 0.66 * dk_, 1)
    for o in R['flowers']:
        o.scale = (s['flowers'],) * 3
    lib.MATS['carriage'].node_tree.nodes[lib.MATS['carriage']['emit']].inputs['Strength'].default_value = 14.0 * s['carriage']
    # gate
    house.gate_pose(s['gate_sag'], s['gate_swing'])
    R['gate_screw'].hide_render = s['gate_sag'] < 0.01


def spin(o, per_frame, base):
    o.animation_data_clear()
    f = S.frame_current
    o.rotation_euler = (0, 0, base); o.keyframe_insert('rotation_euler', frame=f)
    o.rotation_euler = (0, 0, base + per_frame); o.keyframe_insert('rotation_euler', frame=f + 1)
    try:
        for fc in o.animation_data.action.fcurves:
            for kp in fc.keyframe_points: kp.interpolation = 'LINEAR'
            fc.extrapolation = 'LINEAR'
    except Exception:
        pass
    S.frame_set(f)


def render(out, res, spp, seed=0):
    S.render.resolution_x, S.render.resolution_y = res
    S.render.resolution_percentage = 100
    S.cycles.samples = spp; S.cycles.seed = seed
    S.render.filepath = out
    t = time.time()
    try:
        bpy.ops.render.render(write_still=True)
    except RuntimeError as e:
        if 'memory' not in str(e) or os.environ.get('LAFTLY_DEV', 'CPU') == 'CPU': raise
        # start afresh with an empty card (finished frames are kept); the third time in a row, use the processor instead
        k = int(os.environ.get('LAFTLY_RETRY', '0')) + 1
        os.environ['LAFTLY_RETRY'] = str(k)
        if k >= 3: os.environ['LAFTLY_DEV'] = 'CPU'
        print('CARD FULL, starting again', k, os.environ['LAFTLY_DEV'], flush=True)
        os.execv(sys.executable, [sys.executable, '-u'] + sys.argv)
    os.environ['LAFTLY_RETRY'] = '0'
    return time.time() - t


def screen_pt(p):
    from bpy_extras.object_utils import world_to_camera_view
    bpy.context.view_layer.update()
    c = world_to_camera_view(S, R['cam'], Vector(p))
    return c.x * S.render.resolution_x, (1 - c.y) * S.render.resolution_y


def haze(im, cx, cy, rad, amount=1.0, phase=0.0):
    """Heat shimmer: a rising, wavering refraction in an ellipse above (cx,cy). Loops when phase goes 0..1."""
    import numpy as np
    from PIL import Image
    a = np.asarray(im).astype(np.float32)
    H, W = a.shape[:2]
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    rad = rad * 0.75
    u, v = (xx - cx) / rad, (yy - (cy - rad * 1.0)) / (rad * 1.35)      # a low plume just over the unit: it must not bend the window beside it
    m = np.clip(1 - (u * u + v * v), 0, 1) ** 1.5 * amount
    t = phase * 2 * np.pi
    k = 2 * np.pi / rad
    dx = (np.sin(yy * k * 2.2 + t * 2) * 0.55 + np.sin(yy * k * 4.1 - xx * k * 1.3 + t * 3) * 0.45) * rad * 0.035 * m
    dy = (np.sin(xx * k * 3.0 + yy * k * 1.7 + t * 2) * 0.6) * rad * 0.02 * m
    sx = np.clip(xx + dx, 0, W - 1); sy = np.clip(yy + dy, 0, H - 1)
    x0 = np.floor(sx).astype(int); y0 = np.floor(sy).astype(int)
    x1 = np.minimum(x0 + 1, W - 1); y1 = np.minimum(y0 + 1, H - 1)
    fx = (sx - x0)[..., None]; fy = (sy - y0)[..., None]
    o = (a[y0, x0] * (1 - fx) + a[y0, x1] * fx) * (1 - fy) + (a[y1, x0] * (1 - fx) + a[y1, x1] * fx) * fy
    return Image.fromarray(np.clip(o + 0.5, 0, 255).astype('uint8'), im.mode)


_FE = {}


FE = [0.16, 0.085]        # current frame-edge feather (radius, softness), set per view


def feather(W, H, rad=None, soft=None):
    rad = FE[0] if rad is None else rad; soft = FE[1] if soft is None else soft
    """Rounded soft edge (1 inside -> 0 at the frame edge) so a full-frame close-up melts into the page."""
    import numpy as np
    key = (W, H, round(rad, 4), round(soft, 4))
    if key not in _FE:
        yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
        r = rad * min(W, H); s = soft * min(W, H)
        qx = np.abs(xx - (W - 1) / 2) - ((W - 1) / 2 - r); qy = np.abs(yy - (H - 1) / 2) - ((H - 1) / 2 - r)
        d = np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) + np.minimum(np.maximum(qx, qy), 0) - r     # <0 inside
        t = np.clip(-d / s, 0, 1)
        _FE[key] = t * t * (3 - 2 * t)
    return _FE[key]


def over_page(png):
    """RGBA render -> float RGB over the exact page colour."""
    import numpy as np
    from PIL import Image
    a = np.asarray(Image.open(png).convert('RGBA')).astype(np.float32) / 255.0
    pg = np.array(PAGE, np.float32) / 255.0
    return a[..., :3] * a[..., 3:4] + pg * (1 - a[..., 3:4])


def finish(rgb, out, hz=None):
    """float RGB -> heat haze (optional) -> lamp bloom -> soft rounded edge into the exact page colour -> PNG."""
    import numpy as np
    from PIL import Image
    import post
    H, W = rgb.shape[:2]
    im = Image.fromarray(np.clip(rgb * 255 + 0.5, 0, 255).astype('uint8'), 'RGB')
    if hz and hz[3] > 0.001:
        im = haze(im, *hz)
    im = post.bloom(im)
    a = np.asarray(im).astype(np.float32)
    fe = feather(W, H)[..., None]
    pg = np.array(PAGE, np.float32)
    Image.fromarray(np.clip(a * fe + pg * (1 - fe) + 0.5, 0, 255).astype('uint8'), 'RGB').save(out)
    return out


def flatten(png, out=None, hz=None):
    return finish(over_page(png), out or png.replace('.png', '_page.png'), hz)


if __name__ == '__main__':
    ap = argparse.ArgumentParser()
    ap.add_argument('--view', default='hero'); ap.add_argument('--state', default='home')
    ap.add_argument('--res', default='600x480'); ap.add_argument('--spp', type=int, default=24)
    ap.add_argument('--out', default='../wip/test.png'); ap.add_argument('--fstop', type=float, default=0)
    ap.add_argument('--set', default='', help='view overrides, e.g. az=30,d=50')
    ap.add_argument('--jobs', default='', help='several view:state:out triples separated by commas (one build)')
    a = ap.parse_args(sys.argv[1:])
    t0 = time.time()
    build()
    print('build %.1fs' % (time.time() - t0), flush=True)
    res = tuple(int(x) for x in a.res.split('x'))
    jobs = [j.split(':') for j in a.jobs.split(',')] if a.jobs else [(a.view, a.state, a.out)]
    for job in jobs:
        view, state, out = job[:3]
        if len(job) > 3:
            res = tuple(int(x) for x in job[3].split('x')); a.spp = int(job[4])
        v = dict(VIEWS[view])
        for kv in filter(None, a.set.split(',')):
            k, val = kv.split('='); v[k] = float(val)
        set_cam(v, a.fstop or None)
        st = PAIR(view, state) if (state in ('broken', 'fixed') and view != 'garage') else NAMED[state] if state in NAMED else ({} if state == 'home' else (BROKEN[view] if state == 'broken' else FIXED[view]))
        set_state(st)
        dt = render(os.path.abspath(out), res, a.spp)
        hz = None
        if v.get('shimmer'):      # heat shimmer off everywhere: it bent the window beside the AC
            px, py = screen_pt(R['ac_center']); hz = (px, py, res[0] * 0.03 * 68.0 / (R['cam'].location - Vector(R['ac_center'])).length, 1.0, 0.2)
        flatten(os.path.abspath(out), hz=hz)
        print('rendered %s %s in %.1fs' % (view, state, dt), flush=True)
