//go:build windows

package main

import (
	"math"

	"github.com/choism4/gouri/pkg/core"
	"github.com/choism4/gouri/pkg/plugin"
	"github.com/choism4/gouri/pkg/plugin/menu"
	winrt "github.com/choism4/gouri/pkg/runtime/windows"
)

const (
	domainLibName = "cc_switch_domain.dll"
	libcLibName   = "msvcrt.dll"
)

func platformDispatchMainAsync(fn func()) {
	if fn == nil {
		return
	}
	go fn()
}

func platformRecordTrayClick() {}

func platformSetActivationPolicy(_ core.App, _ string, _ bool) {}

func platformQueryTrayAnchor() map[string]any {
	return map[string]any{
		"scale": 1.0,
		"iconX": 1300.0,
		"iconY": 860.0,
		"iconW": 24.0,
		"iconH": 24.0,
		"workX": 0.0,
		"workY": 0.0,
		"workW": 1440.0,
		"workH": 860.0,
	}
}

func platformApplyTrayPanelNative(app core.App, req map[string]any) {
	label, _ := req["label"].(string)
	if label == "" {
		label = "tray-panel"
	}
	x, _ := req["x"].(float64)
	y, _ := req["y"].(float64)
	w, _ := req["width"].(float64)
	h, _ := req["height"].(float64)
	if w <= 0 || h <= 0 {
		return
	}
	if ctrl, ok := app.(plugin.WindowGeometryController); ok {
		_ = ctrl.SetWindowSize(label, int(math.Round(w)), int(math.Round(h)))
		_ = ctrl.SetWindowPosition(label, int(math.Round(x)), int(math.Round(y)))
	}
}

func platformPopupTrayMenu(_ *menu.Menu) {}

func platformEvalWindow(app core.App, label, js string) error {
	wa, ok := app.(*winrt.App)
	if !ok || wa == nil {
		return nil
	}
	if w, ok := wa.WindowByLabel(label); ok {
		return w.Eval(js)
	}
	return nil
}

func platformWindowOuterPosition(app core.App, label string) (float64, float64, error) {
	oc, ok := app.(plugin.WindowOuterPositionController)
	if !ok {
		return 0, 0, nil
	}
	x, y, err := oc.WindowOuterPosition(label)
	if err != nil {
		return 0, 0, err
	}
	scale := 1.0
	if mc, ok := app.(plugin.WindowMetricsController); ok {
		if sf, err := mc.WindowScaleFactor(label); err == nil && sf > 0 {
			scale = sf
		}
	}
	return float64(x) * scale, float64(y) * scale, nil
}

func platformWindowSetPosition(app core.App, label string, x, y float64, logical bool) error {
	gc, ok := app.(plugin.WindowGeometryController)
	if !ok {
		return nil
	}
	lx, ly := x, y
	if !logical {
		scale := 1.0
		if mc, ok := app.(plugin.WindowMetricsController); ok {
			if sf, err := mc.WindowScaleFactor(label); err == nil && sf > 0 {
				scale = sf
			}
		}
		lx /= scale
		ly /= scale
	}
	return gc.SetWindowPosition(label, int(math.Round(lx)), int(math.Round(ly)))
}
