# How the window looks that opens with the download: the app at the left, and at the right where it goes. scripts/release.sh
# gives it to dmgbuild, with the app and the picture that lies under them. That is art/dmg.svg, which knows these places.
app = defines["app"]  # noqa: F821
background = defines["background"]  # noqa: F821

format = "ULFO"
icon = f"{app}/Contents/Resources/AppIcon.icns"
files = [app]
symlinks = {"Applications": "/Applications"}
icon_locations = {"Lihua.app": (165, 180), "Applications": (495, 180)}
icon_size = 128
text_size = 13
window_rect = ((200, 140), (660, 400))
default_view = "icon-view"
show_status_bar = show_tab_view = show_toolbar = show_pathbar = show_sidebar = False
