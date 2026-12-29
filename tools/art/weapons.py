"""What soldiers carry. The right hand is at the origin, the barrel points along +y, z is up; the left hand holds what sticks down at y = .34.
Metres for a person of 1.75 m; everything is a little larger than life, so that it can be told apart from far above."""
import alliance, chaos, demon
from kit import *


def grips(m, material, front=.34, high=.05):
    """The handle for the right hand and the one for the left, which holds it lower and further to the left."""
    m.box(material, (.040, .058, .145), (0, -.008, -.035), rot=(-14, 0, 0), bevel=.010, sym=False)
    m.box(material, (.040, .050, .13), (-.03, front, high - .10), rot=(6, 14, 0), bevel=.010, sym=False)


def carbine():
    """Alliance: a short rifle of white shells around a dark core."""
    m = Model('carbine', alliance.PALETTE, 3); grips(m, 'dark')
    m.prism('white', [(-.36, .02), (-.34, .155), (-.10, .175), (.17, .165), (.20, .06), (.02, .035), (-.12, .03), (-.20, -.02), (-.33, -.03)], .040, taper=.010, bevel=.010)
    m.prism('team', [(-.31, .055), (-.30, .125), (-.13, .135), (-.10, .065)], .046, bevel=.004)
    m.box('dark', (.066, .30, .070), (0, .30, .100), taper=(.008, .010), bevel=.010)
    m.box('dark', (.050, .085, .15), (0, -.155, -.035), rot=(8, 0, 0), bevel=.008)
    m.cyl('gun', .022, .16, (0, .44, .100), axis='y', sides=10); m.cyl('dark', .032, .075, (0, .56, .100), axis='y', sides=10, bevel=.006)
    m.box('dark', (.036, .20, .050), (0, .02, .205), bevel=.008); m.box('glow', (.030, .012, .034), (0, .126, .208)); m.box('glow', (.072, .13, .012), (0, .30, .100))
    m.mark('muzzle', (0, .64, .10)); return m


def hornets():
    """Alliance: a box of four tubes on the shoulder."""
    m = Model('hornets', alliance.PALETTE, 4); x, z = .165, .20; grips(m, 'dark')
    m.box('dark', (.15, .07, .05), (x * .42, .02, .055), rot=(0, -38, 0), bevel=.008, sym=False); m.box('dark', (.16, .05, .045), (x * .30, .34, .055), rot=(0, -40, 0), bevel=.008, sym=False)
    m.box('white', (.20, .84, .20), (x, .02, z), bevel=.030, sym=False); m.box('team', (.206, .24, .206), (x, -.12, z), bevel=.030, sym=False); m.box('deep', (.225, .10, .225), (x, .40, z), bevel=.020, sym=False); m.box('deep', (.225, .08, .225), (x, -.38, z), bevel=.020, sym=False)
    for sx in (-1, 1):
        for sz in (-1, 1):
            m.cyl('dark', .044, .03, (x + sx * .050, .445, z + sz * .050), axis='y', sides=10, sym=False); m.cyl('orange', .026, .035, (x + sx * .050, .447, z + sz * .050), axis='y', r2=.010, sides=8, sym=False)
    m.box('dark', (.05, .16, .075), (x - .135, .18, z + .055), bevel=.010, sym=False); m.box('glow', (.040, .012, .050), (x - .135, .264, z + .055), sym=False)
    for i in range(4): m.mark('muzzle', (x + (-.05, .05)[i % 2], .48, z + (.05, -.05)[i // 2]))
    return m


def drum_gun():
    """Demon: a boiler with a barrel, fed from a drum."""
    m = Model('drum_gun', demon.PALETTE, 5); grips(m, 'rust')
    m.box('iron', (.075, .34, .10), (0, -.02, .100), taper=(.008, .015), bevel=.010); m.prism('rust', [(-.40, .00), (-.40, .125), (-.36, .135), (-.17, .125), (-.17, .070), (-.33, -.02)], .028, bevel=.008)
    m.cyl('gun', .044, .30, (0, .14, .110), axis='y', sides=12); m.cyl('brass', .051, .030, (0, .18, .110), axis='y', sides=12); m.cyl('brass', .051, .030, (0, .38, .110), axis='y', sides=12)
    m.cyl('gun', .024, .15, (0, .44, .110), axis='y', sides=10); m.cyl('dark', .040, .07, (0, .56, .110), axis='y', r2=.048, sides=10)
    m.cyl('iron', .100, .075, (-.0375, .115, -.015), axis='x', sides=16, bevel=.008, sym=False); m.cyl('brass', .040, .090, (-.045, .115, -.015), axis='x', sides=10, sym=False)
    m.box('team', (.080, .17, .040), (0, -.05, .140), bevel=.004); m.mark('muzzle', (0, .64, .11)); return m


def stovepipe():
    """Demon: a length of boiler pipe with a warhead in it."""
    m = Model('stovepipe', demon.PALETTE, 6); x, z = .170, .20; grips(m, 'rust')
    m.box('gun', (.15, .06, .045), (x * .42, .02, .055), rot=(0, -38, 0), bevel=.006, sym=False); m.box('gun', (.16, .045, .040), (x * .30, .34, .055), rot=(0, -40, 0), bevel=.006, sym=False)
    m.lathe('iron', [(.0, -.52), (.105, -.62), (.115, -.61), (.080, -.46), (.080, .42), (.094, .43), (.094, .47), (.0, .47)], at=(x, 0, z), axis='y', sides=14, sym=False)
    for y in (-.38, -.06, .30): m.cyl('brass', .087, .035, (x, y, z), axis='y', sides=14, sym=False)
    m.cyl('team', .086, .17, (x, .07, z), axis='y', sides=14, sym=False)
    m.lathe('bare', [(.05, .44), (.088, .50), (.088, .56), (.060, .66), (.018, .73), (.0, .74)], at=(x, 0, z), axis='y', sides=12, sym=False); m.cyl('flag', .091, .030, (x, .505, z), axis='y', sides=12, sym=False)
    m.box('gun', (.012, .012, .10), (x - .09, .22, z + .09), sym=False); m.lathe('brass', [(.040, 0), (.046, .008), (.040, .016), (.034, .008)], at=(x - .09, .22, z + .15), axis='y', sides=10, sym=False)
    m.mark('muzzle', (x, .78, z)); return m


def flame_lance():
    """Demon: a burner on a long pipe."""
    m = Model('flame_lance', demon.PALETTE, 7); grips(m, 'rust')
    m.cyl('iron', .058, .30, (0, -.22, .095), axis='y', sides=12, bevel=.010); m.cyl('brass', .064, .030, (0, -.15, .095), axis='y', sides=12); m.cyl('team', .061, .10, (0, -.09, .095), axis='y', sides=12)
    m.cyl('gun', .030, .42, (0, .06, .095), axis='y', sides=10); m.tube('brass', [(.045, -.10, .06), (.050, .10, .045), (.050, .34, .045), (.036, .44, .075)], .012, sides=6, sym=False)
    m.lathe('brass', [(.030, .44), (.062, .50), (.062, .56), (.050, .60), (.050, .57), (.0, .55)], at=(0, 0, .095), axis='y', sides=12)
    m.lathe('hot', [(.0, .555), (.044, .560), (.0, .580)], at=(0, 0, .095), axis='y', sides=10); m.cyl('hot', .012, .035, (0, .56, .045), axis='y', r2=.004, sides=6)
    m.lathe('gun', [(.050, 0), (.058, .010), (.050, .020), (.042, .010)], at=(0, -.02, .185), sides=10); m.cyl('gun', .010, .05, (0, -.02, .145), sides=6); m.box('gun', (.10, .012, .010), (0, -.02, .195))
    m.mark('muzzle', (0, .62, .095)); return m


def thorn():
    """Chaos: a claw that holds a splinter of crystal."""
    m = Model('thorn', chaos.PALETTE, 8); grips(m, 'flesh')
    m.loft('shell', [[(math.cos(a) * w, y, z + math.sin(a) * h) for a in np.linspace(0, 2 * math.pi, 10, endpoint=False)] for y, z, w, h in ((-.42, .02, .012, .030), (-.32, .05, .032, .060), (-.15, .09, .046, .062), (.04, .105, .050, .056), (.18, .10, .040, .044), (.28, .10, .026, .028))], smooth=80)
    m.loft('team', [[(math.cos(a) * w, y, z + math.sin(a) * h) for a in np.linspace(0, math.pi, 7)] for y, z, w, h in ((-.24, .075, .034, .070), (-.14, .095, .052, .070), (.02, .108, .056, .064), (.09, .108, .044, .054))], smooth=80)
    for s in (-1, 1): m.horn('bone', (s * .035, .16, .09), (s * .022, .60, .12), (s * .055, 0, 0), r=.022, tip=.004, sides=6, steps=6, sym=False)
    m.horn('bone', (0, .16, .06), (0, .54, .06), (0, 0, -.055), r=.022, tip=.004, sides=6, steps=6)
    m.crystal('crystal_l', (0, .22, .098), (0, .56, .112), r=.030, sides=6); m.horn('bone', (0, -.30, .10), (0, -.44, .16), (0, 0, .03), r=.018, tip=.004, sides=6, steps=4)
    m.mark('muzzle', (0, .64, .11)); return m


def shard():
    """Chaos: a great splinter in a cradle of horns, carried on the shoulder."""
    m = Model('shard', chaos.PALETTE, 9); x, z = .175, .21; grips(m, 'flesh')
    m.horn('bone', (0, .02, .03), (x, .02, z - .06), (.05, 0, -.03), r=.026, tip=.020, sides=6, steps=4, sym=False); m.horn('bone', (-.03, .34, .01), (x, .30, z - .06), (.05, 0, -.03), r=.022, tip=.016, sides=6, steps=4, sym=False)
    body = lambda rows, a, b, n: [[(x + math.cos(t) * w, y, z + dz + math.sin(t) * h) for t in np.linspace(a, b, n, endpoint=b - a < 6)] for y, dz, w, h in rows]
    m.loft('shell', body(((-.56, .02, .020, .020), (-.46, .01, .075, .070), (-.28, 0, .100, .095), (-.06, 0, .098, .092), (.10, 0, .080, .076), (.16, 0, .050, .050)), 0, 2 * math.pi, 12), smooth=80, sym=False)
    m.loft('team', body(((-.42, .02, .078, .078), (-.28, .008, .108, .106), (-.10, .006, .108, .104), (0, .004, .092, .094)), .1, math.pi - .1, 8), smooth=80, sym=False)
    for a in (90, 210, 330):
        c, s = math.cos(math.radians(a)), math.sin(math.radians(a)); m.horn('bone', (x + c * .070, .02, z + s * .070), (x + c * .050, .52, z + s * .050), (c * .085, 0, s * .085), r=.030, tip=.005, sides=6, steps=7, sym=False)
    m.crystal('crystal_l', (x, .08, z), (x, .74, z), r=.062, sides=6, sym=False); m.crystal('crystal', (x + .02, .06, z - .02), (x + .07, .40, z - .05), r=.026, sides=5, sym=False)
    m.horn('bone', (x, -.48, z + .05), (x, -.72, z + .16), (0, 0, .05), r=.028, tip=.004, sides=6, steps=5, sym=False)
    m.mark('muzzle', (x, .76, z)); return m
