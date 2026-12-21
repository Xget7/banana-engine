local filter = Instance.new("AudioFilter")
filter.FilterType = Enum.AudioFilterType.Peak
filter.Frequency = 1000
filter.Gain = 6
filter.Q = 2
assert(math.abs(filter:GetGainAt(1000) - 6) < 0.001, "peak gain")
filter.FilterType = Enum.AudioFilterType.Lowpass12dB
filter.Q = math.sqrt(0.5)
-- Studio 0.751.0.7511598 measured this pair on server and client twice
-- (out/relay-coverage/controls-102-025): 20 kHz -70.2167511 dB and
-- 40 kHz/23,997.6 Hz -197.8757477 dB, a 127.6589966 dB slope.
local slope = filter:GetGainAt(20000) - filter:GetGainAt(40000)
assert(math.abs(slope - 127.658997) < 0.02, "lowpass slope " .. slope)

local player = Instance.new("AudioPlayer")
local emitter = Instance.new("AudioEmitter")
local wire = Instance.new("Wire")
player.Parent = workspace
emitter.Parent = workspace
wire.Parent = workspace
local events = {}
local connection = emitter.WiringChanged:Connect(function(connected, pin, edge, source)
  assert(edge == wire and source == player and pin == "Input", "wrong endpoint")
  table.insert(events, tostring(connected))
end)
wire.SourceInstance = player
wire.TargetInstance = emitter
assert(wire.Connected, "valid connection")
wire.TargetName = "Missing"
assert(not wire.Connected, "invalid pin")
wire.TargetName = "Input"
wire:Destroy()
task.wait()
assert(table.concat(events, ",") == "true,false,true,false", table.concat(events, ","))
connection:Disconnect()
emitter:Destroy()
player:Destroy()
filter:Destroy()
return true
