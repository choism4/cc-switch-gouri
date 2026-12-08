//go:build darwin || linux || freebsd || netbsd

package main

import (
	"github.com/ebitengine/purego"
)

func openDynLib(path string) (uintptr, error) {
	return purego.Dlopen(path, purego.RTLD_NOW|purego.RTLD_LOCAL)
}

func openLibC(name string) (uintptr, error) {
	return purego.Dlopen(name, purego.RTLD_NOW|purego.RTLD_GLOBAL)
}
