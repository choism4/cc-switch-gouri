//go:build darwin

package main

import (
	"math"
	"sync"

	"github.com/choism4/gouri/pkg/core"
	"github.com/choism4/gouri/pkg/plugin"
	"github.com/choism4/gouri/pkg/plugin/menu"
	"github.com/choism4/gouri/pkg/runtime/darwin"
	"github.com/choism4/gouri/pkg/runtime/darwin/objc"
	pureobjc "github.com/ebitengine/purego/objc"
)

const (
	domainLibName = "libcc_switch_domain.dylib"
	libcLibName   = "/usr/lib/libSystem.B.dylib"

	nsPopUpMenuWindowLevel = uintptr(101)
)

var (
	trayClickMu    sync.RWMutex
	lastTrayAnchor = struct {
		valid bool
		iconX float64
		iconY float64
		iconW float64
		iconH float64
	}{}
)

func platformDispatchMainAsync(fn func()) {
	if fn == nil {
		return
	}
	objc.DispatchMainAsync(fn)
}

func platformRecordTrayClick() {
	_ = objc.LoadFrameworks()
	var x, y float64
	var ok bool
	objc.DispatchMainSync(func() {
		screenCls := pureobjc.ID(objc.Class("NSScreen"))
		eventCls := pureobjc.ID(objc.Class("NSEvent"))
		if screenCls == 0 || eventCls == 0 {
			return
		}
		screens := screenCls.Send(objc.Sel("screens"))
		if screens == 0 {
			return
		}
		primary := screens.Send(objc.Sel("firstObject"))
		if primary == 0 {
			return
		}
		frame := objc.SendRect(primary, objc.Sel("frame"))
		pt := objc.SendPoint(eventCls, objc.Sel("mouseLocation"))
		x = pt.X - 12
		y = 0
		if frame.Size.Height > 0 {
			vf := objc.SendRect(primary, objc.Sel("visibleFrame"))
			menuBarH := frame.Size.Height - (vf.Origin.Y + vf.Size.Height)
			if menuBarH > 0 {
				y = math.Max(0, menuBarH-22) / 2
			}
		}
		ok = true
	})
	if ok {
		trayClickMu.Lock()
		lastTrayAnchor.valid = true
		lastTrayAnchor.iconX = x
		lastTrayAnchor.iconY = y
		lastTrayAnchor.iconW = 24
		lastTrayAnchor.iconH = 22
		trayClickMu.Unlock()
	}
}

func platformSetActivationPolicy(app core.App, policy string, visible bool) {
	p := darwin.ActivationPolicyRegular
	if !visible || policy == "accessory" {
		p = darwin.ActivationPolicyAccessory
	} else if policy == "prohibited" {
		p = darwin.ActivationPolicyProhibited
	}
	if da, ok := app.(*darwin.App); ok && da != nil {
		da.SetActivationPolicy(p)
		return
	}
	objc.DispatchMainAsync(func() {
		nsApp := pureobjc.ID(objc.Class("NSApplication")).Send(objc.Sel("sharedApplication"))
		if nsApp != 0 {
			nsApp.Send(objc.Sel("setActivationPolicy:"), uintptr(p))
		}
	})
}

func platformQueryTrayAnchor() map[string]any {
	_ = objc.LoadFrameworks()
	scale := 2.0
	workX, workY, workW, workH := 0.0, 25.0, 1440.0, 875.0
	iconX, iconY, iconW, iconH := 900.0, 0.0, 24.0, 22.0

	objc.DispatchMainSync(func() {
		screenCls := pureobjc.ID(objc.Class("NSScreen"))
		if screenCls == 0 {
			return
		}
		primary := screenCls.Send(objc.Sel("mainScreen"))
		screens := screenCls.Send(objc.Sel("screens"))
		if screens != 0 {
			if first := screens.Send(objc.Sel("firstObject")); first != 0 {
				primary = first
			}
		}
		if primary == 0 {
			return
		}
		frame := objc.SendRect(primary, objc.Sel("frame"))
		vf := objc.SendRect(primary, objc.Sel("visibleFrame"))
		if sf := objc.SendFloat64(primary, objc.Sel("backingScaleFactor")); sf > 0 {
			scale = sf
		}
		if frame.Size.Width > 0 && frame.Size.Height > 0 {
			workX = vf.Origin.X
			workY = frame.Size.Height - (vf.Origin.Y + vf.Size.Height)
			workW = vf.Size.Width
			workH = vf.Size.Height
			iconX = workX + workW - 48
			if workY > 0 {
				iconY = math.Max(0, workY-22) / 2
			}
		}
	})

	trayClickMu.RLock()
	if lastTrayAnchor.valid {
		iconX = lastTrayAnchor.iconX
		iconY = lastTrayAnchor.iconY
		iconW = lastTrayAnchor.iconW
		iconH = lastTrayAnchor.iconH
	}
	trayClickMu.RUnlock()

	return map[string]any{
		"scale": scale,
		"iconX": iconX,
		"iconY": iconY,
		"iconW": iconW,
		"iconH": iconH,
		"workX": workX,
		"workY": workY,
		"workW": workW,
		"workH": workH,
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

	var primaryH float64
	_ = objc.LoadFrameworks()
	objc.DispatchMainSync(func() {
		screens := pureobjc.ID(objc.Class("NSScreen")).Send(objc.Sel("screens"))
		if screens != 0 {
			if first := screens.Send(objc.Sel("firstObject")); first != 0 {
				frame := objc.SendRect(first, objc.Sel("frame"))
				primaryH = frame.Size.Height
			}
		}
	})
	if primaryH > 0 {
		cocoaY := int(math.Round(primaryH - y - h))
		if ctrl, ok := app.(plugin.WindowGeometryController); ok {
			_ = ctrl.SetWindowSize(label, int(math.Round(w)), int(math.Round(h)))
			_ = ctrl.SetWindowPosition(label, int(math.Round(x)), cocoaY)
		}
	}
	// Ensure floating popover stays above menu bar / other windows without stealing activation
	if cc, ok := app.(plugin.WindowChromeController); ok {
		_ = cc.SetWindowAlwaysOnTop(label, true)
	}
}

func platformPopupTrayMenu(m *menu.Menu) {
	if m == nil {
		return
	}
	h, err := m.NativeHandle()
	if err != nil || h == 0 {
		return
	}
	_ = objc.LoadFrameworks()
	objc.DispatchMainSync(func() {
		nsMenu := pureobjc.ID(h)
		pt := objc.SendPoint(pureobjc.ID(objc.Class("NSEvent")), objc.Sel("mouseLocation"))
		pureobjc.Send[bool](
			nsMenu,
			objc.Sel("popUpMenuPositioningItem:atLocation:inView:"),
			pureobjc.ID(0),
			pt,
			pureobjc.ID(0),
		)
	})
}

func platformEvalWindow(app core.App, label, js string) error {
	da, ok := app.(*darwin.App)
	if !ok || da == nil {
		return nil
	}
	if w, ok := da.WindowByLabel(label); ok {
		return w.Eval(js)
	}
	return nil
}

func primaryScreenHeightPoints() float64 {
	var h float64
	_ = objc.LoadFrameworks()
	objc.DispatchMainSync(func() {
		screenCls := pureobjc.ID(objc.Class("NSScreen"))
		if screenCls == 0 {
			return
		}
		primary := screenCls.Send(objc.Sel("mainScreen"))
		screens := screenCls.Send(objc.Sel("screens"))
		if screens != 0 {
			if first := screens.Send(objc.Sel("firstObject")); first != 0 {
				primary = first
			}
		}
		if primary != 0 {
			frame := objc.SendRect(primary, objc.Sel("frame"))
			h = frame.Size.Height
		}
	})
	return h
}

// platformWindowOuterPosition returns top-down physical screen coordinates for Rust shims.
func platformWindowOuterPosition(app core.App, label string) (float64, float64, error) {
	mc, ok := app.(plugin.WindowMetricsController)
	if !ok {
		return 0, 0, nil
	}
	scale, err := mc.WindowScaleFactor(label)
	if err != nil || scale <= 0 {
		scale = 1
	}
	_, h, _ := mc.WindowOuterSize(label)
	var x, cocoaY int
	if oc, ok := app.(plugin.WindowOuterPositionController); ok {
		x, cocoaY, err = oc.WindowOuterPosition(label)
		if err != nil {
			return 0, 0, err
		}
	}
	primaryH := primaryScreenHeightPoints()
	topY := float64(cocoaY)
	if primaryH > 0 {
		topY = primaryH - (float64(cocoaY) + float64(h))
	}
	return float64(x) * scale, topY * scale, nil
}

// platformWindowSetPosition accepts Tauri top-down logical or physical coordinates and converts to Cocoa origin.
func platformWindowSetPosition(app core.App, label string, x, y float64, logical bool) error {
	gc, ok := app.(plugin.WindowGeometryController)
	if !ok {
		return nil
	}
	scale := 1.0
	var h int
	if mc, ok := app.(plugin.WindowMetricsController); ok {
		if sf, err := mc.WindowScaleFactor(label); err == nil && sf > 0 {
			scale = sf
		}
		_, h, _ = mc.WindowOuterSize(label)
	}
	lx, ly := x, y
	if !logical {
		lx /= scale
		ly /= scale
	}
	cocoaY := ly
	if primaryH := primaryScreenHeightPoints(); primaryH > 0 {
		cocoaY = primaryH - ly - float64(h)
	}
	return gc.SetWindowPosition(label, int(math.Round(lx)), int(math.Round(cocoaY)))
}
