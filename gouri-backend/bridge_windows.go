//go:build windows

package main

import (
	"fmt"
	"syscall"
)

func openDynLib(path string) (uintptr, error) {
	dll, err := syscall.LoadDLL(path)
	if err != nil {
		return 0, fmt.Errorf("LoadDLL %s: %w", path, err)
	}
	return uintptr(dll.Handle), nil
}

func openLibC(name string) (uintptr, error) {
	dll, err := syscall.LoadDLL(name)
	if err != nil {
		return 0, fmt.Errorf("LoadDLL %s: %w", name, err)
	}
	return uintptr(dll.Handle), nil
}
