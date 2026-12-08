package main

import (
	"embed"
	"io/fs"
)

//go:embed all:dist
var embeddedDist embed.FS

//go:embed gouri.conf.json
var embeddedConfig []byte

func frontendFS() fs.FS {
	sub, err := fs.Sub(embeddedDist, "dist")
	if err != nil {
		return embeddedDist
	}
	return sub
}
