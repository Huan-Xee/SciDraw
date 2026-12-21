"""Finder settings for dmgbuild. Positions are in points on both 1x and 2x displays."""

files = [defines["app"]]
symlinks = {"Applications": "/Applications"}
background = defines["background"]
format = "UDZO"
compression_level = 9

# Leave room for Finder's optional tabs and path bar. The arrow is at y=170.
window_rect = ((330, 297), (560, 372))
icon_locations = {"SciDraw.app": (146, 170), "Applications": (414, 170)}
icon_size = 96
text_size = 13
grid_spacing = 54
