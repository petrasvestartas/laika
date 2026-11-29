import functools, json, os, sys, subprocess, math
from PIL import Image, ImageSequence
import numpy as np, cv2
# FORMAT=facebook: 4K landscape on a 23 x 19 grid; FORMAT=instagram: a 1080 x 1920 reel on a 13 x 34 grid
FORMAT = os.environ.get('FORMAT', 'facebook')
C = 'cache'; FPS = 30
OW, OH, COLS, ROWS = (1080, 1920, 13, 34) if FORMAT == 'instagram' else (3840, 2160, 23, 19)
T_HOLD, T_ZOOM, T_END = 3.0, 47.0, 60.0
W0, W1 = 1500.0 * OW / 1920, 0.995 * min(OW / COLS, OH / (ROWS * 2 / 3))
PERIOD, K, A = 5.0, 0.06, 0.55
LEVELS = [120, 240, 480, 960, 1920]
idx = json.load(open(f'{C}/index.json')); counts = idx['counts']
start = np.concatenate([[0], np.cumsum(counts)]).astype(int)
# slide k -> k + 1 takes one unit, three after a held frame (the colour change that starts and ends each insertion)
knots = [np.concatenate([[0], np.cumsum([3 if d >= 400 else 1 for d in ds[:-1]])]) / max(1, sum(3 if d >= 400 else 1 for d in ds[:-1])) for ds in idx['durations']]
mm = {L: np.load(f'{C}/L{L}.npy', mmap_mode='r') for L in LEVELS[:3]}
HI = idx.get('hi', {})
# above 480 px a tile is read whole: its own 60-slide frames (1920 or 960 wide) where rendered, else the GIF, kept as cache/g960/<tile>.npy
def gif(sidx):
    p = f'{C}/g960/{sidx}.npy'
    if not os.path.exists(p):
        os.makedirs(f'{C}/g960', exist_ok=True)
        fr = np.stack([np.asarray(f.convert('RGB'))[:, :, ::-1] for f in ImageSequence.Iterator(Image.open(os.path.join(idx['gifs'], idx['order'][sidx])))])
        np.save(f'{p}.{os.getpid()}.npy', fr); os.replace(f'{p}.{os.getpid()}.npy', p)
    return np.load(p, mmap_mode='r')
@functools.lru_cache(maxsize=32)
def big(sidx, k, L):
    name = idx['order'][sidx]
    im = cv2.imread(os.path.join(HI[name], f'{k:03d}.png')) if name in HI else np.ascontiguousarray(gif(sidx)[k])
    if im.shape[1] != L: im = cv2.resize(im, (L, L * 2 // 3), interpolation=cv2.INTER_AREA if im.shape[1] > L else cv2.INTER_CUBIC)
    return im
# the canvas takes the tiles' own background, the corner of the first frame of each
BG = int(np.median([mm[120][b][2, 2].mean() for b in start[:-1]]))
cx, cy = COLS // 2, ROWS // 2
cells = sorted(((c, r) for r in range(ROWS) for c in range(COLS)), key=lambda p: (math.hypot(p[0] - cx, (p[1] - cy) * 2 / 3), math.atan2(p[1] - cy, p[0] - cx)))
# Pairwise joints only, each once (linked_tenons_wall is linked_tenons pixel for pixel): no element scenes, round wood, joints of three or more members,
# or the Hilti plates whose cuts render unfinished.
SKIP = ('edge_', 'face_', 'node_', 'plate_parameters', 'hilti', 'column_head', 'headed_pins', 'node_plate', 'two_way', 'three_way', 'four_way', 'four_part',
        'puzzle', 'castle_joint', 'post_through_tenon_crossed', 'stacked_tenon_mortised', 'corner_post', 'post_stub_tenon.gif', 'mortise_tenon_post', 'dovetail_lap_post', 'linked_tenons_wall', 'assembly_two_plates')
moving = [i for i in range(len(counts)) if counts[i] > 1 and not any(k in idx['order'][i] for k in SKIP)]
# The most intricate joints first, around the centre: plate dovetails, the snap fit, crosses, hooks and keys, four-faced and X-shaped splices.
FEATURED = ['plate_side_side_inplane_dovetails', 'plate_top_side_snap_fit', 'plate_cross_custom', 'plate_side_side_rotated_hooks',
            'plate_side_side_inplane_butterfly_keys', 'beam_four_faced_dovetail_splice', 'plate_cross_slot', 'beam_x_shaped_tenon_splice',
            'joint_beam_jupiter_scarf', 'plate_side_side_rotated_keys', 'beam_four_faced_gooseneck_splice', 'plate_side_side_outplane_annen_fingers',
            'beam_dovetailed_cross_lap', 'plate_side_side_inplane_tooth_keys', 'beam_x_shaped_cog_cross', 'beam_cross_shaped_stub_tenon_splice',
            'plate_top_side_annen_tenons', 'beam_rising_dovetail', 'beam_butt_floating_butterfly_tenon_splice', 'plate_side_side_outplane_graded_fingers',
            'beam_stop_splayed_scarf_hidden_hook', 'beam_lapped_double_dovetail_splice', 'joint_beam_keyed_box', 'beam_foxtail_wedged_mortise_tenon',
            'beam_half_blind_dovetailed_corner_lap']
featured = [i for f in FEATURED for i in moving if idx['order'][i].endswith(f + '.gif')]
moving = featured + [i for i in moving if i not in featured]
src = moving[:len(cells)]
tiles = [(c, r, s, math.hypot(c - cx, (r - cy) * 2 / 3)) for (c, r), s in zip(cells, src)]
P = np.random.default_rng(3).permutation(256); P = np.concatenate([P, P])
G = np.array([[1,1,0],[-1,1,0],[1,-1,0],[-1,-1,0],[1,0,1],[-1,0,1],[1,0,-1],[-1,0,-1],[0,1,1],[0,-1,1],[0,1,-1],[0,-1,-1]], float)
def perlin(x, y, z):
    xi, yi, zi = np.floor(x).astype(int), np.floor(y).astype(int), np.floor(z).astype(int)
    xf, yf, zf = x - xi, y - yi, z - zi
    fade = lambda t: t * t * t * (t * (t * 6 - 15) + 10)
    u, v, w = fade(xf), fade(yf), fade(zf)
    def g(dx, dy, dz):
        h = P[P[P[(xi + dx) & 255] + ((yi + dy) & 255)] + ((zi + dz) & 255)] % 12
        return (G[h] * np.stack([xf - dx, yf - dy, zf - dz], -1)).sum(-1)
    lerp = lambda a, b, t: a + t * (b - a)
    x00, x10 = lerp(g(0,0,0), g(1,0,0), u), lerp(g(0,1,0), g(1,1,0), u)
    x01, x11 = lerp(g(0,0,1), g(1,0,1), u), lerp(g(0,1,1), g(1,1,1), u)
    return lerp(lerp(x00, x10, v), lerp(x01, x11, v), w)
TC = np.array([t[0] for t in tiles], float); TR = np.array([t[1] for t in tiles], float); TD = np.array([t[3] for t in tiles])
ss = lambda x: np.clip(x, 0, 1) ** 2 * (3 - 2 * np.clip(x, 0, 1))
def assembly(p):
    return np.where(p < 0.12, 0, np.where(p < 0.45, ss((p - 0.12) / 0.33), np.where(p < 0.62, 1, np.where(p < 0.95, 1 - ss((p - 0.62) / 0.33), 0))))
def width(t):
    if t <= T_HOLD: return W0
    # eased out: the neighbours come into view at once, the pull-back settles on the whole grid
    u = 1 - (1 - (min(t, T_ZOOM) - T_HOLD) / (T_ZOOM - T_HOLD)) ** 2.2
    return math.exp(math.log(W0) + (math.log(W1) - math.log(W0)) * u)
def frame(t):
    dw = width(t); s = dw / 960
    L = next((l for l in LEVELS if l >= dw), 1920); th = L * 2 // 3; q = L / 960
    # from the first joint's centre to the grid's middle as the camera pulls back (they differ by half a cell on an even grid)
    u = (math.log(W0) - math.log(dw)) / (math.log(W0) - math.log(W1))
    Cx, Cy = ((cx + 0.5) + u * (COLS / 2 - cx - 0.5)) * 960, ((cy + 0.5) + u * (ROWS / 2 - cy - 0.5)) * 640
    ox, oy = math.floor((Cx - OW / 2 / s) * q), math.floor((Cy - OH / 2 / s) * q)
    cw, ch = math.ceil((Cx + OW / 2 / s) * q) - ox + 1, math.ceil((Cy + OH / 2 / s) * q) - oy + 1
    can = np.full((ch, cw, 3), BG, np.uint8)
    noise = perlin(TC * 0.13 + 0.31, TR * 0.13 + 0.77, np.full(len(tiles), t * 0.07)) + 0.5 * perlin(TC * 0.31 + 5.1, TR * 0.31 + 2.3, np.full(len(tiles), t * 0.11 + 9))
    a = assembly(np.mod(t / PERIOD - K * TD - A * np.minimum(1, TD / 3) * noise, 1))
    for i, (c, r, sidx, d) in enumerate(tiles):
        x, y = c * L - ox, r * th - oy
        x0, y0, x1, y1 = max(x, 0), max(y, 0), min(x + L, cw), min(y + th, ch)
        if x0 >= x1 or y0 >= y1: continue
        # linear blend of the two neighbouring slides: 20 slides per insertion leave no visible step
        nfr = counts[sidx]; kn = knots[sidx]; i0 = min(int(np.searchsorted(kn, a[i], 'right')) - 1, nfr - 1); w = (a[i] - kn[i0]) / (kn[i0 + 1] - kn[i0]) if i0 + 1 < nfr else 0.0
        get = (lambda k: big(sidx, k, L)) if L > 480 else (lambda k: mm[L][start[sidx] + k])
        im = get(i0)[y0 - y:y1 - y, x0 - x:x1 - x]
        if w > 0.01 and i0 + 1 < nfr: im = cv2.addWeighted(im, 1 - w, get(i0 + 1)[y0 - y:y1 - y, x0 - x:x1 - x], w, 0)
        can[y0:y1, x0:x1] = im
    m = s / q
    if m < 0.9:
        w2 = max(1, round(cw * m)); h2 = max(1, round(ch * m)); can = cv2.resize(can, (w2, h2), interpolation=cv2.INTER_AREA); mx, my = m * cw / w2, m * ch / h2
    else: mx = my = m
    M = np.array([[mx, 0, (ox / q - Cx) * s + OW / 2], [0, my, (oy / q - Cy) * s + OH / 2]])
    return cv2.warpAffine(can, M, (OW, OH), flags=cv2.INTER_LINEAR, borderMode=cv2.BORDER_CONSTANT, borderValue=(BG, BG, BG))
if __name__ == '__main__':
    if sys.argv[1] == 'still':
        for t in map(float, sys.argv[2:]): cv2.imwrite(f'still_{t:05.1f}.png', frame(t))
        sys.exit()
    f0, f1, out = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
    ff = subprocess.Popen(['ffmpeg', '-y', '-loglevel', 'error', '-f', 'rawvideo', '-pix_fmt', 'bgr24', '-s', f'{OW}x{OH}', '-r', str(FPS), '-i', '-', '-c:v', 'libx264', '-preset', 'slow', '-crf', '12', '-pix_fmt', 'yuv420p', out], stdin=subprocess.PIPE)
    for k in range(f0, f1): ff.stdin.write(frame(k / FPS).tobytes())
    ff.stdin.close(); ff.wait()
