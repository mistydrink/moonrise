package app

import (
	"net/http"
	"strings"
	"testing"
)

const goodLayout = `{"pages":[{"widgets":[{"id":"w1","type":"price","size":"l","cfg":{"sym":"MNQ","tf":"1h"}},{"id":"w2","type":"moon","size":"s"}]}],"active":0}`

func TestLayoutsPersistPerUser(t *testing.T) {
	_, srv, _ := setup(t)
	if res := do(t, "GET", srv.URL+"/api/v1/layouts", "", nil); res.StatusCode != http.StatusUnauthorized {
		t.Fatalf("anon get: %d", res.StatusCode)
	}
	if res := do(t, "PUT", srv.URL+"/api/v1/layouts", goodLayout, nil); res.StatusCode != http.StatusUnauthorized {
		t.Fatalf("anon put: %d", res.StatusCode)
	}
	ren := sessionCookie(do(t, "POST", srv.URL+"/api/session", `{"code":"moon-code"}`, nil))
	kai := sessionCookie(do(t, "POST", srv.URL+"/api/session", `{"code":"sun-code"}`, nil))
	if res := do(t, "GET", srv.URL+"/api/v1/layouts", "", ren); res.StatusCode != http.StatusNoContent {
		t.Fatalf("empty get: %d", res.StatusCode)
	}
	if body := readAll(t, do(t, "PUT", srv.URL+"/api/v1/layouts", goodLayout, ren)); !strings.Contains(body, `"rev":1`) {
		t.Fatalf("put: %s", body)
	}
	if body := readAll(t, do(t, "GET", srv.URL+"/api/v1/layouts", "", ren)); !strings.Contains(body, `"sym":"MNQ"`) {
		t.Fatalf("get: %s", body)
	}
	if res := do(t, "GET", srv.URL+"/api/v1/layouts", "", kai); res.StatusCode != http.StatusNoContent {
		t.Fatalf("other user sees layout: %d", res.StatusCode)
	}
}

func TestLayoutsRejectBadInput(t *testing.T) {
	_, srv, _ := setup(t)
	ck := sessionCookie(do(t, "POST", srv.URL+"/api/session", `{"code":"moon-code"}`, nil))
	many := `{"pages":[{"widgets":[` + strings.TrimSuffix(strings.Repeat(`{"id":"x","type":"pnl","size":"s"},`, 30), ",") + `]}],"active":0}`
	for name, body := range map[string]string{
		"unknown type":  `{"pages":[{"widgets":[{"id":"a","type":"bot","size":"s"}]}],"active":0}`,
		"unknown size":  `{"pages":[{"widgets":[{"id":"a","type":"pnl","size":"xl"}]}],"active":0}`,
		"bad id":        `{"pages":[{"widgets":[{"id":"../a","type":"pnl","size":"s"}]}],"active":0}`,
		"duplicate id":  `{"pages":[{"widgets":[{"id":"a","type":"pnl","size":"s"},{"id":"a","type":"pnl","size":"m"}]}],"active":0}`,
		"active out":    `{"pages":[{"widgets":[]}],"active":3}`,
		"no pages":      `{"pages":[],"active":0}`,
		"too many":      many,
		"script cfg":    `{"pages":[{"widgets":[{"id":"a","type":"price","size":"s","cfg":{"sym":"<script>"}}]}],"active":0}`,
		"unknown field": `{"pages":[{"widgets":[]}],"active":0,"admin":true}`,
		"huge":          `{"pages":[{"widgets":[]}],"active":0,"x":"` + strings.Repeat("a", 20000) + `"}`,
		"not json":      `nope`,
	} {
		if res := do(t, "PUT", srv.URL+"/api/v1/layouts", body, ck); res.StatusCode != http.StatusBadRequest {
			t.Fatalf("%s: %d", name, res.StatusCode)
		}
	}
}
