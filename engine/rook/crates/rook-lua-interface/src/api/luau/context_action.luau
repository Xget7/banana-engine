-- ContextActionService's bindings (creator-docs ContextActionService):
-- input GUI didn't take goes to the highest-priority binding for it,
-- the most recently bound first among equals, until one doesn't return
-- Enum.ContextActionResult.Pass. Binding a name again replaces it.
-- Roblox's own (core) bindings hear input before a game's (Inference:
-- a game can't take Escape from the menu).
local std = ...
local task, table, typeof, string = std.task, std.table, std.typeof, std.string
local pcall = std.pcall
local new_instance, set_internal, game = std.new_instance, std.set_internal, std.game
local UDim2, Vector3 = UDim2, Vector3

local DEFAULT_PRIORITY = 2000 -- Enum.ContextActionPriority.Default

local stacks = { core = {}, game = {} }
local count = 0
-- Inputs a binding sank and hasn't seen end, by InputObject.
local active = {}
local activation_places = {}

local BUTTON_IMAGE = "https://www.roblox.com/asset/?id=97166444"
local PRESSED_IMAGE = "https://www.roblox.com/asset/?id=97166756"
local SLOTS = {
  UDim2.fromOffset(123, 70),
  UDim2.fromOffset(30, 60),
  UDim2.fromOffset(180, 160),
  UDim2.fromOffset(85, -25),
  UDim2.fromOffset(185, -25),
  UDim2.fromOffset(185, 260),
  UDim2.fromOffset(216, 65),
}
local slots = {}

local api = {}

local function find(stack, name)
  for i, b in stack do
    if b.name == name then
      return i
    end
  end
  return nil
end

local function find_binding(name)
  local i = find(stacks.game, name)
  if i then
    return stacks.game[i]
  end
  i = find(stacks.core, name)
  if i then
    return stacks.core[i]
  end
  return nil
end

-- A binding's input is an Enum.KeyCode, an Enum.UserInputType, an
-- Enum.PlayerActions item, or a one-character string naming a key.
local PLAYER_ACTIONS = {
  CharacterForward = { W = true, Up = true },
  CharacterBackward = { S = true, Down = true },
  CharacterLeft = { A = true },
  CharacterRight = { D = true },
  CharacterJump = { Space = true },
}

local function matches(want, key, inputType)
  local t = typeof(want)
  if t == "EnumItem" then
    if want.EnumType == Enum.PlayerActions then
      return PLAYER_ACTIONS[want.Name][key.Name] == true
    end
    return want == key or want == inputType
  elseif t == "string" then
    return string.upper(want) == key.Name
  end
  return false
end

local function matches_input(b, object)
  local key, inputType = object.KeyCode, object.UserInputType
  for _, want in b.inputs do
    if matches(want, key, inputType) then
      return true
    end
  end
  return false
end

local function destroy_button(b)
  local button = b.button
  b.button = nil
  b.image_label = nil
  b.text_label = nil
  if b.slot then
    slots[b.slot] = nil
    b.slot = nil
  end
  if button then
    pcall(function()
      button:Destroy()
    end)
  end
end

local function cancel_object()
  local o = new_instance("InputObject")
  set_internal(o, "KeyCode", Enum.KeyCode.Unknown)
  set_internal(o, "UserInputType", Enum.UserInputType.None)
  set_internal(o, "UserInputState", Enum.UserInputState.Cancel)
  set_internal(o, "Position", Vector3.new(0, 0, 0))
  set_internal(o, "Delta", Vector3.new(0, 0, 0))
  return o
end

local function send_cancel(b)
  task.spawn(function()
    if typeof(b.fn) == "function" then
      b.fn(b.name, Enum.UserInputState.Cancel, cancel_object())
    end
  end)
end

local function release(b)
  for object, bound in active do
    if bound == b then
      active[object] = nil
    end
  end
end

function api.unbind(kind, name)
  local stack = stacks[kind]
  local i = find(stack, name)
  if i then
    local b = table.remove(stack, i)
    destroy_button(b)
    release(b)
    send_cancel(b)
  end
end

function api.unbind_all(kind)
  local old = stacks[kind]
  stacks[kind] = {}
  if kind == "game" then
    activation_places = {}
  end
  for _, b in old do
    destroy_button(b)
  end
  for object, bound in active do
    if table.find(old, bound) then
      active[object] = nil
    end
  end
end

local function touch_enabled()
  local ok, uis = pcall(function()
    return game:GetService("UserInputService")
  end)
  return ok and uis.TouchEnabled == true
end

local function touch_button_frame()
  local ok, players = pcall(function()
    return game:GetService("Players")
  end)
  if not ok then
    return nil
  end
  local player = players.LocalPlayer
  if not player then
    return nil
  end
  local gui = player:FindFirstChildOfClass("PlayerGui") or player:FindFirstChild("PlayerGui")
  if not gui then
    return nil
  end
  local screen = gui:FindFirstChild("ContextActionGui")
  if not screen or not screen:IsA("ScreenGui") then
    screen = new_instance("ScreenGui")
    set_internal(screen, "Name", "ContextActionGui")
    set_internal(screen, "ResetOnSpawn", false)
    set_internal(screen, "ZIndexBehavior", Enum.ZIndexBehavior.Global)
    set_internal(screen, "Parent", gui)
  end
  local frame = screen:FindFirstChild("ContextButtonFrame")
  if not frame or not frame:IsA("Frame") then
    frame = new_instance("Frame")
    set_internal(frame, "Name", "ContextButtonFrame")
    set_internal(frame, "Size", UDim2.fromScale(0.3, 0.5))
    set_internal(frame, "Position", UDim2.fromScale(0.7, 0.5))
    set_internal(frame, "BackgroundTransparency", 1)
    set_internal(frame, "Parent", screen)
  end
  return frame
end

local function free_slot()
  for i = 1, #SLOTS do
    if not slots[i] then
      return i
    end
  end
  return nil
end

local function make_touch_button(b, frame)
  local slot = free_slot()
  if not slot then
    return
  end
  local button = new_instance("ImageButton")
  set_internal(button, "Name", "ContextActionButton")
  set_internal(button, "Size", UDim2.fromOffset(45, 45))
  set_internal(button, "Position", SLOTS[slot])
  set_internal(button, "BackgroundTransparency", 1)
  set_internal(button, "Image", BUTTON_IMAGE)
  local image = new_instance("ImageLabel")
  set_internal(image, "Name", "ActionIcon")
  set_internal(image, "Size", UDim2.fromScale(0.65, 0.65))
  set_internal(image, "Position", UDim2.fromScale(0.175, 0.175))
  set_internal(image, "BackgroundTransparency", 1)
  set_internal(image, "Parent", button)
  local label = new_instance("TextLabel")
  set_internal(label, "Name", "ActionTitle")
  set_internal(label, "Size", UDim2.fromScale(1, 1))
  set_internal(label, "BackgroundTransparency", 1)
  set_internal(label, "Text", "")
  set_internal(label, "TextSize", 18)
  set_internal(label, "Font", Enum.Font.SourceSansBold)
  set_internal(label, "TextColor3", Color3.new(1, 1, 1))
  set_internal(label, "TextStrokeTransparency", 0)
  set_internal(label, "TextWrapped", true)
  set_internal(label, "Parent", button)
  set_internal(button, "Parent", frame)
  local function press(object, image_shown)
    if object.UserInputType ~= Enum.UserInputType.Touch then
      return
    end
    set_internal(button, "Image", image_shown)
    if typeof(b.fn) == "function" then
      task.spawn(b.fn, b.name, object.UserInputState, object)
    end
  end
  button.InputBegan:Connect(function(object)
    if object.UserInputState == Enum.UserInputState.Begin then
      active[object] = b
      press(object, PRESSED_IMAGE)
    end
  end)
  button.InputEnded:Connect(function(object)
    if active[object] == b then
      active[object] = nil
      press(object, BUTTON_IMAGE)
    end
  end)
  slots[slot] = true
  b.slot = slot
  b.button, b.image_label, b.text_label = button, image, label
end

local function outranks(a, b)
  if a.priority ~= b.priority then
    return a.priority > b.priority
  end
  return a.order > b.order
end

local function canonical(want)
  if typeof(want) == "string" then
    return string.upper(want)
  end
  if typeof(want) == "EnumItem" and want.EnumType == Enum.KeyCode then
    return want.Name
  end
  return want
end

local function takes(b, want)
  for _, other in b.inputs do
    if canonical(other) == canonical(want) then
      return true
    end
  end
  return false
end

local function covered_by(stack, b, over)
  local covered = {}
  local function add(bound)
    if not table.find(covered, bound) then
      table.insert(covered, bound)
    end
  end
  for _, want in b.inputs do
    for _, bound in stack do
      if takes(bound, want) then
        add(bound)
        break
      end
    end
  end
  for object, bound in active do
    if (over or outranks(b, bound)) and matches_input(b, object) and table.find(stack, bound) then
      add(bound)
    end
  end
  return covered
end

function api.bind(kind, name, fn, touch, priority, ...)
  if typeof(priority) == "EnumItem" then
    priority = priority.Value
  end
  count += 1
  local b = {
    name = name,
    fn = fn,
    touch = touch,
    priority = priority or DEFAULT_PRIORITY,
    inputs = { ... },
    order = count,
  }
  local covered = covered_by(stacks[kind], b)
  if kind == "core" then
    for _, bound in covered_by(stacks.game, b, true) do
      table.insert(covered, bound)
    end
  end
  for _, bound in covered do
    release(bound)
    send_cancel(bound)
  end
  api.unbind(kind, name)
  local stack = stacks[kind]
  table.insert(stack, b)
  table.sort(stack, outranks)
  if touch and touch_enabled() then
    local frame = touch_button_frame()
    if frame then
      make_touch_button(b, frame)
    end
  end
end

-- The keys that activate an equipped Tool, by the input type they come
-- from (BindActivate). They aren't bindings: input still reaches
-- UserInputService unprocessed (measured, ButtonR2 from the
-- PlayerModule). Tools activate from them (M9 step 7).
local activators = {}

function api.bind_activate(inputType, ...)
  local keys = activators[inputType] or {}
  for _, key in { ... } do
    if not table.find(keys, key) then
      table.insert(keys, key)
    end
  end
  activators[inputType] = keys
  if not activation_places[inputType] then
    count += 1
    activation_places[inputType] = { priority = DEFAULT_PRIORITY, order = count }
  end
end

-- Without a key (or with KeyCode.Unknown), every key of the type.
function api.unbind_activate(inputType, key)
  local keys = activators[inputType]
  if keys == nil then
    return
  end
  if key == nil or key == Enum.KeyCode.Unknown then
    activators[inputType] = nil
    activation_places[inputType] = nil
    return
  end
  local i = table.find(keys, key)
  if i then
    table.remove(keys, i)
  end
  if #keys == 0 then
    activation_places[inputType] = nil
  end
end

-- Whether a key of an input type activates tools.
function api.activates(inputType, key)
  local keys = activators[inputType]
  return keys ~= nil and table.find(keys, key) ~= nil
end

local function held_places(kind)
  local places = table.clone(stacks[kind])
  if kind == "game" then
    for _, place in activation_places do
      table.insert(places, place)
    end
  end
  table.sort(places, function(a, b)
    return outranks(b, a)
  end)
  return places
end

-- What GetAllBoundActionInfo returns: each binding's info by name.
function api.info(kind)
  local all = {}
  local places = held_places(kind)
  for _, b in stacks[kind] do
    all[b.name] = {
      inputTypes = table.clone(b.inputs),
      priorityLevel = b.priority,
      stackOrder = table.find(places, b),
      createTouchButton = b.touch or nil,
      description = b.description,
      title = b.title,
      image = b.image,
    }
  end
  return all
end

function api.set_description(name, description)
  local b = find_binding(name)
  if b then
    b.description = description
  end
end

local function update_button(b, field, property, value)
  local target = field and b[field]
  if target and b.button and b.button.Parent ~= nil then
    pcall(set_internal, target, property, value)
  end
end

function api.set_image(name, image)
  local b = find_binding(name)
  if b then
    b.image = image ~= "" and image or nil
    update_button(b, "image_label", "Image", image)
  end
end

function api.set_title(name, title)
  local b = find_binding(name)
  if b then
    b.title = title ~= "" and title or nil
    update_button(b, "text_label", "Text", title)
  end
end

function api.set_position(name, position)
  local b = find_binding(name)
  if b then
    b.position = position
    update_button(b, "button", "Position", position)
  end
end

function api.get_button(name)
  local b = find_binding(name)
  if b and b.button and b.button.Parent ~= nil then
    return b.button
  end
  return nil
end

local function returned_pass(result)
  return typeof(result) == "EnumItem"
    and result:IsA("ContextActionResult")
    and result.Name == "Pass"
end

-- Offer an InputObject to the bindings; true if one took it. A callback
-- that yields takes it (Inference: its result isn't there to read yet).
function api.input(object)
  local key, inputType, state = object.KeyCode, object.UserInputType, object.UserInputState
  local ended = state == Enum.UserInputState.End or state == Enum.UserInputState.Cancel
  for _, kind in { "core", "game" } do
    for _, b in table.clone(stacks[kind]) do
      for _, want in b.inputs do
        if matches(want, key, inputType) then
          local result
          task.spawn(function()
            result = b.fn(b.name, state, object)
          end)
          if not returned_pass(result) then
            if ended then
              if active[object] == b then
                active[object] = nil
              end
            else
              active[object] = b
            end
            return true
          end
          break
        end
      end
    end
  end
  if ended then
    active[object] = nil
  end
  return false
end

return api
