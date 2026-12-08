package main

import (
	"embed"
	"io/fs"
)

//go:embed all:dist
var embeddedDist embed.FS

//go:embed gouri.conf.json
var embeddedConfig []byte

//go:embed capabilities/default.json
var embeddedDefaultCap []byte

//go:embed capabilities/tray-panel.json
var embeddedTrayPanelCap []byte

func frontendFS() fs.FS {
	sub, err := fs.Sub(embeddedDist, "dist")
	if err != nil {
		return embeddedDist
	}
	return sub
}
