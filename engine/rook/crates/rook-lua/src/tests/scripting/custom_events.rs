use rook_dom::Dom;

use crate::Runtime;
use crate::runtime::scheduler::Clock;
use crate::tests::*;

#[test]
fn custom_event_receivers_attach_and_detach_with_source() {
    expect(
        r##"
        local event = Instance.new("CustomEvent")
        local receiver = Instance.new("CustomEventReceiver")
        print(typeof(event:GetAttachedReceivers()), #event:GetAttachedReceivers())
        local function watch(label, signal)
            return signal:Connect(function(...)
                local parts = { label }
                for i = 1, select("#", ...) do
                    local v = select(i, ...)
                    table.insert(parts, typeof(v) == "Instance" and v.ClassName or tostring(v))
                end
                print(table.concat(parts, " "))
            end)
        end
        watch("event-conn", event.ReceiverConnected)
        watch("event-disc", event.ReceiverDisconnected)
        watch("recv-conn", receiver.EventConnected)
        watch("recv-disc", receiver.EventDisconnected)
        receiver.Source = event
        print(#event:GetAttachedReceivers(), event:GetAttachedReceivers()[1] == receiver, receiver.Source == event)
        receiver.Source = event
        receiver.Source = nil
        print(#event:GetAttachedReceivers(), receiver.Source)
        "##,
        0,
        &[
            "table 0",
            "event-conn CustomEventReceiver",
            "recv-conn CustomEvent",
            "1 true true",
            "event-disc CustomEventReceiver",
            "recv-disc CustomEvent",
            "0 nil",
        ],
    );
}

#[test]
fn moving_source_disconnects_the_old_event_and_connects_the_new_one() {
    expect(
        r##"
        local a = Instance.new("CustomEvent")
        local b = Instance.new("CustomEvent")
        local receiver = Instance.new("CustomEventReceiver")
        local part = Instance.new("Part")
        local function name(v)
            if v == a then return "a" elseif v == b then return "b"
            elseif v == receiver then return "r"
            elseif v == part then return "part" else return tostring(v) end
        end
        local function log(label)
            return function(v) print(label, name(v)) end
        end
        a.ReceiverConnected:Connect(log("a.conn"))
        a.ReceiverDisconnected:Connect(log("a.disc"))
        b.ReceiverConnected:Connect(log("b.conn"))
        b.ReceiverDisconnected:Connect(log("b.disc"))
        receiver.EventConnected:Connect(log("r.conn"))
        receiver.EventDisconnected:Connect(log("r.disc"))
        receiver.Source = a
        receiver.Source = b
        receiver.Source = part
        print("attached", #a:GetAttachedReceivers(), #b:GetAttachedReceivers(), receiver.Source == part)
        receiver.Source = a
        print("attached2", #a:GetAttachedReceivers(), #b:GetAttachedReceivers(), a:GetAttachedReceivers()[1] == receiver)
        "##,
        0,
        &[
            "a.conn r",
            "r.conn a",
            "a.disc r",
            "r.disc a",
            "b.conn r",
            "r.conn b",
            "b.disc r",
            "r.disc b",
            "attached 0 0 false",
            "a.conn r",
            "r.conn a",
            "attached2 1 0 true",
        ],
    );
}

#[test]
fn set_value_notifies_only_attached_receivers_and_returns_nothing() {
    expect(
        r##"
        local eventA = Instance.new("CustomEvent")
        local eventB = Instance.new("CustomEvent")
        local r1 = Instance.new("CustomEventReceiver")
        local r2 = Instance.new("CustomEventReceiver")
        local other = Instance.new("CustomEventReceiver")
        r1.Source = eventA
        r2.Source = eventA
        other.Source = eventB
        local order = {}
        r1.SourceValueChanged:Connect(function(v)
            print("r1", typeof(v), v)
            table.insert(order, "r1")
        end)
        r2.SourceValueChanged:Connect(function(v)
            print("r2", typeof(v), v)
            table.insert(order, "r2")
        end)
        other.SourceValueChanged:Connect(function(v)
            print("other", v)
        end)
        print("before", r1:GetCurrentValue(), other:GetCurrentValue(), typeof(r1:GetCurrentValue()))
        local count = select("#", eventA:SetValue(0.25))
        print("set", count, #eventA:GetAttachedReceivers(), #eventB:GetAttachedReceivers())
        print("current", r1:GetCurrentValue(), r2:GetCurrentValue(), other:GetCurrentValue())
        print("order", table.concat(order, ","))
        local function report(label, fn)
            local ok, err = pcall(fn)
            print(label, ok, err)
        end
        report("set missing value", function() eventA:SetValue() end)
        report("set nil value", function() eventA:SetValue(nil) end)
        report("set string value", function() eventA:SetValue("x") end)
        report("set table value", function() eventA:SetValue({}) end)
        report("set boolean value", function() eventA:SetValue(true) end)
        eventA:SetValue(1.25)
        print("current2", r1:GetCurrentValue(), r2:GetCurrentValue(), other:GetCurrentValue())
        "##,
        0,
        &[
            "before 0 0 number",
            "r1 number 0.25",
            "r2 number 0.25",
            "set 0 2 1",
            "current 0.25 0.25 0",
            "order r1,r2",
            "set missing value false Argument 1 missing or nil",
            "set nil value false Argument 1 missing or nil",
            "set string value false Unable to cast string to float",
            "set table value false Unable to cast Array to float",
            "set boolean value false Unable to cast bool to float",
            "r1 number 1",
            "r2 number 1",
            "current2 1 1 0",
        ],
    );
}

#[test]
fn set_value_clamps_to_unit_interval_and_notifies_only_on_change() {
    expect(
        r##"
        local event = Instance.new("CustomEvent")
        local receiver = Instance.new("CustomEventReceiver")
        receiver.Source = event
        local values = {}
        receiver.SourceValueChanged:Connect(function(value)
            table.insert(values, string.format("%g", value))
        end)
        local levels = {}
        for _, value in {-1, 0, 0.25, 0.5, 1, 1.5, 2.5} do
            event:SetValue(value)
            table.insert(levels, string.format("%g:%g", value, receiver:GetCurrentValue()))
        end
        print("levels", table.concat(levels, ","))
        event:SetValue(2.5)
        print("after-first", string.format("%g", receiver:GetCurrentValue()), table.concat(values, ","))
        event:SetValue(-1.25)
        print("after-second", string.format("%g", receiver:GetCurrentValue()), table.concat(values, ","))
        receiver.Source = nil
        print("detached", #event:GetAttachedReceivers())
        receiver.Source = event
        print("reattached", #event:GetAttachedReceivers(), receiver:GetCurrentValue() == 2.5 or receiver:GetCurrentValue() == -1.25)
        "##,
        0,
        &[
            "levels -1:0,0:0,0.25:0.25,0.5:0.5,1:1,1.5:1,2.5:1",
            "after-first 1 0.25,0.5,1",
            "after-second 0 0.25,0.5,1,0",
            "detached 0",
            "reattached 1 false",
        ],
    );
}

#[test]
fn current_value_reads_the_attached_events_value_or_the_one_held() {
    expect(
        r##"
        local eventA = Instance.new("CustomEvent")
        local eventB = Instance.new("CustomEvent")
        local receiver = Instance.new("CustomEventReceiver")
        local part = Instance.new("Part")
        eventA:SetValue(0.75)
        print("unattached", receiver:GetCurrentValue())
        receiver.Source = eventA
        print("attached", receiver:GetCurrentValue(), typeof(receiver:GetCurrentValue()))
        receiver.Source = eventB
        print("switched", receiver:GetCurrentValue())
        eventB:SetValue(0.5)
        print("eventB", receiver:GetCurrentValue())
        receiver.Source = part
        print("non-event", receiver:GetCurrentValue())
        receiver.Source = nil
        print("nil source", receiver:GetCurrentValue())
        print("discard", select("#", receiver:GetCurrentValue()))
        "##,
        0,
        &[
            "unattached 0",
            "attached 0.75 number",
            "switched 0",
            "eventB 0.5",
            "non-event 0.5",
            "nil source 0.5",
            "discard 1",
        ],
    );
}

#[test]
fn a_receiver_holds_the_value_it_last_took() {
    expect(
        r##"
        local function event(value)
            local it = Instance.new("CustomEvent")
            it:SetValue(value)
            return it
        end
        local receiver, heard = Instance.new("CustomEventReceiver"), {}
        receiver.SourceValueChanged:Connect(function(v) table.insert(heard, string.format("%g", v)) end)
        local function say(label)
            task.wait()
            print(string.format("%s %g [%s]", label, receiver:GetCurrentValue(), table.concat(heard, ",")))
            table.clear(heard)
        end
        local a, b, c = event(0.75), event(0.25), Instance.new("CustomEvent")
        say("fresh")
        receiver.Source = a
        say("attached to a")
        receiver.Source = nil
        say("nil")
        a:SetValue(0.5)
        say("detached event set")
        receiver.Source = b
        say("attached to b")
        receiver.Source = c
        say("attached to unset")
        c:SetValue(0.6)
        say("set")
        c:Destroy()
        say("event destroyed")
        receiver.Source = b
        say("attached to b again")
        receiver.Source = Instance.new("Part")
        say("after a Part")
        receiver.Source = nil
        say("nil after a Part")
        receiver.Source = b
        say("attached once more")
        receiver:Destroy()
        say("receiver destroyed")
        "##,
        16,
        &[
            "fresh 0 []",
            "attached to a 0.75 [0.75]",
            "nil 0 [0]",
            "detached event set 0 []",
            "attached to b 0.25 [0.25]",
            "attached to unset 0 [0]",
            "set 0.6 [0.6]",
            "event destroyed 0.6 []",
            "attached to b again 0.25 [0.25]",
            "after a Part 0.25 []",
            "nil after a Part 0.25 []",
            "attached once more 0.25 []",
            "receiver destroyed 0.25 []",
        ],
    );
}

#[test]
fn destroying_a_receiver_or_event_cleans_up_attachments_and_notifications() {
    expect(
        r##"
        local event = Instance.new("CustomEvent")
        local r1 = Instance.new("CustomEventReceiver")
        local r2 = Instance.new("CustomEventReceiver")
        event.Name = "Event"
        r1.Name = "R1"
        r2.Name = "R2"
        local calls = {}
        event.ReceiverDisconnected:Connect(function(receiver)
            table.insert(calls, "event-disc:" .. receiver.Name)
        end)
        r1.EventDisconnected:Connect(function(e)
            table.insert(calls, "r1-disc:" .. e.Name)
        end)
        r2.EventDisconnected:Connect(function(e)
            table.insert(calls, "r2-disc:" .. e.Name)
        end)
        r1.Source = event
        r2.Source = event
        r1.SourceValueChanged:Connect(function(v)
            table.insert(calls, "r1-value:" .. tostring(v))
        end)
        r2.SourceValueChanged:Connect(function(v)
            table.insert(calls, "r2-value:" .. tostring(v))
        end)
        print("attached", #event:GetAttachedReceivers())
        r1:Destroy()
        print("after r1 destroy", #event:GetAttachedReceivers(), event:GetAttachedReceivers()[1] == r2, table.concat(calls, ","))
        event:SetValue(0.25)
        print("value calls", table.concat(calls, ","))
        calls = {}
        event:Destroy()
        print("after event destroy", #event:GetAttachedReceivers(), table.concat(calls, ","))
        event:SetValue(0.5)
        print("detached", r2:GetCurrentValue(), table.concat(calls, ","))
        "##,
        0,
        &[
            "attached 2",
            "after r1 destroy 1 true event-disc:R1",
            "value calls event-disc:R1,r2-value:0.25",
            "after event destroy 0 r2-disc:Event",
            "detached 0.25 r2-disc:Event",
        ],
    );
}

#[test]
fn custom_events_work_on_clients_and_are_isolated_per_data_model() {
    let server = run(
        r##"
        local event = Instance.new("CustomEvent")
        local receiver = Instance.new("CustomEventReceiver")
        receiver.Source = event
        event:SetValue(0.75)
        print(receiver:GetCurrentValue(), #event:GetAttachedReceivers())
        "##,
        0,
    );
    assert_eq!(server, ["0.75 1"]);

    let fresh = run(
        r##"
        local event = Instance.new("CustomEvent")
        local receiver = Instance.new("CustomEventReceiver")
        receiver.Source = event
        print(receiver:GetCurrentValue(), #event:GetAttachedReceivers())
        "##,
        0,
    );
    assert_eq!(fresh, ["0 1"]);

    let rt = Runtime::new(Dom::new(), Clock::Fixed { step: 1.0 / 60.0 }).unwrap();
    rt.world_mut().is_client = true;
    rt.run_source(
        "Workspace.Client",
        r##"
        local event = Instance.new("CustomEvent")
        local receiver = Instance.new("CustomEventReceiver")
        local seen
        receiver.SourceValueChanged:Connect(function(v) seen = v end)
        receiver.Source = event
        event:SetValue(0.5)
        print(receiver:GetCurrentValue(), seen, #event:GetAttachedReceivers())
        "##,
        None,
    )
    .unwrap();
    assert_eq!(finish(&rt, 0), ["0.5 0.5 1"]);
}

#[test]
fn current_value_rejects_an_other_class_as_self() {
    expect(
        r##"
        local receiver = Instance.new("CustomEventReceiver")
        local event = Instance.new("CustomEvent")
        local read = receiver.GetCurrentValue
        local ok, err = pcall(function() return read(event) end)
        print(ok, err)
        print(select("#", receiver:GetCurrentValue()))
        "##,
        0,
        &[
            "false Expected ':' not '.' calling member function GetCurrentValue",
            "1",
        ],
    );
}

#[test]
fn custom_event_receiver_connection_events_come_in_disconnect_then_connect_order() {
    expect(
        r##"
        local event = Instance.new("CustomEvent")
        local receiver = Instance.new("CustomEventReceiver")
        local log = {}
        event.ReceiverConnected:Connect(function() table.insert(log, "event-connected") end)
        event.ReceiverDisconnected:Connect(function() table.insert(log, "event-disconnected") end)
        receiver.EventConnected:Connect(function() table.insert(log, "receiver-connected") end)
        receiver.EventDisconnected:Connect(function() table.insert(log, "receiver-disconnected") end)
        receiver.Source = event
        receiver.Source = nil
        print(table.concat(log, ","))
        "##,
        0,
        &["event-connected,receiver-connected,event-disconnected,receiver-disconnected"],
    );
}
