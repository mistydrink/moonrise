package app

import (
	"net/http"
	"strings"
	"testing"
)

func TestPlatformRequiresSession(t *testing.T) {
	_, srv, _ := setup(t)
	for _, p := range []string{"overview", "trades", "backtests", "scanner", "learning", "risk", "candles/MNQ"} {
		if res := do(t, "GET", srv.URL+"/api/v1/"+p, "", nil); res.StatusCode != http.StatusUnauthorized {
			t.Fatalf("%s without session: %d", p, res.StatusCode)
		}
	}
	ck := sessionCookie(do(t, "POST", srv.URL+"/api/session", `{"code":"moon-code"}`, nil))
	for _, p := range []string{"overview", "trades", "backtests", "scanner", "learning", "risk", "candles/ES"} {
		res := do(t, "GET", srv.URL+"/api/v1/"+p, "", ck)
		if res.StatusCode != http.StatusOK || !strings.HasPrefix(res.Header.Get("Content-Type"), "application/json") {
			t.Fatalf("%s: %d", p, res.StatusCode)
		}
	}
	if res := do(t, "GET", srv.URL+"/api/v1/candles/XYZ", "", ck); res.StatusCode != http.StatusNotFound {
		t.Fatalf("unknown symbol: %d", res.StatusCode)
	}
	if body := readAll(t, do(t, "GET", srv.URL+"/api/v1/overview", "", ck)); !strings.Contains(body, `"state":"blocked"`) {
		t.Fatalf("live must start blocked: %s", body[:min(200, len(body))])
	}
}

func TestKillSwitchNeedsTypedRelease(t *testing.T) {
	_, srv, _ := setup(t)
	ck := sessionCookie(do(t, "POST", srv.URL+"/api/session", `{"code":"moon-code"}`, nil))
	if res := do(t, "POST", srv.URL+"/api/v1/kill", `{"engaged":true}`, nil); res.StatusCode != http.StatusUnauthorized {
		t.Fatalf("anon kill: %d", res.StatusCode)
	}
	if res := do(t, "POST", srv.URL+"/api/v1/kill", `{"engaged":true}`, ck); res.StatusCode != http.StatusOK {
		t.Fatalf("engage: %d", res.StatusCode)
	}
	if res := do(t, "POST", srv.URL+"/api/v1/kill", `{"engaged":false,"confirm":"release"}`, ck); res.StatusCode != http.StatusUnprocessableEntity {
		t.Fatalf("release without exact confirm: %d", res.StatusCode)
	}
	if body := readAll(t, do(t, "POST", srv.URL+"/api/v1/kill", `{"engaged":false,"confirm":"RELEASE"}`, ck)); !strings.Contains(body, `"kill":false`) {
		t.Fatalf("release: %s", body)
	}
	if res := do(t, "POST", srv.URL+"/api/v1/kill", strings.Repeat("x", 2000), ck); res.StatusCode != http.StatusBadRequest {
		t.Fatalf("huge body: %d", res.StatusCode)
	}
}

func TestCandlesNeverSendNullLists(t *testing.T) {
	_, srv, _ := setup(t)
	ck := sessionCookie(do(t, "POST", srv.URL+"/api/session", `{"code":"moon-code"}`, nil))
	for _, s := range []string{"MNQ", "NQ", "ES", "YM", "RTY"} {
		if body := readAll(t, do(t, "GET", srv.URL+"/api/v1/candles/"+s, "", ck)); strings.Contains(body, "null") {
			t.Fatalf("%s has a null list", s)
		}
	}
}

func TestPublicFiguresNeedNoSessionAndHideTrades(t *testing.T) {
	_, srv, _ := setup(t)
	res := do(t, "GET", srv.URL+"/api/public/figures", "", nil)
	if res.StatusCode != http.StatusOK {
		t.Fatalf("figures: %d", res.StatusCode)
	}
	body := readAll(t, res)
	if !strings.Contains(body, `"winRate"`) || strings.Contains(body, `"events"`) || strings.Contains(body, `"gate"`) {
		t.Fatalf("figures body: %s", body[:min(200, len(body))])
	}
}
