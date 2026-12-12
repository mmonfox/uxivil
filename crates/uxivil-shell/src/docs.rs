use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rust_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n == "target" || n == "vendor") {
                continue;
            }
            rust_sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn nothing_but_the_event_loop_ends_the_shell() {
    let entry = repo().join("crates/uxivil-shell/src/lib.rs");
    let mut files = Vec::new();
    rust_sources(&repo().join("crates"), &mut files);
    let mut enders = Vec::new();
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        let surface_from = if file == entry { text.find("Shell::run(").expect("the shell entry point opens its surface") } else { 0 };
        for call in [["process::", "exit("].concat(), ["process::", "abort("].concat()] {
            for (at, _) in text.match_indices(&call).filter(|&(at, _)| at >= surface_from) {
                enders.push(format!("{}:{}", file.display(), text[..at].lines().count()));
            }
        }
    }
    assert!(
        enders.is_empty(),
        "the process is ended from beside the event loop, so the main thread can be inside the GPU driver while exit tears the driver down: {enders:?}"
    );
}

#[test]
fn drawing_never_waits_on_the_compositor() {
    let entry = std::fs::read_to_string(repo().join("crates/uxivil-shell/src/lib.rs")).expect("the shell entry point");
    let chosen = entry.find("present_without_waiting_on_the_compositor();").expect("the shell picks how it presents");
    assert!(chosen < entry.find("Shell::run(").expect("the shell opens its surface"), "the present mode is read when the surface is made");
    let picks = body_of(&entry, "fn present_without_waiting_on_the_compositor(");
    assert!(picks.contains("\"mailbox\""), "a vsync (FIFO) present blocks the event loop until the compositor repaints, which an idle screen may not do for seconds");
    let layer = std::fs::read_to_string(repo().join("vendor/layershellev/src/lib.rs")).expect("the vendored layer shell");
    let redraws: Vec<&str> = ["ReturnData::RedrawAllRequest =>", "ReturnData::RedrawIndexRequest(id) =>"]
        .iter()
        .map(|arm| {
            assert_eq!(layer.matches(arm).count(), 1, "{arm} is answered in one place, the paced one; a second answer draws without waiting its turn");
            let body = layer.split(arm).nth(1).unwrap_or_else(|| panic!("{arm} is where it was"));
            &body[..body.find("ReturnData::").unwrap_or(body.len())]
        })
        .collect();
    for arm in redraws {
        let paced = arm.find("frame_due(").expect("a present that does not block must be paced by the compositor's frame callbacks instead");
        let drawn = arm.find("RequestMessages(&refresh)").expect("the arm draws");
        assert!(paced < drawn, "the frame callback is asked for before the frame it paces is committed");
    }
    assert!(layer.contains("impl<T> Dispatch<WlCallback, id::Id>"), "a redraw held back for a frame in flight is let go when the compositor reports it shown");
}

#[test]
fn a_seat_announced_again_keeps_the_devices_it_already_gave() {
    let layer = std::fs::read_to_string(repo().join("vendor/layershellev/src/lib.rs")).expect("the vendored layer shell");
    let seat = body_of(&layer, "impl<T: 'static> Dispatch<wl_seat::WlSeat, ()> for WindowState<T>");
    for (held, made) in [("state.keyboard_state", "seat.get_keyboard("), ("state.pointer", "seat.get_pointer("), ("state.touch", "seat.get_touch(")] {
        assert_eq!(seat.matches(made).count(), 1, "{made} is asked in one place");
        let before = &seat[..seat.find(made).expect("the seat hands the device out")];
        let guard = before.rfind(&format!("{held}.is_none()")).unwrap_or_else(|| panic!("{made} is asked only while no {held} is held: every one the compositor hands out hears every press"));
        assert!(!before[guard..].contains('}'), "the guard on {held} is the one around {made}");
    }
    assert!(seat.matches("!capabilities.contains(").count() >= 3, "a device the seat withdraws is let go");
    assert!(seat.contains("pointer.release()") && seat.contains("touch.release()"), "a withdrawn pointer or touch is released, not left to hear presses");
}

#[test]
fn a_layer_the_renderer_skips_still_takes_its_turn_in_every_pipeline() {
    let manifest = std::fs::read_to_string(repo().join("Cargo.toml")).expect("the workspace manifest");
    assert!(manifest.contains("iced_wgpu = { path = \"vendor/iced_wgpu\" }"), "the shell draws with the vendored renderer, which carries the fix");
    let wgpu = std::fs::read_to_string(repo().join("vendor/iced_wgpu/src/lib.rs")).expect("the vendored renderer");
    let render = body_of(&wgpu, "    fn render(");
    let walk = &render[render.find("for layer in self.layers.iter()").expect("the renderer walks its layers")..];
    let skip = &walk[..walk.find("continue;").expect("a layer it cannot draw is skipped")];
    for count in ["quad_layer +=", "mesh_layer +=", "text_layer +=", "image_layer +="] {
        assert!(skip.contains(count), "a skipped layer still advances {count}: without it every later layer draws the batch prepared for the one before it (user, 2026-10-03: \"icons disappear for a split frame when dragging in/out the quick actions\")");
    }
    assert_eq!(walk.matches("continue;").count(), 1, "there is one way to skip a layer, and it is the one that keeps the counts");
}

#[test]
fn the_vendored_input_region_is_committed() {
    let text = std::fs::read_to_string(repo().join("vendor/iced_layershell/src/application.rs")).expect("the vendored layer shell");
    let arm = text.split("SetInputRegion").nth(1).expect("the input region arm");
    let set = arm.find("set_input_region").expect("the arm sets a region");
    let commit = arm.find(".commit()").expect("a region the compositor never applies is no region at all");
    assert!(commit > set, "the surface is committed after the region is set, or the compositor keeps the old one");
}

#[test]
fn the_vendored_redraw_is_not_put_back_in_the_queue_it_came_out_of() {
    let text = std::fs::read_to_string(repo().join("vendor/iced_layershell/src/application.rs")).expect("the vendored layer shell");
    let draw = text.split("IcedLayerEvent::RequestRefresh").nth(1).expect("the refresh arm");
    let arm = draw.split("IcedLayerEvent::NormalUpdate").next().expect("the arm ends where the next one begins");
    assert!(arm.contains("runtime.broadcast"), "the frame subscription is fed from here");
    assert!(arm.contains("redraw_request: Some(request)"), "a widget animating itself - a caret - asks for its next frame here and nowhere else");
    assert!(
        !arm.contains("events.push(redraw_event"),
        "a redraw queued as an event is answered with another redraw: the shell then draws at the compositor's frame rate with nothing moving"
    );
}

#[test]
fn a_frame_asked_for_later_is_drawn_when_its_instant_comes_and_not_before() {
    let text = std::fs::read_to_string(repo().join("vendor/iced_layershell/src/application.rs")).expect("the vendored layer shell");
    let answer = body_of(&text, "fn redraw_now(");
    assert!(answer.contains("RedrawRequest::At(at) if at > Instant::now()"), "a request for a later instant is told apart from one for the next frame");
    assert!(answer.contains("false"), "and is not drawn now");
    assert!(!text.contains("redraw_request: Some(_)"), "every place that reads a widget's request for a frame reads which instant it asked for");
    assert_eq!(text.matches("redraw_request: Some(request)").count(), text.matches("redraw_now(request, &mut redraw_at)").count(), "and answers it through the one place that knows about instants");
    let update = text.split("IcedLayerEvent::NormalUpdate =>").nth(1).expect("the update arm");
    let due = update.find("redraw_at.is_some_and(|at| at <= Instant::now())").expect("the update arm looks for a request whose instant has come");
    let skip = update.find("continue;").expect("an update with nothing to do is skipped");
    assert!(due < skip, "a frame that is due is asked for even when nothing else happened");
}

#[test]
fn flipping_the_dock_restates_everything_the_compositor_holds_per_edge() {
    let text = std::fs::read_to_string(repo().join("crates/uxivil-shell/src/lib.rs")).expect("the shell entry point");
    let flip = text.split("AnchorChange").nth(1).expect("the dock flip tells the compositor its new anchor");
    let tail = &flip[..flip.len().min(600)];
    assert!(tail.contains("Effect::Region"), "an input region measured from one edge is stale at the other: restate it with the anchor");
    assert!(tail.contains("MarginChange"), "a margin measured from one edge is stale at the other: restate it with the anchor");
}

#[test]
fn a_bus_name_another_daemon_already_holds_is_never_waited_for() {
    for (file, name) in [
        ("crates/uxivil-core/src/notify/server.rs", "org.freedesktop.Notifications"),
        ("crates/uxivil-core/src/tray.rs", "StatusNotifierWatcher"),
    ] {
        let text = std::fs::read_to_string(repo().join(file)).unwrap_or_else(|_| panic!("{file}"));
        let claim = text.split("request_name_with_flags").nth(1).unwrap_or_else(|| panic!("{file} claims a bus name"));
        let flags = text.split("RequestNameFlags").nth(1).unwrap_or("");
        assert!(text.contains("RequestNameFlags::DoNotQueue"), "{name} is claimed without DoNotQueue, so a daemon already holding it leaves us queued and silent: {flags}");
        let answer: String = claim.chars().take(400).collect();
        assert!(answer.contains("PrimaryOwner"), "{name}: the reply is not compared against PrimaryOwner, so being queued would read as success");
    }
}

#[test]
fn every_bus_name_claim_in_the_tree_hears_a_name_held_elsewhere_as_an_answer() {
    let call = [".request_name", "_with_flags("].concat();
    let mut files = Vec::new();
    rust_sources(&repo().join("crates"), &mut files);
    let mut claims = 0;
    let mut raw = Vec::new();
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        for (at, _) in text.match_indices(&call) {
            claims += 1;
            let line_start = text[..at].rfind('\n').map_or(0, |n| n + 1);
            if !text[line_start..at].contains("bus::claimed(") && !text[line_start..at].contains(" claimed(") {
                raw.push(format!("{}:{}", file.display(), text[..at].lines().count()));
            }
        }
    }
    assert!(claims >= 3, "the shell claims the notification and tray names, and the claim itself is tested: {claims}");
    assert!(raw.is_empty(), "zbus answers a name held elsewhere with an error, so a claim read raw never reaches its arm for that: {raw:?}");
}

#[test]
fn every_compositor_dispatch_goes_through_the_adapter_that_reads_its_answer() {
    let verb = ["\"dis", "patch"].concat();
    let read = ["dispat", "ched("].concat();
    let adapter = Path::new("crates/uxivil-core/src/hyprland.rs");
    let mut files = Vec::new();
    rust_sources(&repo().join("crates"), &mut files);
    let mut sends = 0;
    let mut stray = Vec::new();
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        for (at, _) in text.match_indices(&verb) {
            let place = format!("{}:{}", file.display(), text[..at].lines().count());
            if !file.ends_with(adapter) {
                stray.push(place);
                continue;
            }
            sends += 1;
            let rest = &text[at..];
            let body = &rest[..rest.find("\n}\n").unwrap_or(rest.len())];
            if !body.contains(&read) {
                stray.push(place);
            }
        }
    }
    assert!(sends >= 2, "the adapter sends dispatches over the socket and through hyprctl: {sends}");
    assert!(
        stray.is_empty(),
        "Hyprland 0.55 moved dispatch to Lua and only the adapter writes it, so a dispatch built elsewhere or whose reply goes unread breaks without a word: {stray:?}"
    );
}

fn body_of<'a>(text: &'a str, head: &str) -> &'a str {
    let body = text.split(head).nth(1).unwrap_or_else(|| panic!("{head} is where it was"));
    &body[..body.find("\n    }\n").unwrap_or(body.len())]
}

#[test]
fn every_animation_the_tick_steps_by_name_is_one_the_shell_keeps_asking_frames_for() {
    let tick = std::fs::read_to_string(repo().join("crates/uxivil-model/src/model/tick.rs")).expect("the tick");
    let motion = std::fs::read_to_string(repo().join("crates/uxivil-model/src/model/mod.rs")).expect("the model");
    let steps = body_of(&tick, "fn tick(");
    let asks = body_of(&motion, "fn in_motion(");
    let mut stepped = Vec::new();
    for (at, _) in steps.match_indices(".step(") {
        let before = &steps[..at];
        let start = before.rfind(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.')).map_or(0, |i| i + 1);
        if let Some(field) = before[start..].strip_prefix("self.") {
            stepped.push(field.to_string());
        }
    }
    assert!(stepped.len() >= 10, "the tick steps its animations by name: {stepped:?}");
    let forgotten: Vec<&String> = stepped.iter().filter(|f| !asks.contains(&format!("self.{f}."))).collect();
    assert!(forgotten.is_empty(), "stepped every frame but never asked a frame for, so each stops wherever the last other animation left it: {forgotten:?}");
}

fn spaced_builder(line: &str) -> Option<String> {
    let rest = line.trim().strip_prefix("let mut ")?;
    let (name, value) = rest.split_once('=')?;
    let spaced = (value.contains("column![") || value.contains("Column::")) && value.contains(".spacing(");
    spaced.then(|| name.split(':').next().unwrap_or("").trim().to_string())
}

#[test]
fn no_list_pushes_a_presence_into_a_column_that_spaces_its_rows() {
    let mut files = Vec::new();
    rust_sources(&repo().join("crates/uxivil-shell/src/views"), &mut files);
    let mut holes = Vec::new();
    let mut builders = 0;
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else { continue };
        let mut at = 0;
        for line in text.split_inclusive('\n') {
            let start = at;
            at += line.len();
            let Some(name) = spaced_builder(line) else { continue };
            builders += 1;
            let rest = &text[start..];
            let end = ["\nfn ", "\npub fn ", "\npub(super) fn ", "\npub(crate) fn "].iter().filter_map(|f| rest[1..].find(f)).min().map_or(rest.len(), |n| n + 1);
            let body = &rest[..end];
            let push = format!("{name} = {name}.push(");
            let into_presence = body.match_indices(&push).any(|(at, _)| {
                let pushed = &body[at + push.len()..];
                pushed.starts_with("presence(") || pushed.starts_with("super::presence(") || pushed.starts_with("super::super::presence(") || pushed.starts_with("crate::views::presence(")
            });
            if into_presence {
                holes.push(format!("{}: {name}", file.display()));
            }
        }
    }
    assert!(builders > 5, "the views build spaced columns, so this sweep has something to read: {builders}");
    assert!(holes.is_empty(), "a presence at zero still costs a column its spacing, so a hidden row leaves a hole and a leaving one drops its gap in one frame; build these lists as a Spaced: {holes:?}");
}

#[test]
fn a_panel_that_asks_for_the_keyboard_holds_it_until_it_lets_go() {
    let layer = std::fs::read_to_string(repo().join("vendor/layershellev/src/lib.rs")).expect("the vendored layer shell");
    let hold = body_of(&layer, "pub fn hold_focus(");
    assert!(hold.contains("if on == self.focus_held"), "asking twice is one grab, so a mode sent again never takes the keyboard back from a window the user clicked");
    assert!(hold.contains("add_surface") && hold.contains("remove_surface") && hold.contains("commit()"), "the grab whitelists the panel's own surface and lets it go");
    assert!(layer.contains("hyprland_focus_grab_v1::Event::Cleared") && layer.contains("DispatchMessageInner::Unfocus"), "a click outside that clears the grab closes the panel the way a lost keyboard does");
    for file in ["vendor/iced_layershell/src/application.rs", "vendor/iced_layershell/src/multi_window.rs"] {
        let shell = std::fs::read_to_string(repo().join(file)).expect("the vendored iced layer");
        let arm = shell.split("LayershellCustomActions::KeyboardInteractivityChange(k) =>").nth(1).expect("the keyboard mode is applied");
        let arm = &arm[..arm.find("LayershellCustomActions::").unwrap_or(arm.len())];
        assert!(arm.contains("hold_focus(k != "), "{file}: on-demand focus is given only on a click, so a panel opened from a key holds the grab while it wants keys");
    }
}
