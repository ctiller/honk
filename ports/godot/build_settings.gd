extends SceneTree

func _initialize():
    var settings = [
        ProjectSettings.get_setting_with_override("application/run/main_scene"),
        ProjectSettings.get_setting_with_override("display/window/size/viewport_width"),
        ProjectSettings.get_setting_with_override("display/window/size/viewport_height"),
    ]
    print("BuildSettings=", JSON.stringify(settings))
    quit()
