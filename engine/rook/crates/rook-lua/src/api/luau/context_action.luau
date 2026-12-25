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
-- Inputs a binding sank and hasn't seen end, by InputObject; a binding
-- still in progress gets Cancel when it's unbound or another action is
-- bound over it (creator-docs ContextActionService:BindAction).
local active = {}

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

local function cancel_active(b)
  local objects = {}
  for object, bound in active do
    if bound == b then
      table.insert(objects, object)
    end
  end
  for _, object in objects do
    active[object] = nil
    send_cancel(b)
  end
end

function api.unbind(kind, name)
  local stack = stacks[kind]
  local i = find(stack, name)
  if i then
    local b = table.remove(stack, i)
    destroy_button(b)
    cancel_active(b)
  end
end

function api.unbind_all(kind)
  local old = stacks[kind]
  stacks[kind] = {}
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
    set_internal(screen, "Parent", gui)
  end
  local frame = screen:FindFirstChild("ContextButtonFrame")
  if not frame or not frame:IsA("Frame") then
    frame = new_instance("Frame")
    set_internal(frame, "Name", "ContextButtonFrame")
    set_internal(frame, "Parent", screen)
  end
  return frame
end

local function make_touch_button(frame, name)
  local existing = 0
  for _, child in frame:GetChildren() do
    if child:IsA("ImageButton") then
      existing += 1
    end
  end
  if existing >= 7 then
    return nil
  end
  local button = new_instance("ImageButton")
  set_internal(button, "Name", name)
  set_internal(button, "Size", UDim2.fromOffset(70, 70))
  set_internal(button, "Position", UDim2.new(0, 0, 0, 0))
  local image = new_instance("ImageLabel")
  set_internal(image, "Name", "ImageLabel")
  set_internal(image, "Size", UDim2.fromScale(1, 1))
  set_internal(image, "BackgroundTransparency", 1)
  set_internal(image, "Parent", button)
  local label = new_instance("TextLabel")
  set_internal(label, "Name", "TextLabel")
  set_internal(label, "Size", UDim2.fromScale(1, 1))
  set_internal(label, "BackgroundTransparency", 1)
  set_internal(label, "Text", name)
  set_internal(label, "Parent", button)
  set_internal(button, "Parent", frame)
  return button, image, label
end

local function outranks(a, b)
  if a.priority ~= b.priority then
    return a.priority > b.priority
  end
  return a.order > b.order
end

-- Cancel bindings whose held input this new action now takes over.
local function cancel_overlapping(b)
  local doomed = {}
  for object, bound in active do
    if bound ~= b and outranks(b, bound) and matches_input(b, object) then
      if not table.find(doomed, bound) then
        table.insert(doomed, bound)
      end
    end
  end
  for _, bound in doomed do
    cancel_active(bound)
  end
end

function api.bind(kind, name, fn, touch, priority, ...)
  local i = find(stacks[kind], name)
  if i then
    for _, bound in active do
      if bound == stacks[kind][i] then
        send_cancel(bound)
      end
    end
  end
  api.unbind(kind, name)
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
  local stack = stacks[kind]
  table.insert(stack, b)
  table.sort(stack, function(a, c)
    if a.priority ~= c.priority then
      return a.priority > c.priority
    end
    return a.order > c.order
  end)
  cancel_overlapping(b)
  if touch and touch_enabled() then
    local frame = touch_button_frame()
    if frame then
      b.button, b.image_label, b.text_label = make_touch_button(frame, name)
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
end

-- Without a key (or with KeyCode.Unknown), every key of the type.
function api.unbind_activate(inputType, key)
  local keys = activators[inputType]
  if keys == nil then
    return
  end
  if key == nil or key == Enum.KeyCode.Unknown then
    activators[inputType] = nil
    return
  end
  local i = table.find(keys, key)
  if i then
    table.remove(keys, i)
  end
end

-- Whether a key of an input type activates tools.
function api.activates(inputType, key)
  local keys = activators[inputType]
  return keys ~= nil and table.find(keys, key) ~= nil
end

-- What GetAllBoundActionInfo returns: each binding's info by name.
function api.info(kind)
  local all = {}
  for _, b in stacks[kind] do
    all[b.name] = {
      inputTypes = table.clone(b.inputs),
      priorityLevel = b.priority,
      stackOrder = b.order,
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
    b.image = image
    update_button(b, "image_label", "Image", image)
  end
end

function api.set_title(name, title)
  local b = find_binding(name)
  if b then
    b.title = title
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
