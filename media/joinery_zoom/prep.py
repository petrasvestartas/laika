import json, re, sys
from pathlib import Path
import numpy as np, cv2
from PIL import Image, ImageSequence
from concurrent.futures import ProcessPoolExecutor
W = Path(sys.argv[1]); OUT = Path(sys.argv[2]); OUT.mkdir(exist_ok=True)
LEVELS = [960, 480, 240, 120]
page = lambda p: re.findall(r'src="([^"/]+\.gif)"', (W / p).read_text())
order = []
def add(xs):
    for x in xs:
        if x not in order and (W / 'gifs' / x).exists(): order.append(x)
main = page('elements.html')
pages = sorted(p.name for p in W.glob('elements_joint_plate*.html'))
add([g for g in main if 'joint_plate' in g]); [add(page(p)) for p in pages]
add([g for g in main if 'joint_beam' in g])
[add(page(p)) for p in sorted(x.name for x in W.glob('elements_joint_beam*.html')) if 'compendium' not in p]
add(page('elements_joint_beam_compendium.html'))
[add(page(p)) for p in sorted(x.name for x in W.glob('elements*.html'))]
frames = lambda name: [np.asarray(f.convert('RGB'))[:, :, ::-1].copy() for f in ImageSequence.Iterator(Image.open(W / 'gifs' / name))]
counts = [getattr(Image.open(W / 'gifs' / n), 'n_frames', 1) for n in order]
start = np.concatenate([[0], np.cumsum(counts)]).tolist()
for L in LEVELS: np.lib.format.open_memmap(OUT / f'L{L}.npy', 'w+', np.uint8, (start[-1], L * 2 // 3, L, 3)).flush()
def fill(i):
    mms = [np.load(OUT / f'L{L}.npy', mmap_mode='r+') for L in LEVELS]
    fr = frames(order[i]); assert len(fr) == counts[i]
    for k, f in enumerate(fr):
        for L, mm in zip(LEVELS, mms): mm[start[i] + k] = f if L == 960 else cv2.resize(f, (L, L * 2 // 3), interpolation=cv2.INTER_AREA)
    [m.flush() for m in mms]
with ProcessPoolExecutor(4) as ex: list(ex.map(fill, range(len(order))))
json.dump({'order': order, 'counts': counts}, open(OUT / 'index.json', 'w'), indent=1)
print(len(order), start[-1])
