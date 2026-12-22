const escaped = (text) => text.replaceAll('&', '&amp;').replaceAll('<', '&lt;');
let count = 0;
export const item = (kind, name, properties, children = '') =>
  `<Item class="${kind}" referent="W${count++}"><Properties><string name="Name">${name}</string>${properties}</Properties>${children}</Item>`;
export const part = (name, [x, y, z], [w, h, d], color, material = 256) =>
  item(
    'Part',
    name,
    `<bool name="Anchored">true</bool><CoordinateFrame name="CFrame"><X>${x}</X><Y>${y}</Y><Z>${z}</Z><R00>1</R00><R01>0</R01><R02>0</R02><R10>0</R10><R11>1</R11><R12>0</R12><R20>0</R20><R21>0</R21><R22>1</R22></CoordinateFrame><Vector3 name="size"><X>${w}</X><Y>${h}</Y><Z>${d}</Z></Vector3><Color3uint8 name="Color3uint8">${0xff000000 + color}</Color3uint8><token name="Material">${material}</token>`,
  );
export const script = (name, source, side = 1) =>
  item(
    'Script',
    name,
    `<token name="RunContext">${side}</token><ProtectedString name="Source">${escaped(source)}</ProtectedString>`,
  );
export const model = (...items) => `<roblox version="4">${items.join('')}</roblox>`;

const wood = 512;
const brick = 848;
export const parts = (x = 0, z = -40) => [
  part('Deck', [x, 0.5, z], [22, 1, 14], 0x8a5a33, wood),
  part('LeftPost', [x - 9, 6, z], [2, 10, 2], 0xb0402f, brick),
  part('RightPost', [x + 9, 6, z], [2, 10, 2], 0xb0402f, brick),
  part('Beam', [x, 12, z], [22, 2, 2], 0x2f62c9),
];

export const lantern = item(
  'Tool',
  'Lantern',
  '',
  part('Handle', [0, 0, 0], [1, 2, 1], 0xffc400).replace('<bool name="Anchored">true</bool>', ''),
);

export const late = (x = 0, z = -40) =>
  script(
    'Orb',
    `task.wait(2)
local orb = Instance.new("Part")
orb.Name = "Orb"
orb.Shape = Enum.PartType.Ball
orb.Size = Vector3.new(5, 5, 5)
orb.Position = Vector3.new(${x}, 7, ${z})
orb.Anchored = true
orb.Material = Enum.Material.Neon
orb.Color = Color3.fromRGB(255, 0, 255)
orb.Parent = workspace
`,
  );

export const hud = script(
  'Hud',
  `local screen = Instance.new("ScreenGui")
screen.Name = "Hud"
screen.Parent = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
local score = Instance.new("TextLabel")
score.AnchorPoint = Vector2.new(0.5, 0)
score.Position = UDim2.new(0.5, 0, 0, 16)
score.Size = UDim2.fromOffset(320, 56)
score.BackgroundColor3 = Color3.fromRGB(0, 255, 0)
score.TextColor3 = Color3.new(0, 0, 0)
score.TextSize = 32
score.Font = Enum.Font.GothamBold
score.Parent = screen
for seconds = 0, 60 do
  score.Text = "GATE OPEN " .. seconds
  task.wait(1)
end
`,
  2,
);
