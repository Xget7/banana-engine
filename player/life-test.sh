set -e
cd "$(dirname "$0")"
mkdir -p ../out/clearview
d=$(mktemp -d "$PWD/../.player-test.XXXXXX")
trap 'rm -rf "$d"' EXIT
cp -L *.mjs *.css package.json *.js *.html *.luau *.gz *.wasm "$d/"
. ./world.sh
export RELAY_CACHE="$PWD/../out/relay-cache" TIMEOUT=180000
cd "$d"
echo "$PWD"
python3 - <<'PY'
p='play.js'
s=open(p).read().replace("look:{says:'BARE',","look:{says:'BARE',real:[[30,'keyDown',{code:'KeyC',key:'c',windowsVirtualKeyCode:67}],[34,'keyUp',{code:'KeyC',key:'c',windowsVirtualKeyCode:67}]],").replace('source.start();','source.start();source.onended=()=>said.push("BARE oof ended "+audio.state);')
open(p,'w').write(s)
p='worker.js'
s=open(p).read().replace('p.CharacterAdded:Connect(watch)','''task.delay(1.5,function() p.Character.Humanoid.Health = 0 end)
p.CharacterAdded:Connect(watch)''')
open(p,'w').write(s)
PY
cat >> bare.luau <<'EOF'
task.delay(5.5,function()
 print("BARE second",player.Character.HumanoidRootPart.Position)
 player.Character.HumanoidRootPart.CFrame = CFrame.new(0,workspace.FallenPartsDestroyHeight+5,0)
end)
task.delay(10,function() print("BARE third",player.Character.HumanoidRootPart.Position) end)
EOF
SHOT=../out/clearview/respawn.png node run.mjs 'play-paced-look-fill-shot&steps=640' >../out/clearview/life.log 2>../out/clearview/life.err
node life-check.mjs
