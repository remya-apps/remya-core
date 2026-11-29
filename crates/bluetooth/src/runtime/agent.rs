use super::*;

pub(super) const AGENT_XML: &str = r#"<node><interface name="org.bluez.Agent1">
<method name="Release"/><method name="Cancel"/>
<method name="RequestPinCode"><arg type="o"/><arg type="s" direction="out"/></method>
<method name="DisplayPinCode"><arg type="o"/><arg type="s"/></method>
<method name="RequestPasskey"><arg type="o"/><arg type="u" direction="out"/></method>
<method name="DisplayPasskey"><arg type="o"/><arg type="u"/><arg type="q"/></method>
<method name="RequestConfirmation"><arg type="o"/><arg type="u"/></method>
<method name="RequestAuthorization"><arg type="o"/></method>
<method name="AuthorizeService"><arg type="o"/><arg type="s"/></method>
</interface></node>"#;

pub(super) fn agent(
    state: &Shared,
    sender: Option<&str>,
    method: &str,
    args: &Variant,
    invocation: gio::DBusMethodInvocation,
) {
    let mut s = state.borrow_mut();
    if sender != s.owner.as_deref() {
        invocation.return_dbus_error("org.bluez.Error.Rejected", "Unknown Bluetooth service");
        return;
    }
    if method == "Release" || method == "Cancel" {
        s.reject_prompt("Canceled");
        if method == "Release" {
            s.registered = false;
        }
        invocation.return_value(Some(&().to_variant()));
        s.publish();
        return;
    }
    let device = args.child_value(0).str().unwrap_or_default().to_owned();
    if !s.running() || s.operation["kind"] != "pair" || s.operation["device"] != device {
        invocation.return_dbus_error("org.bluez.Error.Rejected", "No matching pairing operation");
        return;
    }
    s.reject_prompt("Canceled");
    s.next += 1;
    s.prompt = json!({"id":s.next,"kind":method,"device":device});
    match method {
        "DisplayPinCode" => s.prompt["code"] = json!(args.child_value(1).str()),
        "DisplayPasskey" | "RequestConfirmation" => {
            s.prompt["code"] = json!(format!(
                "{:06}",
                args.child_value(1).get::<u32>().unwrap_or_default()
            ));
            if method == "DisplayPasskey" {
                s.prompt["entered"] = json!(args.child_value(2).get::<u16>());
            }
        }
        "AuthorizeService" => s.prompt["service"] = json!(args.child_value(1).str()),
        _ => {}
    }
    if method.starts_with("Display") {
        invocation.return_value(Some(&().to_variant()));
    } else {
        s.pending = Some(invocation);
    }
    s.publish();
}
