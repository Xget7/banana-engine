const rate = 60;
const patience = 3 * rate;
const longest = 20_000;
const frozen = Number.MAX_SAFE_INTEGER;
const vector = (v) => `Vector3.new(${v.join(',')})`;

const turned = (center) => `
local center = ${vector(center)}
local player = game:GetService("Players").LocalPlayer
local run = game:GetService("RunService")
local character = player.Character
local head = character and character:WaitForChild("Head", 5)
local camera = workspace.CurrentCamera
local from = head and head.Position or center + Vector3.new(0, 6, 20)
local flat = (center - from) * Vector3.new(1, 0, 1)
local way = flat.Magnitude > 0.1 and flat.Unit or -Vector3.zAxis
local pitch = math.clamp(math.atan2(center.Y - from.Y, flat.Magnitude), math.rad(-25), math.rad(-8))
local look = way * math.cos(pitch) + Vector3.new(0, math.sin(pitch), 0)
for _ = 1, 12 do
  if head and camera.CameraType ~= Enum.CameraType.Custom then break end
  camera.CFrame = CFrame.lookAlong(from - look * 12.5, look)
  run.RenderStepped:Wait()
end`;

const placed = ({ position, lookAt, fov }) => `
local camera = workspace.CurrentCamera
camera:SetAttribute("BananaPhoto", camera.CFrame)
camera:SetAttribute("BananaPhotoField", camera.FieldOfView)
game:GetService("RunService"):BindToRenderStep("BananaPhoto", 10000, function()
  camera.CFrame = CFrame.lookAt(${vector(position)}, ${vector(lookAt)})
  ${fov ? 'camera.FieldOfView = ' + fov : ''}
end)`;

const returned = `
local camera = workspace.CurrentCamera
game:GetService("RunService"):UnbindFromRenderStep("BananaPhoto")
camera.CFrame = camera:GetAttribute("BananaPhoto")
camera.FieldOfView = camera:GetAttribute("BananaPhotoField")`;

export function attach({ worker }) {
  const photo = { taken: 0 };
  window.photo = photo;
  let shots, stage, begun, moved;
  let settled = 0;
  Promise.all([
    fetch('shots').then((answer) => answer.json()),
    fetch('stage.luau').then((answer) => answer.text()),
  ])
    .then((order) => {
      [shots, stage] = order;
    })
    .catch((error) => {
      photo.failure = String(error);
    });
  const client = (script) => worker.postMessage({ script, server: false });
  photo.resume = () => {
    if (shots[photo.taken].camera) client(returned);
    photo.taken++;
    photo.ready = moved = undefined;
  };
  const hear = (line, step) => {
    const [, word, rest] = line.match(/BANANA_PHOTO (\w+) ?(.*)/) || [];
    if (word === 'failed') photo.failure ??= 'The work did not load. ' + rest;
    if (word === 'begin') {
      begun = step;
      if (rest) settled = Infinity;
    }
    if (word === 'aim') {
      client(turned(rest.split(' ').map(Number)));
      settled = step + 15;
    }
  };
  const opened = ({ readyMs, firstFrameMs }) =>
    readyMs !== null || performance.now() - firstFrameMs > longest;
  const holds = ({ camera, t }, { step, pending }) => {
    const due = begun + Math.round(t * rate);
    if (camera && moved === undefined && step >= due - 6) {
      client(placed(camera));
      moved = step;
    }
    if (step < due || step < (camera ? moved + 4 : settled)) return true;
    return pending > 0 && step < due + patience;
  };
  return {
    batch: () => (photo.ready === undefined ? 1 : frozen),
    read(logs) {
      const status = window.rookLoad;
      for (const line of logs) hear(line, status.step);
      if (stage && opened(status)) {
        worker.postMessage({ script: stage, server: true });
        stage = undefined;
      }
      const shot = shots?.[photo.taken];
      if (begun === undefined || !shot || photo.ready !== undefined || holds(shot, status)) return;
      photo.ready = (status.step - begun) / rate;
    },
  };
}
