local mode = Enum.KeyInterpolationMode.Linear
local separate = Instance.new("ValueCurve")
separate:InsertKeyValue(0, 2, mode)
separate:InsertKeyValue(2, 6, mode)
log("insert key value", separate.Length, tostring(separate:GetValueAtTime(1)))

local keyed = Instance.new("ValueCurve")
local a = keyed:InsertKey(ValueCurveKey.new(0, 2, mode))
local b = keyed:InsertKey(ValueCurveKey.new(2, 6, mode))
log(
    "insert key",
    keyed.Length,
    tostring(a[1]) .. "/" .. tostring(a[2]),
    tostring(b[1]) .. "/" .. tostring(b[2]),
    tostring(keyed:GetValueAtTime(1))
)

local default = Instance.new("ValueCurve")
default:InsertKeyValue(0, 2)
default:InsertKeyValue(2, 6)
log("default mode", tostring(default:GetKeyAtIndex(1).Interpolation), tostring(default:GetValueAtTime(1)))

separate:Destroy()
keyed:Destroy()
default:Destroy()
