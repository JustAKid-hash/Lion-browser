extends Control

## Lion's browser chrome.
##
## Everything in this file is ordinary Godot: the page surface is the only
## native piece. Restyle by editing `ui/lion_theme.tres`, rearrange by editing
## `ui/browser.tscn`, and keep behaviour here.

const START := "lion://start"

@onready var view = $Shell/Layout/Content/PageView
@onready var address: LineEdit = $Shell/Layout/NavBar/NavMargin/NavRow/Address
@onready var reload_button: Button = $Shell/Layout/NavBar/NavMargin/NavRow/Reload
@onready var menu_button: Button = $Shell/Layout/NavBar/NavMargin/NavRow/Menu
@onready var devtools: PanelContainer = $Shell/Layout/DevTools
@onready var status_left: Label = $Shell/Layout/StatusBar/StatusMargin/StatusRow/StatusLeft
@onready var tab_label: Label = $Shell/Layout/TitleBar/TitleMargin/TitleRow/TabActive/TabLabel

const ADDRESS_PLACEHOLDER := "Enter a Lion address"

var _status_seconds := 0.0

func _ready() -> void:
	var window := get_window()
	window.min_size = Vector2i(900, 600)
	window.title = "Lion"

	reload_button.pressed.connect(_on_reload)
	menu_button.pressed.connect(_toggle_devtools)
	address.text_submitted.connect(_on_address_submitted)
	view.page_changed.connect(_sync)

	view.navigate(START)
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--url="):
			view.navigate(arg.trim_prefix("--url="))
	_sync()

	if "--devtools" in OS.get_cmdline_user_args():
		devtools.visible = true
	if "--shot" in OS.get_cmdline_user_args():
		_capture.call_deferred()

func _process(delta: float) -> void:
	if _status_seconds > 0.0:
		_status_seconds -= delta
		if _status_seconds <= 0.0:
			_sync()

func _unhandled_key_input(event: InputEvent) -> void:
	if not event is InputEventKey:
		return
	var key := event as InputEventKey
	if not key.pressed or key.echo:
		return

	if key.keycode == KEY_F12:
		_toggle_devtools()
		get_viewport().set_input_as_handled()
	elif key.ctrl_pressed and key.keycode == KEY_L:
		address.grab_focus()
		address.select_all()
		get_viewport().set_input_as_handled()
	elif key.ctrl_pressed and key.keycode == KEY_R:
		_on_reload()
		get_viewport().set_input_as_handled()
	elif key.keycode == KEY_ESCAPE:
		view.grab_focus()

func _on_address_submitted(text: String) -> void:
	view.navigate(text)
	_sync()

func _on_reload() -> void:
	view.reload()
	_say("Reloaded")

func _toggle_devtools() -> void:
	devtools.visible = not devtools.visible

func _sync() -> void:
	address.text = view.current_url()
	address.placeholder_text = ADDRESS_PLACEHOLDER
	status_left.text = view.page_title()
	tab_label.text = view.page_title()
	get_window().title = "%s — Lion" % view.page_title()

func _say(message: String) -> void:
	status_left.text = message
	_status_seconds = 2.0

## Saves a frame for visual checks: `godot --path godot -- --shot`.
##
## `--shot-size=1920x1080` overrides the 1440x900 default, which is useful for
## checking that the shell actually reflows instead of scaling.
func _capture() -> void:
	var window := get_window()
	var target_size := Vector2i(1440, 900)
	var settle := 0.45
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--shot-size="):
			var parts := arg.trim_prefix("--shot-size=").split("x")
			if parts.size() == 2 and parts[0].is_valid_int() and parts[1].is_valid_int():
				target_size = Vector2i(int(parts[0]), int(parts[1]))
		elif arg.begins_with("--shot-delay="):
			settle = float(arg.trim_prefix("--shot-delay="))
	window.size = target_size
	await get_tree().process_frame
	await get_tree().process_frame
	await get_tree().create_timer(settle).timeout
	await RenderingServer.frame_post_draw
	var image := get_viewport().get_texture().get_image()
	print(
		"LION_SHOT_SIZES window=%s viewport=%s page=%s dpi=%s loading=%s title=%s" % [
			window.size, get_viewport().get_visible_rect().size, view.size, DisplayServer.screen_get_scale(),
			view.is_loading(), view.page_title()
		]
	)
	var target := ProjectSettings.globalize_path("res://screenshot.png")
	var error := image.save_png(target)
	if error != OK:
		push_error("could not save screenshot: %s" % error)
	else:
		print("LION_SHOT ", target)
	get_tree().quit()
