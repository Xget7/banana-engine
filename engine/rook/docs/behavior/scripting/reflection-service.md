# ReflectionService

Checked against Studio 0.751 on 2026-12-22, in two Play sessions, server and client.
The entries' other fields follow the Creator Hub snapshot of 2026-12-18.

## Arguments

- `GetClass()` raises `Argument 2 missing or nil`, counting the service as the first argument (measured).
  `GetEventsOfClass`, `GetMethodsOfClass` and `GetPropertiesOfClass` carry the same `CustomLuaState` tag and get the same text (Inference).
- A class filter whose `IsA` is not a string raises `ReflectionClassFilter's IsA field is expected to be type string` (measured on `GetClass`).
- The text for a boolean filter field of the wrong type is not measured, so Rook keeps the [cast error](argument-casts.md).

## Types

Creator Hub gives `Type` and `ReturnType` the type `ReflectionType` and does not describe it.
In Studio these all read as nil (measured):

- `Parameters[1].Type.Name` for the event `ChildAdded` and the method `FindFirstChild`
- `ReturnType.Name` and `ReturnType.Category` for `FindFirstChild`
- `Type.Name` for the property `Anchored`
- `CanYield` for `FindFirstChild`

Rook returns the type's name as a string, such as `Instance`, `bool` or `void`.
That fits the nil reads and Creator Hub's remark that a method returning nothing has `"void"`, but it is Inference: a table with other keys fits the nil reads too.
Rook sets `CanYield` to true for a method that yields and leaves it out otherwise, where only the second half is measured.
A probe that logs `typeof` and every key of `Type` and `ReturnType`, and `CanYield` of `WaitForChild`, would settle both.
