#!/usr/bin/env bash
set -eu
L=$PWD/.probe; W=$RUNNER_TEMP/ik; mkdir -p $W; OUT=$PWD/up; mkdir -p $OUT; KEY=c203d5f867eb
(scripts/linux/apt-install.sh xvfb i3-wm xauth xdotool xclip imagemagick sway wtype wl-clipboard grim libvulkan1 mesa-vulkan-drivers libgtk-3-0t64 libnss3 libasound2t64 libgbm1 dbus-x11 zstd libxkbcommon-x11-0 > $W/apt.log 2>&1 || { tail -20 $W/apt.log; exit 1; }) & A=$!
(cd $W; F=ArdiaCore-$KEY-linux-x64.tar.xz; curl -fsSLO https://github.com/ardia-browser/ardia/releases/download/engine-$KEY/$F; echo "e73f0097685b00ab778f3777ee6901c38e59075189ffc805fd1e859645c8d751  $F" | sha256sum -c; mkdir engine; tar -xf $F -C engine) & B=$!
(cd $W; F=ardia-cli-0.2.53-nightly.5-linux-x64.tar.gz; U=https://github.com/ardia-browser/ardia/releases/download/v0.2.53-nightly.5; curl -fsSLO $U/$F; curl -fsSLO $U/$F.sha256; sha256sum -c $F.sha256; mkdir cli; tar -xf $F -C cli) & C=$!
wait $A; wait $B; wait $C
for s in final refusing; do cp -al $W/engine/ardiacore-linux-x64 $W/$s; rm -f $W/$s/libardia_app.so; cp libs/$s.so $W/$s/libardia_app.so; echo "RESULT $s $(sha256sum $W/$s/libardia_app.so | cut -c1-16)"; done
sudo sysctl -qw kernel.apparmor_restrict_unprivileged_userns=0 || true
export LAB_EXT=$L/ext LAB_CLI=$(find $W/cli -path '*/bin/ardia' | head -1)
i=0; for job in x:final:omni,hist,find,page x:final:settings x:final:ntp x:final:hold x:refusing:refuse wl:refusing:refuse wl:final:omni,hist wl:final:settings wl:final:ntp wl:final:hold; do
  IFS=: read -r b side what <<< "$job"; i=$((i+1)); t=$b-$side-${what//,/-}
  LAB_N=$i LAB_TMP=$W/s$i LAB_GATE=/tmp/ik-refuse-$i ARDIA_REFUSE_GATE=/tmp/ik-refuse-$i LAB_PORT=$((8950+i)) LAB_OUT=$OUT bash $L/$b.sh $W/$side $t $([ $b = wl ] && echo wayland || echo x11) $what > $OUT/$t.txt 2>&1 &
  [ $((i % 3)) = 0 ] && wait
done; wait
grep -hE '^PASS|^FAIL|as wanted|after the hold|Traceback|Error' $OUT/*.txt | sed 's/^/RESULT /'
