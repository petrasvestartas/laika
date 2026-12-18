#!/bin/sh
# Scene source for the Realistic display-style captures beside this script. Each image is one
# headless `laika-viewer-cli exec` frame at 1280x720: build the scene, frame it, switch to Realistic.
# Run from laika_viewer/:  sh docs/screenshots/realistic/capture.sh
set -e
CLI=${CLI:-"cargo run -q --target x86_64-unknown-linux-gnu -p laika-viewer-cli --"}
OUT=docs/screenshots/realistic
SHOT="--width 1280 --height 720"

# Box assembly: a stepped stack of timber blocks with a sphere and a cylinder.
$CLI exec \
  --cmd "solid.box 0,0,0 600 400 120" --cmd "solid.box 50,50,120 500 300 120" \
  --cmd "solid.box 100,100,240 400 200 120" --cmd "solid.box 700,-100,0 200 200 520" \
  --cmd "Sphere -300,350,180 180" --cmd "solid.cylinder 820,420,0 90 360" \
  --cmd "select.all" --cmd "edit.color 201,165,122" --cmd "select.clear" --cmd "view.fit" \
  --cmd "view.display_mode realistic" $SHOT --render $OUT/realistic-boxes.png

# Brick assembly: 12 courses of running bond, 215 x 102.5 x 65 mm bricks on 10 mm joints.
BRICKS=""
c=0
while [ $c -lt 12 ]; do
  b=0
  while [ $b -lt 10 ]; do
    x=$(( b * 225 + (c % 2) * 112 ))
    z=$(( c * 75 ))
    BRICKS="$BRICKS --cmd \"solid.box $x,0,$z 215 102.5 65\""
    b=$(( b + 1 ))
  done
  c=$(( c + 1 ))
done
eval "$CLI exec $BRICKS --cmd \"select.all\" --cmd \"edit.color 160,82,58\" --cmd \"select.clear\" \
  --cmd \"view.fit\" --cmd \"view.display_mode realistic\" $SHOT --render $OUT/realistic-bricks.png"

# Timber vaulted floor (connected elements, wedges, plates, pins) from the default web scene.
$CLI exec assets/scenes/view_floor.yaml --cmd "element.interactions false" --cmd "select.clear" \
  --cmd "view.fit" --cmd "view.display_mode realistic" $SHOT --render $OUT/realistic-floor.png
